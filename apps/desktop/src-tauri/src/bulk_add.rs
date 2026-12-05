// SPDX-License-Identifier: GPL-3.0-or-later

use crate::storage::{ErrorCode, Result, StorageError, manual::bulk::BulkCandidate};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc};
use tokio::sync::Mutex;

#[derive(Default)]
pub(crate) struct BulkAddState(Arc<Mutex<Session>>);

#[derive(Default)]
struct Session {
    next_token: u64,
    pending: Option<Preview>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preview {
    token: String,
    candidates: Vec<BulkCandidate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Confirmation {
    token: String,
    selected_ids: Vec<u32>,
}

#[derive(Serialize)]
pub(crate) struct Outcome {
    created: usize,
}

fn error(code: ErrorCode, message: &'static str) -> StorageError {
    StorageError::new(code, "bulk_add", message)
}

fn busy() -> StorageError {
    error(
        ErrorCode::Conflict,
        "Another bulk add operation is in progress.",
    )
}

fn stale() -> StorageError {
    error(
        ErrorCode::Conflict,
        "This preview has expired. Choose the executables again.",
    )
}

fn require_main(window: &tauri::WebviewWindow) -> Result<()> {
    if window.label() != "main" {
        return Err(error(
            ErrorCode::InvalidRequest,
            "Bulk add is available from the main library window.",
        ));
    }
    Ok(())
}

fn ready(state: &crate::DatabaseState) -> Result<&crate::storage::Database> {
    if state
        .shutting_down
        .load(std::sync::atomic::Ordering::SeqCst)
    {
        return Err(error(ErrorCode::NotReady, "Game Manager is closing."));
    }
    state.ready().map_err(crate::commands::public_error)
}

impl Session {
    fn publish(&mut self, candidates: Vec<BulkCandidate>) -> Result<Preview> {
        self.next_token = self.next_token.checked_add(1).ok_or_else(stale)?;
        let preview = Preview {
            token: self.next_token.to_string(),
            candidates,
        };
        self.pending = Some(preview.clone());
        Ok(preview)
    }

    fn take(&mut self, token: &str) -> Result<Preview> {
        if self.pending.as_ref().is_none_or(|p| p.token != token) {
            return Err(stale());
        }
        self.pending.take().ok_or_else(stale)
    }

    fn cancel(&mut self, token: &str) {
        if self.pending.as_ref().is_some_and(|p| p.token == token) {
            self.pending = None;
        }
    }
}

#[tauri::command]
pub(crate) async fn bulk_add_prepare(
    window: tauri::WebviewWindow,
    database: tauri::State<'_, crate::DatabaseState>,
    state: tauri::State<'_, BulkAddState>,
) -> Result<Option<Preview>> {
    require_main(&window)?;
    ready(&database)?;
    let mut session = state.0.clone().try_lock_owned().map_err(|_| busy())?;
    session.pending = None;
    #[cfg(windows)]
    let owner = window
        .hwnd()
        .map_err(|_| error(ErrorCode::Io, "The executable picker is unavailable."))?
        .0 as usize;
    #[cfg(not(windows))]
    let owner = 0;
    // Keep admission occupied for the whole modal dialog, even if the IPC
    // receiver goes away while the blocking thread owns the picker.
    let (mut session, paths) = tokio::task::spawn_blocking(move || (session, pick(owner)))
        .await
        .map_err(|_| error(ErrorCode::Io, "The executable picker is unavailable."))?;
    let Some(paths) = paths? else {
        return Ok(None);
    };
    let candidates = ready(&database)?
        .preview_executable_bulk_add(paths)
        .await
        .map_err(crate::commands::public_error)?;
    Ok(Some(session.publish(candidates)?))
}

#[tauri::command]
pub(crate) async fn bulk_add_confirm(
    window: tauri::WebviewWindow,
    database: tauri::State<'_, crate::DatabaseState>,
    state: tauri::State<'_, BulkAddState>,
    request: Confirmation,
) -> Result<Outcome> {
    require_main(&window)?;
    let mut session = state.0.try_lock().map_err(|_| busy())?;
    let database = ready(&database)?;
    let preview = session.take(&request.token)?;
    let created = database
        .confirm_executable_bulk_add(&preview.candidates, &request.selected_ids)
        .await
        .map_err(crate::commands::public_error)?
        .len();
    Ok(Outcome { created })
}

#[tauri::command]
pub(crate) fn bulk_add_cancel(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, BulkAddState>,
    token: String,
) -> Result<()> {
    require_main(&window)?;
    state.0.try_lock().map_err(|_| busy())?.cancel(&token);
    Ok(())
}

#[cfg(windows)]
fn pick(owner: usize) -> Result<Option<Vec<PathBuf>>> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;

    let mut buffer = vec![0u16; 32768];
    let filter: Vec<u16> = "Windows executables\0*.exe\0\0".encode_utf16().collect();
    let title: Vec<u16> = "Choose game executables\0".encode_utf16().collect();
    // SAFETY: zero initializes optional fields. The buffers and owner window
    // remain valid through the synchronous dialog call. No hooks are installed.
    let mut options: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    options.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    options.hwndOwner = owner as _;
    options.lpstrFile = buffer.as_mut_ptr();
    options.nMaxFile = buffer.len() as u32;
    options.lpstrFilter = filter.as_ptr();
    options.lpstrTitle = title.as_ptr();
    options.Flags = OFN_EXPLORER
        | OFN_ALLOWMULTISELECT
        | OFN_FILEMUSTEXIST
        | OFN_PATHMUSTEXIST
        | OFN_NOCHANGEDIR
        | OFN_NODEREFERENCELINKS
        | OFN_DONTADDTORECENT;
    // SAFETY: all pointers refer to live storage with the specified lengths.
    if unsafe { GetOpenFileNameW(&mut options) } == 0 {
        // SAFETY: obtains the result of the immediately preceding dialog call.
        return match unsafe { CommDlgExtendedError() } {
            0 => Ok(None),
            FNERR_BUFFERTOOSMALL => Err(selection_limit()),
            _ => Err(error(
                ErrorCode::Io,
                "The executable picker could not open.",
            )),
        };
    }
    parse_selection(&buffer).map(Some)
}

#[cfg(not(windows))]
fn pick(_: usize) -> Result<Option<Vec<PathBuf>>> {
    Err(error(
        ErrorCode::InvalidRequest,
        "The executable picker requires Windows.",
    ))
}

#[cfg(windows)]
fn selection_limit() -> StorageError {
    error(
        ErrorCode::InvalidRequest,
        "Choose fewer executables at a time. Bulk add supports up to 100 paths per selection.",
    )
}

#[cfg(windows)]
fn parse_selection(buffer: &[u16]) -> Result<Vec<PathBuf>> {
    use crate::storage::manual::bulk::MAX_CANDIDATES;
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::Component};

