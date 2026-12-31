// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{
    maintenance_commands::{FilePurpose, MaintenanceState, choose},
    storage::{
        ErrorCode, Result, StorageError,
        manual::exchange::{self, Exchange, Exported, ImportSelection, PAGE_SIZE, Row},
    },
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use tokio::sync::Mutex;

#[derive(Default)]
pub(crate) struct ExchangeState(Mutex<Session>);

#[derive(Default)]
struct Session {
    serial: u64,
    pending: Option<Pending>,
}

struct Pending {
    token: String,
    exchange: Exchange,
    rows: Vec<Row>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Page {
    token: String,
    offset: usize,
    total: usize,
    eligible: usize,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Selection {
    token: String,
    selection: ImportSelection,
}

fn conflict(message: &str) -> StorageError {
    StorageError::new(ErrorCode::Conflict, "library_exchange", message)
}
fn busy() -> StorageError {
    conflict("Another library exchange operation is active.")
}
fn expired() -> StorageError {
    conflict("The import review has expired. Choose the file again.")
}
fn public(error: StorageError) -> StorageError {
    if error.operation == "library_exchange" {
        error
    } else {
        crate::commands::public_error(error)
    }
}
fn caller(window: &tauri::WebviewWindow) -> Result<()> {
    if window.label() != "main" {
        return Err(StorageError::new(
            ErrorCode::InvalidRequest,
            "library_exchange",
            "Use the main library window.",
        ));
    }
    Ok(())
}
fn ready(database: &crate::DatabaseState) -> Result<&crate::storage::Database> {
    if database.shutting_down.load(Ordering::SeqCst) {
        return Err(conflict("Game Manager is closing."));
    }
    database.ready().map_err(public)
}
impl Pending {
    fn page(&self, offset: usize) -> Result<Page> {
        if offset > self.rows.len() || !offset.is_multiple_of(PAGE_SIZE) {
            return Err(StorageError::new(
                ErrorCode::InvalidRequest,
                "library_exchange",
                "Invalid review page.",
            ));
        }
        Ok(Page {
            token: self.token.clone(),
            offset,
            total: self.rows.len(),
            eligible: self.rows.iter().filter(|row| row.eligible).count(),
            rows: self.rows[offset..]
                .iter()
                .take(PAGE_SIZE)
                .cloned()
                .collect(),
        })
    }
}

#[tauri::command]
pub(crate) async fn library_exchange_export(
    window: tauri::WebviewWindow,
    database: tauri::State<'_, crate::DatabaseState>,
    state: tauri::State<'_, ExchangeState>,
    maintenance: tauri::State<'_, MaintenanceState>,
) -> Result<Option<Exported>> {
    caller(&window)?;
    let _maintenance = maintenance.admit_exchange()?;
    let _guard = state.0.try_lock().map_err(|_| busy())?;
    ready(&database)?.maintenance_path().map_err(public)?;
    let Some(path) = choose(&window, true, FilePurpose::Exchange).await? else {
        return Ok(None);
    };
    ready(&database)?
        .export_exchange(path)
        .await
        .map(Some)
        .map_err(public)
}

#[tauri::command]
pub(crate) async fn library_exchange_prepare(
    window: tauri::WebviewWindow,
    database: tauri::State<'_, crate::DatabaseState>,
    state: tauri::State<'_, ExchangeState>,
    maintenance: tauri::State<'_, MaintenanceState>,
) -> Result<Option<Page>> {
    caller(&window)?;
    let _maintenance = maintenance.admit_exchange()?;
    let mut session = state.0.try_lock().map_err(|_| busy())?;
    ready(&database)?.maintenance_path().map_err(public)?;
    session.pending = None;
    let Some(path) = choose(&window, false, FilePurpose::Exchange).await? else {
        return Ok(None);
    };
    let exchange = tokio::task::spawn_blocking(move || exchange::read(&path))
        .await
        .map_err(|_| busy())??;
    let rows = ready(&database)?
        .review_exchange(&exchange)
        .await
        .map_err(public)?;
    session.serial = session.serial.checked_add(1).ok_or_else(expired)?;
    let pending = Pending {
        token: session.serial.to_string(),
        exchange,
        rows,
    };
    let page = pending.page(0)?;
    session.pending = Some(pending);
    Ok(Some(page))
}

#[tauri::command]
pub(crate) fn library_exchange_page(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, ExchangeState>,
    token: String,
    offset: usize,
) -> Result<Page> {
    caller(&window)?;
    let session = state.0.try_lock().map_err(|_| busy())?;
    session
        .pending
        .as_ref()
        .filter(|pending| pending.token == token)
        .ok_or_else(expired)?
        .page(offset)
}

#[tauri::command]
pub(crate) async fn library_exchange_confirm(
    window: tauri::WebviewWindow,
    database: tauri::State<'_, crate::DatabaseState>,
    state: tauri::State<'_, ExchangeState>,
    request: Selection,
    maintenance: tauri::State<'_, MaintenanceState>,
) -> Result<usize> {
    caller(&window)?;
    let _maintenance = maintenance.admit_exchange()?;
    let mut session = state.0.try_lock().map_err(|_| busy())?;
    if session
        .pending
        .as_ref()
        .is_none_or(|pending| pending.token != request.token)
    {
        return Err(expired());
    }
    let pending = session.pending.take().ok_or_else(expired)?;
    ready(&database)?
        .import_exchange(&pending.exchange, &pending.rows, &request.selection)
        .await
        .map_err(public)
}

#[tauri::command]
pub(crate) fn library_exchange_cancel(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, ExchangeState>,
    token: String,
) -> Result<()> {
    caller(&window)?;
    let mut session = state.0.try_lock().map_err(|_| busy())?;
    if session
        .pending
        .as_ref()
        .is_some_and(|pending| pending.token == token)
    {
        session.pending = None;
    }
    Ok(())
}
