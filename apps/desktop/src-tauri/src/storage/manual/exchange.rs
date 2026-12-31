// SPDX-License-Identifier: GPL-3.0-or-later
//! Version 1 manual-library exchange, independent of SQLite backup files.
use super::{
    Details, InstallationInput, Metadata, application, bulk, details, entry, id, insert_game,
    installation, text,
};
use crate::storage::{
    Database, ErrorCode, Result, StorageError,
    launch_profiles::{Configuration, PathRef, write},
    maintenance::local_path,
};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::{
    collections::HashSet,
    fs::File,
    future::poll_fn,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const FORMAT: &str = "game-manager-manual-library";
const VERSION: u32 = 1;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_GAMES: usize = 25_000;
const MAX_RELATED: usize = 100;
pub(crate) const PAGE_SIZE: usize = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Exchange {
    format: String,
    version: u32,
    games: Vec<Game>,
}

#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum ImportSelection {
    Selected { indices: Vec<usize> },
    AllEligible { excluded: Vec<usize> },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Game {
    id: String,
    metadata: Metadata,
    groups: Vec<String>,
    entries: Vec<Membership>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Membership {
    source: String,
    completion: String,
    installations: Vec<Install>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Install {
    settings: InstallationInput,
    group: Option<usize>,
    profiles: Vec<Launch>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Launch {
    configuration: Configuration,
    default: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Row {
    pub(crate) index: usize,
    title: String,
    installations: usize,
    profiles: usize,
    example_executable: Option<String>,
    pub(crate) eligible: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Exported {
    games: usize,
    skipped: usize,
}

fn error(code: ErrorCode, message: &str) -> StorageError {
    StorageError::new(code, "library_exchange", message)
}

fn invalid(message: &str) -> StorageError {
    error(ErrorCode::InvalidRequest, message)
}

fn io(error_value: std::io::Error) -> StorageError {
    if error_value.kind() == std::io::ErrorKind::AlreadyExists {
        return error(
            ErrorCode::AlreadyExists,
            "Choose a new file name. Export never overwrites files.",
        );
    }
    error(
        ErrorCode::Io,
        "Could not read or write the library file. Check the selected drive and permissions.",
    )
}

fn check_file(path: &Path) -> Result<()> {
    local_path(path)?;
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    {
        return Err(invalid("Choose a .json library exchange file."));
    }
    Ok(())
}

pub(crate) fn read(path: &Path) -> Result<Exchange> {
    check_file(path)?;
    if !std::fs::symlink_metadata(path).map_err(io)?.is_file() {
        return Err(invalid("Choose an ordinary library exchange file."));
    }
    let resolved = path.canonicalize().map_err(io)?;
    check_file(&resolved)?;
    let file = File::open(resolved).map_err(io)?;
    let metadata = file.metadata().map_err(io)?;
    if !metadata.is_file() {
        return Err(invalid("Choose an ordinary library exchange file."));
    }
    if metadata.len() > MAX_BYTES as u64 {
        return Err(invalid("Library exchange files are limited to 64 MiB."));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() > MAX_BYTES {
        return Err(invalid("Library exchange files are limited to 64 MiB."));
    }
    let exchange: Exchange = serde_json::from_slice(&bytes).map_err(|_| {
        invalid("Invalid library exchange file. Expected Game Manager library JSON.")
    })?;
    exchange.validate()?;
    Ok(exchange)
}

impl Exchange {
    fn validate(&self) -> Result<()> {
        if self.format != FORMAT || self.version != VERSION {
            return Err(invalid("Unsupported library exchange format or version."));
        }
        if self.games.len() > MAX_GAMES {
            return Err(invalid(
                "A library exchange file can contain at most 25,000 games.",
            ));
        }
        let mut ids = HashSet::with_capacity(self.games.len());
        for game in &self.games {
            if !ids.insert(&game.id) {
                return Err(invalid("The exchange file contains a repeated game ID."));
            }
            game.validate()?;
        }
        Ok(())
    }
}

impl Game {
    fn validate(&self) -> Result<()> {
        if self.id.len() != 32
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(invalid("Invalid manual game ID."));
        }
        self.metadata.validate()?;
        if self.entries.is_empty()
            || self.entries.len() > MAX_RELATED
            || self.groups.len() > MAX_RELATED
        {
            return Err(invalid(
                "A game has an unsupported number of memberships or groups.",
            ));
        }
        for group in &self.groups {
            text(group, 80, true)?;
        }
        let mut installs = 0;
        let mut profiles = 0;
        let mut defaults = 0;
        for membership in &self.entries {
            text(&membership.source, 80, true)?;
            if !matches!(
                membership.completion.as_str(),
                "not_started" | "playing" | "completed" | "abandoned"
            ) {
                return Err(invalid("Invalid completion status in the exchange file."));
            }
            let mut roots = HashSet::new();
            for install in &membership.installations {
                installs += 1;
                let settings = install.settings.validate()?;
                if installs > MAX_RELATED
                    || !roots.insert(settings.root_path_ref)
                    || install
                        .group
                        .is_some_and(|index| index >= self.groups.len())
                {
                    return Err(invalid(
                        "Invalid installation or group reference in the exchange file.",
                    ));
                }
                for launch in &install.profiles {
                    profiles += 1;
                    defaults += usize::from(launch.default);
                    if profiles > MAX_RELATED || defaults > 1 {
                        return Err(invalid(
                            "A game has too many profiles or more than one default.",
                        ));
                    }
                    launch.configuration.validate()?;
                }
            }
        }
        Ok(())
    }

    fn from_details(details: Details) -> Result<Self> {
        let mut entries = Vec::new();
        for entry in details.entries {
            let mut installations = Vec::new();
            for install in details
                .installations
                .iter()
                .filter(|row| row.entry_id == entry.id)
            {
                let group = install
                    .group_id
                    .as_ref()
                    .map(|id| {
                        details
                            .groups
                            .iter()
                            .position(|group| &group.id == id)
                            .ok_or_else(|| {
                                invalid("The library contains an invalid group reference.")
                            })
                    })
                    .transpose()?;
                let profiles = details
                    .profiles
                    .iter()
                    .filter(|profile| profile.installation_id == install.id)
                    .map(|profile| Launch {
                        default: details.default_profile_id.as_ref() == Some(&profile.id),
                        configuration: profile.configuration.clone(),
                    })
                    .collect();
                installations.push(Install {
                    settings: InstallationInput {
                        root_path_ref: install.root_path_ref.clone(),
                        platform: install.platform.clone(),
                        version: install.version.clone(),
                        detection_state: install.detection_state.clone(),
                    },
                    group,
                    profiles,
                });
            }
            entries.push(Membership {
                source: entry.source_name,
                completion: entry.completion_status,
                installations,
            });
        }
        let game = Self {
            id: details.id,
            metadata: details.metadata,
            groups: details
                .groups
                .into_iter()
                .map(|group| group.display_name)
                .collect(),
            entries,
        };
        game.validate()?;
        Ok(game)
    }

    fn installs(&self) -> impl Iterator<Item = &Install> {
        self.entries.iter().flat_map(|entry| &entry.installations)
    }

    fn executables(&self) -> impl Iterator<Item = String> {
        self.installs().flat_map(|install| {
            install
                .profiles
                .iter()
                .map(|profile| match &profile.configuration.executable_ref {
                    PathRef::AbsolutePath(value) => value.clone(),
                    PathRef::InstallationRelative(value) => format!(
                        "{}\\{value}",
                        install.settings.root_path_ref.trim().trim_end_matches('\\')
                    ),
                })
        })
    }
}

async fn existing_games(
    connection: &mut SqliteConnection,
    wanted: &HashSet<&str>,
) -> Result<HashSet<String>> {
    let mut matches = HashSet::new();
    let mut rows = sqlx::query_scalar::<_, String>("SELECT id FROM games").fetch(connection);
    while let Some(row) = poll_fn(|cx| rows.as_mut().poll_next(cx)).await {
        let id = row?;
        if wanted.contains(id.as_str()) {
            matches.insert(id);
            if matches.len() == wanted.len() {
                break;
            }
        }
    }
    Ok(matches)
}

async fn review(connection: &mut SqliteConnection, records: &[&Game]) -> Result<Vec<Row>> {
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let keys = records
        .iter()
        .flat_map(|game| game.executables())
        .map(|path| bulk::path_key(&path))
        .collect();
    let ids = records.iter().map(|game| game.id.as_str()).collect();
    let existing_ids = existing_games(connection, &ids).await?;
    let mut occupied = bulk::duplicates(connection, &keys).await?;
    let mut rows = Vec::with_capacity(records.len());
    for (index, game) in records.iter().enumerate() {
        let keys: HashSet<_> = game
            .executables()
            .map(|path| bulk::path_key(&path))
            .collect();
        let eligible = !existing_ids.contains(&game.id) && occupied.is_disjoint(&keys);
        if eligible {
            occupied.extend(keys);
        }
        rows.push(Row {
            index,
            title: game.metadata.title.trim().to_owned(),
            installations: game.installs().count(),
            profiles: game.installs().map(|install| install.profiles.len()).sum(),
            example_executable: game.executables().next(),
            eligible,
        });
    }
    Ok(rows)
}

async fn insert(connection: &mut SqliteConnection, game: &Game) -> Result<()> {
    insert_game(connection, &game.id, &game.metadata).await?;
    let mut groups = Vec::with_capacity(game.groups.len());
    for name in &game.groups {
        let group = id(connection).await?;
        sqlx::query("INSERT INTO installation_groups(id,game_id,display_name) VALUES (?,?,?)")
            .bind(&group)
            .bind(&game.id)
            .bind(name.trim())
            .execute(&mut *connection)
            .await?;
        groups.push(group);
    }
    for membership in &game.entries {
        let entry_id = entry(connection, &game.id, &membership.source).await?;
        sqlx::query("UPDATE library_entries SET completion_status=? WHERE id=?")
            .bind(&membership.completion)
            .bind(&entry_id)
            .execute(&mut *connection)
            .await?;
        for install in &membership.installations {
            let installation_id =
                installation(connection, &game.id, &entry_id, None, &install.settings).await?;
            if let Some(group) = install.group {
                sqlx::query(
                    "INSERT INTO installation_group_members(installation_id,group_id) VALUES (?,?)",
                )
                .bind(&installation_id)
                .bind(&groups[group])
                .execute(&mut *connection)
                .await?;
            }
            for launch in &install.profiles {
                let profile = id(connection).await?;
                write(
                    connection,
                    &profile,
                    &installation_id,
                    &launch.configuration,
                    true,
                )
                .await?;
                if launch.default {
                    sqlx::query(
                        "INSERT INTO game_launch_defaults(game_id,profile_id) VALUES (?,?)",
                    )
                    .bind(&game.id)
                    .bind(&profile)
                    .execute(&mut *connection)
                    .await?;
                }
            }
        }
    }
    Ok(())
}

impl Database {
    pub(crate) async fn review_exchange(&self, exchange: &Exchange) -> Result<Vec<Row>> {
        self.maintenance_path()?;
        let mut tx = self.pool.begin().await?;
        application(&mut tx).await?;
        let records: Vec<_> = exchange.games.iter().collect();
        let rows = review(&mut tx, &records).await?;
        tx.commit().await?;
        Ok(rows)
    }

    pub(crate) async fn import_exchange(
        &self,
        exchange: &Exchange,
        preview: &[Row],
        selection: &ImportSelection,
    ) -> Result<usize> {
        self.maintenance_path()?;
        let indices = match selection {
            ImportSelection::Selected { indices } => indices,
            ImportSelection::AllEligible { excluded } => excluded,
        };
        if preview.len() != exchange.games.len() || indices.len() > preview.len() {
            return Err(invalid("Selection is outside the exchange file."));
        }
        let mut seen = HashSet::with_capacity(indices.len());
        for &index in indices {
            if !seen.insert(index) || !preview.get(index).is_some_and(|row| row.eligible) {
                return Err(invalid("Selection must reference distinct eligible games."));
            }
        }
        let records: Vec<_> = match selection {
            ImportSelection::Selected { indices } => indices
                .iter()
                .map(|&index| &exchange.games[index])
                .collect(),
            ImportSelection::AllEligible { .. } => exchange
                .games
                .iter()
                .zip(preview)
                .enumerate()
                .filter(|(index, (_, row))| row.eligible && !seen.contains(index))
                .map(|(_, (game, _))| game)
                .collect(),
        };
        if records.is_empty() {
            return Err(invalid("Select eligible games to import."));
        }
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        application(&mut tx).await?;
        if review(&mut tx, &records)
            .await?
            .iter()
            .any(|row| !row.eligible)
        {
            return Err(error(
                ErrorCode::Conflict,
                "A selected game now matches the library. Review the file again.",
            ));
        }
        for game in &records {
            insert(&mut tx, game).await?;
        }
        tx.commit().await?;
        Ok(records.len())
    }

    pub(crate) async fn export_exchange(&self, path: PathBuf) -> Result<Exported> {
        let database = self.maintenance_path()?;
        check_file(&path)?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Choose a file with a parent directory."))?
            .to_owned();
        let parent_real = parent.canonicalize().map_err(io)?;
        local_path(&parent_real)?;
        let database_parent = database
            .parent()
            .ok_or_else(|| invalid("Library directory unavailable."))?
            .canonicalize()
            .map_err(io)?;
        if parent_real.starts_with(database_parent) {
            return Err(invalid(
                "Save the exchange file outside the library database directory.",
            ));
        }
        let mut tx = self.pool.begin().await?;
        application(&mut tx).await?;
        let path = parent_real.join(
            path.file_name()
                .ok_or_else(|| invalid("Choose a filename."))?,
        );
        let total: i64 = sqlx::query_scalar("SELECT count(*) FROM games")
            .fetch_one(&mut *tx)
            .await?;
        let games: Vec<String> = sqlx::query_scalar(
            "SELECT g.id FROM games g WHERE g.origin='manual' AND EXISTS(SELECT 1 FROM library_entries e WHERE e.game_id=g.id) AND NOT EXISTS(SELECT 1 FROM library_entries e JOIN library_sources s ON s.id=e.source_id WHERE e.game_id=g.id AND (s.source_type<>'manual' OR e.external_item_id IS NOT NULL)) ORDER BY g.id LIMIT ?",
        ).bind((MAX_GAMES + 1) as i64).fetch_all(&mut *tx).await?;
        if games.len() > MAX_GAMES {
            return Err(invalid("Export supports at most 25,000 manual games."));
        }
        let mut bytes =
            br#"{"format":"game-manager-manual-library","version":1,"games":["#.to_vec();
        for (index, id) in games.iter().enumerate() {
            let game = Game::from_details(details(&mut tx, id).await?)?;
            let encoded = serde_json::to_vec(&game)
                .map_err(|_| invalid("Could not encode the manual library."))?;
            if bytes.len() + encoded.len() + 3 > MAX_BYTES {
                return Err(invalid(
                    "The selected library exceeds the 64 MiB exchange limit.",
                ));
            }
            if index != 0 {
                bytes.push(b',');
            }
            bytes.extend(encoded);
        }
        bytes.extend_from_slice(b"]}");
        tx.commit().await?;
        tokio::task::spawn_blocking(move || publish(&parent_real, &path, &bytes))
            .await
            .map_err(|_| error(ErrorCode::Io, "Could not complete the library export."))??;
        Ok(Exported {
            games: games.len(),
            skipped: total as usize - games.len(),
        })
    }
}

fn publish(parent: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(io)?;
    file.write_all(bytes).map_err(io)?;
    file.as_file().sync_all().map_err(io)?;
    file.persist_noclobber(path).map_err(|err| io(err.error))?;
    Ok(())
}

#[cfg(test)]
mod tests;
