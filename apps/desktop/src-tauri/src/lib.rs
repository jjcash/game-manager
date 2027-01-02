// SPDX-License-Identifier: GPL-3.0-or-later

pub mod artwork;
mod bulk_add;
mod commands;
mod exchange_commands;
#[cfg(feature = "benchmarks")]
pub mod jobs;
pub mod launch;
pub mod local_artwork;
mod maintenance_commands;
pub mod scheduling;
pub mod storage;

#[cfg(feature = "benchmarks")]
#[derive(Default)]
pub struct JobState(Arc<tokio::sync::OnceCell<Arc<jobs::Scheduler>>>);

pub struct ArtworkState(Option<Arc<artwork::Service>>);

use std::sync::Arc;
use tauri::Manager;

// Buffer detailed marks until a post-startup stats request or normal exit.
// Matched timing runs retain M0.7C's two synchronous legacy writes. The
// separate window-profile control buffers those too, avoiding per-phase I/O.
#[cfg(feature = "benchmarks")]
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct StartupMark {
    startup_stage: &'static str,
    epoch_ms: f64,
    elapsed_ms: f64,
}

#[cfg(feature = "benchmarks")]
static STARTUP_MARKS: std::sync::Mutex<Vec<StartupMark>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "benchmarks")]
fn sample_startup(stage: &'static str) -> StartupMark {
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    StartupMark {
        startup_stage: stage,
        elapsed_ms: ORIGIN
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1000.0,
        epoch_ms: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after epoch")
            .as_secs_f64()
            * 1000.0,
    }
}

#[cfg(feature = "benchmarks")]
fn buffer_startup(mark: StartupMark) {
    let mut marks = STARTUP_MARKS.lock().expect("startup marks lock");
    // Startup-only observations stay bounded even if a diagnostic consumer
    // never flushes. The captured cohorts remain far below this ceiling.
    if marks.len() < 128 {
        marks.push(mark);
    }
}

#[cfg(feature = "benchmarks")]
pub fn startup_mark(stage: &'static str) {
    if std::env::var_os("GAME_MANAGER_STARTUP_TIMING").is_none() {
        return;
    }
    let mark = sample_startup(stage);
    if std::env::var_os("GAME_MANAGER_STARTUP_PROFILE_WINDOW").is_none()
        && std::env::var("GAME_MANAGER_STARTUP_TIMING").as_deref() != Ok("buffered")
        && matches!(stage, "run-entry" | "backend-published")
    {
        // Preserve the historical writer/JSON shape in matched legacy runs.
        eprintln!(
            "{}",
            serde_json::json!({"startupStage":stage,"epochMs":mark.epoch_ms})
        );
        buffer_startup(mark);
        buffer_startup(sample_startup(if stage == "run-entry" {
            "run-entry-log-complete"
        } else {
            "backend-published-log-complete"
        }));
    } else {
        buffer_startup(mark);
    }
}

#[cfg(feature = "benchmarks")]
pub(crate) fn startup_flush() {
    let marks = std::mem::take(&mut *STARTUP_MARKS.lock().expect("startup marks lock"));
    if !marks.is_empty() {
        let lines: Vec<_> = marks
            .iter()
            .map(|mark| serde_json::to_string(mark).expect("startup mark JSON"))
            .collect();
        eprintln!("{}", lines.join("\n"));
    }
}

#[derive(Default)]
struct DatabaseStartup {
    result: tokio::sync::OnceCell<storage::Result<storage::Database>>,
    completed: tokio::sync::Notify,
    library_info_waiter: tokio::sync::Mutex<()>,
}

impl DatabaseStartup {
    fn get(&self) -> Option<&storage::Result<storage::Database>> {
        self.result.get()
    }

    fn publish(&self, result: storage::Result<storage::Database>) {
        if self.result.set(result).is_ok() {
            self.completed.notify_waiters();
        }
    }

