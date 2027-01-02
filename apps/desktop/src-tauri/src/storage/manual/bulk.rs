// SPDX-License-Identifier: GPL-3.0-or-later
//! Review a bounded batch of executable paths supplied by the native picker.
use super::{CreateRequest, InstallationInput, Metadata, application, create_record, id, text};
use crate::storage::{
    Database, ErrorCode, Result, StorageError,
    launch_profiles::{Configuration, PathRef, write},
};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::{
    collections::HashSet,
    future::poll_fn,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub(crate) const MAX_CANDIDATES: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Status {
    Eligible,
    Duplicate,
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileStamp {
    size: u64,
    modified: SystemTime,
    created: Option<SystemTime>,
}

impl FileStamp {
    fn read(path: &Path) -> Option<Self> {
        let metadata = path.metadata().ok()?;
        metadata.is_file().then_some(Self {
            size: metadata.len(),
            modified: metadata.modified().ok()?,
            created: metadata.created().ok(),
        })
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BulkCandidate {
    id: u32,
    name: String,
    path: String,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(skip)]
    stamp: Option<FileStamp>,
}

fn error(code: ErrorCode, message: &str) -> StorageError {
    StorageError::new(code, "bulk_add", message)
}

fn stale() -> StorageError {
    error(
        ErrorCode::Conflict,
        "A selected executable changed or was added elsewhere. Choose the files again to review a fresh preview.",
    )
}

fn configuration(path: &str) -> Result<(InstallationInput, Configuration)> {
    PathRef::AbsolutePath(path.into()).validate()?;
    let executable = Path::new(path);
    if !executable
        .extension()
        .is_some_and(|value| value.eq_ignore_ascii_case("exe"))
    {
        return Err(error(
            ErrorCode::InvalidRequest,
            "Choose a Windows .exe file.",
        ));
    }
    let root = executable.parent().and_then(Path::to_str).ok_or_else(|| {
        error(
            ErrorCode::InvalidPath,
            "Executable must have a local installation directory.",
        )
    })?;
    let filename = executable
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            error(
                ErrorCode::InvalidPath,
                "Executable filename is unavailable.",
            )
        })?;
    let installation = InstallationInput {
        root_path_ref: root.into(),
        platform: "windows".into(),
        version: None,
        detection_state: "present".into(),
    }
    .validate()?;
    let profile = Configuration {
        display_name: "Play".into(),
        launcher_kind: "standalone".into(),
        executable_ref: PathRef::InstallationRelative(filename.into()),
        arguments: Vec::new(),
        working_directory_ref: None,
    };
    profile.validate()?;
    Ok((installation, profile))
}

fn review(id: u32, path: PathBuf) -> BulkCandidate {
    let name = path
        .file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let mut candidate = BulkCandidate {
        id,
        name: name.into_owned(),
        path: path.to_string_lossy().into_owned(),
        status: Status::Invalid,
        message: None,
        stamp: None,
    };
    let validate = || {
        let path_string = path.to_str().ok_or_else(|| {
            error(
                ErrorCode::InvalidPath,
                "Executable path cannot be saved as text.",
            )
        })?;
        configuration(path_string)?;
        let display_name = text(&candidate.name, 200, true)?;
        let stamp = FileStamp::read(&path).ok_or_else(|| {
            error(
                ErrorCode::InvalidPath,
                "Executable is unavailable or is not a file.",
            )
        })?;
        Ok::<_, StorageError>((display_name, stamp))
    };
    match validate() {
        Ok((name, stamp)) => {
            candidate.name = name;
            candidate.status = Status::Eligible;
            candidate.stamp = Some(stamp);
        }
        Err(error) => candidate.message = Some(error.message),
    }
    candidate
}

// Match saved launch paths lexically and case-insensitively without probing
// existing library files. This does not resolve hard links or reparse aliases.
pub(super) fn path_key(path: &str) -> String {
    path.to_lowercase()
}

pub(super) async fn duplicates(
    connection: &mut SqliteConnection,
    keys: &HashSet<String>,
) -> Result<HashSet<String>> {
    let mut found = HashSet::new();
    if keys.is_empty() {
        return Ok(found);
    }
    // Stream only the executable path column. Memory is bounded by the request
    // even when a large library has many profiles for the same executable.
    let mut rows = sqlx::query_scalar::<_, String>(
        r"SELECT CASE p.executable_kind
               WHEN 'installationRelative' THEN rtrim(i.root_path_ref,'\') || '\' || p.executable_value
               ELSE p.executable_value END
           FROM launch_profiles p JOIN game_installations i ON i.id=p.installation_id
           WHERE p.launcher_kind='standalone'",
    )
    .fetch(connection);
    while let Some(row) = poll_fn(|cx| rows.as_mut().poll_next(cx)).await {
        let key = path_key(&row?);
        if keys.contains(&key) {
            found.insert(key);
            if found.len() == keys.len() {
                break;
            }
        }
    }
    Ok(found)
}

impl Database {
    pub(crate) async fn preview_executable_bulk_add(
        &self,
        paths: Vec<PathBuf>,
    ) -> Result<Vec<BulkCandidate>> {
        if paths.len() > MAX_CANDIDATES {
            return Err(error(
                ErrorCode::InvalidRequest,
                "Choose at most 100 executables.",
            ));
        }
        let mut candidates = tokio::task::spawn_blocking(move || {
            paths
                .into_iter()
                .enumerate()
                .map(|(index, path)| review(index as u32, path))
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|_| error(ErrorCode::Io, "Could not review the selected files."))?;
        let keys = candidates
            .iter()
            .filter(|row| row.status == Status::Eligible)
            .map(|row| path_key(&row.path))
            .collect();
        let mut reader = self.pool.acquire().await?;
        application(&mut reader).await?;
        let existing = duplicates(&mut reader, &keys).await?;
        let mut seen = HashSet::new();
        for row in &mut candidates {
            if row.status != Status::Eligible {
                continue;
            }
            let key = path_key(&row.path);
            let message = if existing.contains(&key) {
                "A launch profile already uses this executable."
            } else if !seen.insert(key) {
                "This executable is already in this selection."
            } else {
                continue;
            };
            row.status = Status::Duplicate;
            row.message = Some(message.into());
            row.stamp = None;
        }
        Ok(candidates)
    }

    pub(crate) async fn confirm_executable_bulk_add(
        &self,
        candidates: &[BulkCandidate],
        selected_ids: &[u32],
    ) -> Result<Vec<String>> {
        if selected_ids.is_empty() || selected_ids.len() > MAX_CANDIDATES {
            return Err(error(
                ErrorCode::InvalidRequest,
                "Choose 1–100 eligible candidates.",
            ));
        }
        let mut keys = HashSet::new();
        let mut selected = Vec::with_capacity(selected_ids.len());
        for &id in selected_ids {
            let row = candidates
                .get(id as usize)
                .filter(|row| row.id == id && row.status == Status::Eligible)
                .ok_or_else(|| {
                    error(
                        ErrorCode::InvalidRequest,
                        "Only eligible preview rows can be added.",
                    )
                })?;
            if !keys.insert(path_key(&row.path)) {
                return Err(error(
                    ErrorCode::InvalidRequest,
                    "Select each executable only once.",
                ));
            }
            selected.push(row.clone());
        }
        // Recheck the selected files before acquiring the SQLite writer. The
        // app stores launch configuration only and cannot lock external files.
        let selected = tokio::task::spawn_blocking(move || {
            for row in &selected {
                let current = FileStamp::read(Path::new(&row.path));
                if current.is_none() || current != row.stamp {
                    return Err(stale());
                }
            }
            Ok(selected)
        })
        .await
        .map_err(|_| error(ErrorCode::Io, "Could not recheck the selected files."))??;

        application(&mut *self.pool.acquire().await?).await?;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        application(&mut tx).await?;
        if !duplicates(&mut tx, &keys).await?.is_empty() {
            return Err(stale());
        }
        let mut created = Vec::with_capacity(selected.len());
        for row in selected {
            let (installation, config) = configuration(&row.path)?;
            let request = CreateRequest {
                metadata: Metadata {
                    title: row.name,
                    release_date: None,
                    genre: None,
                    developer: None,
                    favorite: false,
                },
                source_name: "Manual".into(),
                installation: Some(installation),
            };
            let game = create_record(&mut tx, &request, &request.metadata.validate()?).await?;
            let installation_id: String = sqlx::query_scalar(
                "SELECT i.id FROM game_installations i JOIN library_entries e ON e.id=i.entry_id WHERE e.game_id=?",
            )
            .bind(&game)
            .fetch_one(&mut *tx)
            .await?;
            let profile_id = id(&mut tx).await?;
            write(&mut tx, &profile_id, &installation_id, &config, true).await?;
            created.push(game);
        }
        tx.commit().await?;
        Ok(created)
    }
}

#[cfg(all(test, windows))]
mod tests;