    let invalid = || {
        error(
            ErrorCode::InvalidRequest,
            "The picker returned an invalid path.",
        )
    };
    let end = buffer
        .windows(2)
        .position(|pair| pair == [0, 0])
        .ok_or_else(invalid)?;
    let mut fields = buffer[..end].split(|&unit| unit == 0);
    let first = PathBuf::from(OsString::from_wide(fields.next().ok_or_else(invalid)?));
    if !first.is_absolute() {
        return Err(invalid());
    }
    let mut paths = Vec::new();
    for field in fields {
        if paths.len() == MAX_CANDIDATES {
            return Err(selection_limit());
        }
        let name = PathBuf::from(OsString::from_wide(field));
        let mut components = name.components();
        if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
            return Err(invalid());
        }
        paths.push(first.join(name));
    }
    if paths.is_empty() {
        paths.push(first);
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replaced_or_consumed_token_cannot_confirm() {
        let mut session = Session::default();
        let first = session.publish(Vec::new()).unwrap();
        let second = session.publish(Vec::new()).unwrap();
        assert!(session.take(&first.token).is_err());
        assert!(session.take(&second.token).is_ok());
        assert!(session.take(&second.token).is_err());
    }

    #[test]
    fn cancellation_only_discards_the_matching_preview() {
        let mut session = Session::default();
        let first = session.publish(Vec::new()).unwrap();
        let second = session.publish(Vec::new()).unwrap();
        session.cancel(&first.token);
        assert!(session.take(&second.token).is_ok());
        let third = session.publish(Vec::new()).unwrap();
        session.cancel(&third.token);
        assert!(session.take(&third.token).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn windows_picker_decodes_single_and_multiple_paths() {
        fn parse(text: &str) -> Result<Vec<PathBuf>> {
            parse_selection(&text.encode_utf16().collect::<Vec<_>>())
        }
        assert_eq!(
            parse("C:\\Games\\One.exe\0\0").unwrap(),
            [PathBuf::from(r"C:\Games\One.exe")]
        );
        assert_eq!(
            parse("C:\\Games\0One.exe\0Jeu 2.exe\0\0").unwrap(),
            [
                PathBuf::from(r"C:\Games\One.exe"),
                PathBuf::from(r"C:\Games\Jeu 2.exe")
            ]
        );
        assert!(parse("C:\\Games\0..\\One.exe\0\0").is_err());
        assert!(parse("C:\\Games\0One.exe\0").is_err());
        let too_many = format!("C:\\Games\0{}\0", "One.exe\0".repeat(101));
        assert!(parse(&too_many).is_err());
    }
}