    fn pending_error() -> storage::StorageError {
        storage::StorageError::new(
            storage::ErrorCode::NotReady,
            "startup",
            "Database initialization is still running",
        )
    }

    async fn wait_for_library_info(&self) -> storage::Result<()> {
        // Register before checking the cell so publication cannot be missed.
        let completed = self.completed.notified();
        if self.get().is_none() {
            let _waiter = self
                .library_info_waiter
                .try_lock()
                .map_err(|_| Self::pending_error())?;
            completed.await;
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct DatabaseState {
    database: Arc<DatabaseStartup>,
    source: String,
    synthetic_jobs: bool,
    artwork_workers: u8,
    shutting_down: std::sync::atomic::AtomicBool,
    shutdown_drained: std::sync::atomic::AtomicBool,
}

impl DatabaseState {
    fn ready(&self) -> storage::Result<&storage::Database> {
        let db = self
            .database
            .get()
            .ok_or_else(DatabaseStartup::pending_error)?
            .as_ref()
            .map_err(Clone::clone)?;
        if db.is_stopping() {
            return Err(storage::StorageError::new(
                storage::ErrorCode::NotReady,
                "restore",
                "Library is closed for restore. Restart Game Manager to continue.",
            ));
        }
        Ok(db)
    }
}

pub fn run() {
    #[cfg(feature = "benchmarks")]
    startup_mark("run-entry");
    let builder = tauri::Builder::default().setup(|app| {
        app.manage(maintenance_commands::MaintenanceState::default());
        app.manage(exchange_commands::ExchangeState::default());
        app.manage(bulk_add::BulkAddState::default());
        #[cfg(feature = "benchmarks")]
        startup_mark("setup-entry");
        // A separate profiling mode brackets the otherwise Tauri-owned window
        // construction. Keep ordinary timing runs on the configured-window path.
        #[cfg(feature = "benchmarks")]
        if std::env::var_os("GAME_MANAGER_STARTUP_PROFILE_WINDOW").is_some() {
            startup_mark("window-build-entry");
            tauri::WebviewWindowBuilder::from_config(app.handle(), &app.config().app.windows[0])?
                .build()?;
            startup_mark("window-build-complete");
        }
        #[cfg(feature = "benchmarks")]
        startup_mark("application-setup-entry");
        #[cfg(feature = "benchmarks")]
        let job_root =
            std::env::var_os("GAME_MANAGER_SYNTHETIC_ROOT").map(std::path::PathBuf::from);
        #[cfg(feature = "benchmarks")]
        let jobs_enabled = job_root.is_some();
        #[cfg(not(feature = "benchmarks"))]
        let jobs_enabled = false;
        #[cfg(feature = "benchmarks")]
        let foreground = match std::env::var("GAME_MANAGER_BACKGROUND_POLICY")
            .unwrap_or_else(|_| "unthrottled".into())
            .as_str()
        {
            "foreground" => true,
            "unthrottled" => false,
            _ => return Err("Invalid background policy".into()),
        };
        #[cfg(not(feature = "benchmarks"))]
        let foreground = false;
        let budget = scheduling::Budget::new(foreground);
        app.manage(Arc::clone(&budget));
        #[cfg(feature = "benchmarks")]
        let artwork_workers = std::env::var("GAME_MANAGER_ARTWORK_WORKERS")
            .unwrap_or_else(|_| "2".into())
            .parse::<u8>()
            .ok()
            .filter(|n| *n <= 2)
            .ok_or("Invalid artwork worker count")?;
        #[cfg(not(feature = "benchmarks"))]
        let artwork_workers = 2;
        #[cfg(feature = "benchmarks")]
        let job_state = JobState::default();
        #[cfg(feature = "benchmarks")]
        let job_ready = Arc::clone(&job_state.0);
        #[cfg(feature = "benchmarks")]
        {
            if jobs_enabled {
                app.add_capability(
                    tauri::ipc::CapabilityBuilder::new("synthetic-jobs")
                        .window("main")
                        .permission("allow-synthetic-start")
                        .permission("allow-synthetic-list")
                        .permission("allow-synthetic-cancel"),
                )?;
            }
            app.manage(job_state);
        }
        #[cfg(feature = "benchmarks")]
        let benchmark_path =
            std::env::var_os("GAME_MANAGER_BENCHMARK_DB").map(std::path::PathBuf::from);
        #[cfg(not(feature = "benchmarks"))]
        let benchmark_path: Option<std::path::PathBuf> = None;
        let state = DatabaseState {
            synthetic_jobs: jobs_enabled,
            artwork_workers,
            source: if jobs_enabled {
                "Disposable synthetic job fixture".into()
            } else {
                benchmark_path.as_ref().map_or_else(
                    || "Local application library".into(),
                    |p| format!("Synthetic benchmark: {}", p.display()),
                )
            },
            ..Default::default()
        };
        let ready = Arc::clone(&state.database);
        // Fixtures are selected only by an explicitly enabled benchmark binary.
        // Normal startup never generates artwork or scans a personal library.
        #[cfg(feature = "benchmarks")]
        let artwork = std::env::var_os("GAME_MANAGER_BENCHMARK_ARTWORK").and_then(|root| {
            match artwork::Service::open_with_policy(
                std::path::Path::new(&root),
                artwork_workers,
                Arc::clone(&budget),
            ) {
                Ok(service) => Some(service),
                Err(error) => {
                    eprintln!("Artwork unavailable: {error}");
                    None
                }
            }
        });
        #[cfg(not(feature = "benchmarks"))]
        let artwork = None;
        #[cfg(feature = "benchmarks")]
        startup_mark("artwork-open-complete");
        app.manage(ArtworkState(artwork));
        let default_root = app.path().app_local_data_dir();
        let override_root = std::env::var_os("GAME_MANAGER_DATA_DIR").map(std::path::PathBuf::from);
        #[cfg(feature = "benchmarks")]
        startup_mark("directories-resolved");
        app.manage(state);
        tauri::async_runtime::spawn(async move {
            #[cfg(feature = "benchmarks")]
            startup_mark("database-task-entry");
            #[cfg(feature = "benchmarks")]
            if let Some(root) = job_root {
                let result = match jobs::Scheduler::open(&root, budget).await {
                    Ok((scheduler, db)) => {
                        let _ = job_ready.set(scheduler);
                        Ok(db)
                    }
                    Err(error) => Err(error),
                };
                ready.publish(result);
                #[cfg(feature = "benchmarks")]
                startup_mark("backend-published");
                return;
            }
            let result = if let Some(path) = benchmark_path {
                #[cfg(feature = "benchmarks")]
                {
                    storage::Database::benchmark_view(&path).await
                }
                #[cfg(not(feature = "benchmarks"))]
                {
                    let _ = path;
                    unreachable!()
                }
            } else {
                match default_root {
                    Ok(root) => {
                        match storage::application_database_path(&root, override_root.as_deref()) {
                            Ok(path) => storage::Database::initialize(&path).await,
                            Err(error) => Err(error),
                        }
                    }
                    Err(error) => Err(storage::StorageError::new(
                        storage::ErrorCode::InvalidPath,
                        "resolve_data_root",
                        error,
                    )),
                }
            };
            if let Err(error) = &result {
                // Structured diagnostic; detailed local errors are not sent over IPC.
                eprintln!(
                    "{}",
                    serde_json::to_string(error)
                        .unwrap_or_else(|_| "database initialization failed".into())
                );
            }
            ready.publish(result);
            #[cfg(feature = "benchmarks")]
            startup_mark("backend-published");
        });
        #[cfg(feature = "benchmarks")]
        startup_mark("setup-complete");
        Ok(())
    });
    #[cfg(not(feature = "benchmarks"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::app_get_status,
        commands::database_get_status,
        commands::library_get_page,
        commands::library_get_info,
        commands::library_get_window,
        commands::library_query,
        commands::manual_get,
        commands::manual_create,
        commands::manual_mutate,
        bulk_add::bulk_add_prepare,
        bulk_add::bulk_add_confirm,
        bulk_add::bulk_add_cancel,
        launch::standalone_launch,
        maintenance_commands::backup_get_status,
        maintenance_commands::backup_create,
        maintenance_commands::backup_cancel,
        maintenance_commands::backup_select_restore,
        maintenance_commands::backup_cancel_restore,
        maintenance_commands::backup_confirm_restore,
        maintenance_commands::backup_restart,
        exchange_commands::library_exchange_export,
        exchange_commands::library_exchange_prepare,
        exchange_commands::library_exchange_page,
        exchange_commands::library_exchange_confirm,
        exchange_commands::library_exchange_cancel,
        local_artwork::artwork_choose,
        local_artwork::artwork_clear,
        commands::artwork_get_thumbnail,
        commands::artwork_get_stats
    ]);
    #[cfg(feature = "benchmarks")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::app_get_status,
        commands::database_get_status,
        commands::library_get_page,
        commands::library_get_info,
        commands::library_get_window,
        commands::library_query,
        commands::manual_get,
        commands::manual_create,
        commands::manual_mutate,
        bulk_add::bulk_add_prepare,
        bulk_add::bulk_add_confirm,
        bulk_add::bulk_add_cancel,
        launch::standalone_launch,
        maintenance_commands::backup_get_status,
        maintenance_commands::backup_create,
        maintenance_commands::backup_cancel,
        maintenance_commands::backup_select_restore,
        maintenance_commands::backup_cancel_restore,
        maintenance_commands::backup_confirm_restore,
        maintenance_commands::backup_restart,
        exchange_commands::library_exchange_export,
        exchange_commands::library_exchange_prepare,
        exchange_commands::library_exchange_page,
        exchange_commands::library_exchange_confirm,
        exchange_commands::library_exchange_cancel,
        local_artwork::artwork_choose,
        local_artwork::artwork_clear,
        commands::artwork_get_thumbnail,
        commands::artwork_get_stats,
        commands::synthetic_start,
        commands::synthetic_list,
        commands::synthetic_cancel
    ]);
    #[cfg(feature = "benchmarks")]
    startup_mark("context-entry");
    let context = tauri::generate_context!();
    #[cfg(feature = "benchmarks")]
    let context = {
        let mut context = context;
        if std::env::var_os("GAME_MANAGER_STARTUP_PROFILE_WINDOW").is_some() {
            context.config_mut().app.windows[0].create = false;
        }
        context
    };
    #[cfg(feature = "benchmarks")]
    startup_mark("context-complete");
    let builder = builder.on_page_load(|_, payload| {
        #[cfg(feature = "benchmarks")]
        startup_mark(match payload.event() {
            tauri::webview::PageLoadEvent::Started => "navigation-started",
            tauri::webview::PageLoadEvent::Finished => "navigation-finished",
        });
        #[cfg(not(feature = "benchmarks"))]
        let _ = payload;
    });
    let app = builder
        .build(context)
        .expect("Game Manager could not start its desktop runtime");
    #[cfg(feature = "benchmarks")]
    startup_mark("runtime-built");
    app.run(|app, event| {
        #[cfg(feature = "benchmarks")]
        if matches!(event, tauri::RunEvent::Exit) {
            startup_flush();
        }
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
            // Tauri ignores prevent_exit for restart. Our only restart command
            // already drains launch/DB work and serializes full confirmation.
            if code == Some(tauri::RESTART_EXIT_CODE) {
                return;
            }
            use std::sync::atomic::Ordering;
            let state = app.state::<DatabaseState>();
            if !state.shutdown_drained.load(Ordering::SeqCst) {
                api.prevent_exit();
                if !state.shutting_down.swap(true, Ordering::SeqCst) {
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = handle.state::<DatabaseState>();
                        if let Some(Ok(db)) = state.database.get()
                            && let Some(lifecycle) = &db.lifecycle
                        {
                            lifecycle.launches.drain().await;
                            lifecycle.artwork.drain().await;
                        }
                        let maintenance = handle.state::<maintenance_commands::MaintenanceState>();
                        let _maintenance = maintenance.drain_for_shutdown().await;
                        let exit_code = code.unwrap_or(0);
                        #[cfg(feature = "benchmarks")]
                        let exit_code =
                            if let Some(scheduler) = handle.state::<JobState>().0.get().cloned() {
                                match scheduler.shutdown().await {
                                    Ok(()) => exit_code,
                                    Err(error) => {
                                        eprintln!("Synthetic shutdown: {error}");
                                        1
                                    }
                                }
                            } else {
                                exit_code
                            };
                        if let Some(Ok(db)) = state.database.get() {
                            db.close().await;
                        }
                        state.shutdown_drained.store(true, Ordering::SeqCst);
                        handle.exit(exit_code);
                    });
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "benchmarks")]
    #[test]
    fn startup_buffer_stays_bounded_without_a_consumer() {
        for _ in 0..140 {
            buffer_startup(sample_startup("test"));
        }
        let marks = std::mem::take(&mut *STARTUP_MARKS.lock().unwrap());
        assert_eq!(marks.len(), 128);
        assert!(STARTUP_MARKS.lock().unwrap().is_empty());
    }

    #[cfg(feature = "benchmarks")]
    #[test]
    fn startup_sample_has_monotonic_and_utc_parser_fields() {
        let first = sample_startup("test-first");
        let second = sample_startup("test-second");
        assert!(second.elapsed_ms >= first.elapsed_ms);
        let json = serde_json::to_value(second).unwrap();
        assert_eq!(json["startupStage"], "test-second");
        assert!(json["elapsedMs"].is_number());
        assert!(json["epochMs"].as_f64().unwrap() > 0.0);
    }

    #[tokio::test]
    async fn library_info_waiter_wakes_after_startup_publishes_failure() {
        use std::{
            future::{Future, poll_fn},
            task::Poll,
        };

        let state = DatabaseState::default();
        let mut waiting = std::pin::pin!(state.database.wait_for_library_info());
        poll_fn(|cx| {
            assert!(waiting.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;

        assert_eq!(
            state
                .database
                .wait_for_library_info()
                .await
                .unwrap_err()
                .code,
            storage::ErrorCode::NotReady
        );
        state.database.publish(Err(storage::StorageError::new(
            storage::ErrorCode::Migration,
            "migrate",
            "failed",
        )));
        tokio::time::timeout(std::time::Duration::from_secs(1), waiting)
            .await
            .expect("startup publication wakes the admitted request")
            .unwrap();
        state.database.wait_for_library_info().await.unwrap();
        assert_eq!(
            state.ready().unwrap_err().code,
            storage::ErrorCode::Migration
        );
    }

    #[tokio::test]
    async fn canceling_library_info_wait_releases_startup_admission() {
        use std::{
            future::{Future, poll_fn},
            task::Poll,
        };

        let startup = DatabaseStartup::default();
        for _ in 0..2 {
            let mut waiting = std::pin::pin!(startup.wait_for_library_info());
            poll_fn(|cx| {
                assert!(waiting.as_mut().poll(cx).is_pending());
                Poll::Ready(())
            })
            .await;
        }
    }

    #[test]
    fn database_startup_exposes_pending_and_persistent_failure_states() {
        let state = DatabaseState::default();
        assert_eq!(
            state.ready().unwrap_err().code,
            storage::ErrorCode::NotReady
        );
        state.database.publish(Err(storage::StorageError::new(
            storage::ErrorCode::Migration,
            "migrate",
            "failed",
        )));
        assert_eq!(
            state.ready().unwrap_err().code,
            storage::ErrorCode::Migration
        );
        assert_eq!(
            state.ready().unwrap_err().code,
            storage::ErrorCode::Migration
        );
    }
}
