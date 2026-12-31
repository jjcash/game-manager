// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::storage::manual::{Action, MutationRequest};

fn fixture_game(id: char, title: &str, root: &Path, executable: &str) -> Game {
    let root = root.to_str().unwrap().to_owned();
    Game {
        id: id.to_string().repeat(32),
        metadata: Metadata {
            title: title.into(),
            release_date: Some("2020-02-29".into()),
            genre: Some("Puzzle".into()),
            developer: Some("Fixture studio".into()),
            favorite: true,
        },
        groups: vec!["Test editions".into()],
        entries: vec![Membership {
            source: "Fixture collection".into(),
            completion: "playing".into(),
            installations: vec![Install {
                settings: InstallationInput {
                    root_path_ref: root,
                    platform: "Windows".into(),
                    version: Some("1.1".into()),
                    detection_state: "unknown".into(),
                },
                group: Some(0),
                profiles: vec![Launch {
                    configuration: Configuration {
                        display_name: "Fixture launch".into(),
                        launcher_kind: "standalone".into(),
                        executable_ref: PathRef::InstallationRelative(executable.into()),
                        arguments: vec!["-test".into(), "value with spaces".into()],
                        working_directory_ref: Some(PathRef::InstallationRelative("Data".into())),
                    },
                    default: true,
                }],
            }],
        }],
    }
}

fn fixture_exchange(games: Vec<Game>) -> Exchange {
    let exchange = Exchange {
        format: FORMAT.into(),
        version: VERSION,
        games,
    };
    exchange.validate().unwrap();
    exchange
}

#[tokio::test]
async fn export_review_select_restart_and_repeat_preserve_the_manual_graph() {
    let root = tempfile::tempdir().unwrap();
    let original_path = root.path().join("original/library.sqlite3");
    let target_path = root.path().join("target/library.sqlite3");
    let package = root.path().join("exchange.json");
    let fixture_root = root.path().join("game-files");
    std::fs::create_dir(&fixture_root).unwrap();
    let executable = fixture_root.join("Alpha.exe");
    std::fs::write(&executable, b"inert fixture").unwrap();

    let mut alpha = fixture_game('a', "Alpha", &fixture_root, "Alpha.exe");
    let mut second = fixture_game('c', "Second copy", &fixture_root.join("Other"), "Beta.exe");
    second.entries[0].installations[0].profiles[0].default = false;
    second.entries[0].source = "Other fixture membership".into();
    alpha.entries.append(&mut second.entries);
    let original = fixture_exchange(vec![
        alpha,
        fixture_game('b', "Omitted game", &fixture_root, "Omitted.exe"),
    ]);
    let source = Database::initialize(&original_path).await.unwrap();
    let rows = source.review_exchange(&original).await.unwrap();
    assert_eq!(
        source
            .import_exchange(&original, &rows, &selected(&[0, 1]))
            .await
            .unwrap(),
        2
    );
    let exported = source.export_exchange(package.clone()).await.unwrap();
    assert_eq!((exported.games, exported.skipped), (2, 0));
    let first_bytes = std::fs::read(&package).unwrap();
    let overwrite = source.export_exchange(package.clone()).await.err().unwrap();
    assert_eq!(overwrite.code, ErrorCode::AlreadyExists);
    assert_eq!(std::fs::read(&package).unwrap(), first_bytes);
    source.close().await;

    let transfer = read(&package).unwrap();
    let target = Database::initialize(&target_path).await.unwrap();
    let discarded = target.review_exchange(&transfer).await.unwrap();
    assert_eq!(discarded[0].installations, 2);
    assert_eq!(discarded[0].profiles, 2);
    drop(discarded);
    assert_eq!(target.counts().await.unwrap().games, 0);

    let rows = target.review_exchange(&transfer).await.unwrap();
    for invalid in [&[][..], &[0, 0], &[2]] {
        assert_eq!(
            target
                .import_exchange(&transfer, &rows, &selected(invalid))
                .await
                .unwrap_err()
                .code,
            ErrorCode::InvalidRequest
        );
    }
    assert_eq!(
        target
            .import_exchange(&transfer, &rows, &selected(&[0]))
            .await
            .unwrap(),
        1
    );
    target.close().await;
    let target = Database::initialize(&target_path).await.unwrap();
    let id = &original.games[0].id;
    let restored = target.manual_details(id).await.unwrap();
    assert_eq!(restored.metadata.title, "Alpha");
    assert_eq!(
        restored.metadata.release_date.as_deref(),
        Some("2020-02-29")
    );
    assert_eq!(restored.metadata.genre.as_deref(), Some("Puzzle"));
    assert!(restored.metadata.favorite);
    assert_eq!(restored.groups[0].display_name, "Test editions");
    assert_eq!(restored.entries.len(), 2);
    assert!(
        restored
            .entries
            .iter()
            .all(|entry| entry.completion_status == "playing")
    );
    assert_eq!(restored.installations.len(), 2);
    assert!(
        restored
            .installations
            .iter()
            .all(|install| install.group_id.as_ref() == Some(&restored.groups[0].id))
    );
    let default = restored
        .profiles
        .iter()
        .find(|profile| Some(&profile.id) == restored.default_profile_id.as_ref())
        .unwrap();
    assert_eq!(
        default.configuration,
        original.games[0].entries[0].installations[0].profiles[0].configuration
    );

    target
        .manual_mutate(&MutationRequest {
            game_id: id.clone(),
            expected_revision: restored.revision,
            action: Action::Metadata {
                metadata: Metadata {
                    title: "Locally edited".into(),
                    ..restored.metadata
                },
            },
        })
        .await
        .unwrap();
    let repeated = target.review_exchange(&transfer).await.unwrap();
    assert!(!repeated[0].eligible);
    assert!(repeated[1].eligible);
    assert!(
        target
            .import_exchange(&transfer, &repeated, &selected(&[0]))
            .await
            .is_err()
    );
    let saved = target.manual_details(id).await.unwrap();
    assert_eq!(saved.metadata.title, "Locally edited");
    assert_eq!(saved.groups[0].id, restored.groups[0].id);
    assert_eq!(saved.default_profile_id, restored.default_profile_id);
    assert_eq!(target.counts().await.unwrap().games, 1);
    assert_eq!(std::fs::read(executable).unwrap(), b"inert fixture");
    assert!(!fixture_root.join("Other").exists());
    target.close().await;
}

#[tokio::test]
async fn executable_duplicates_and_stale_review_are_atomic() {
    let root = tempfile::tempdir().unwrap();
    let target = Database::initialize(&root.path().join("db/library.sqlite3"))
        .await
        .unwrap();
    let mut alias = fixture_game('b', "Alias", root.path(), "ALPHA.EXE");
    alias.entries[0].installations[0].profiles[0]
        .configuration
        .executable_ref =
        PathRef::AbsolutePath(root.path().join("ALPHA.EXE").to_str().unwrap().into());
    let exchange = fixture_exchange(vec![
        fixture_game('a', "Alpha", root.path(), "Alpha.exe"),
        alias,
        fixture_game('c', "Other", root.path(), "Other.exe"),
    ]);
    let rows = target.review_exchange(&exchange).await.unwrap();
    assert_eq!(
        rows.iter().map(|row| row.eligible).collect::<Vec<_>>(),
        vec![true, false, true]
    );
    let racing = fixture_exchange(vec![fixture_game(
        'd',
        "Existing",
        root.path(),
        "alpha.exe",
    )]);
    let race_rows = target.review_exchange(&racing).await.unwrap();
    target
        .import_exchange(&racing, &race_rows, &selected(&[0]))
        .await
        .unwrap();
    assert_eq!(
        target
            .import_exchange(&exchange, &rows, &all_eligible(&[]))
            .await
            .unwrap_err()
            .code,
        ErrorCode::Conflict
    );
    let reviewed_again = target.review_exchange(&exchange).await.unwrap();
    assert_eq!(
        reviewed_again
            .iter()
            .map(|row| row.eligible)
            .collect::<Vec<_>>(),
        vec![false, false, true]
    );
    assert_eq!(target.counts().await.unwrap().games, 1);
    target.close().await;
}

#[tokio::test]
async fn write_failure_rolls_back_every_table_and_can_be_retried() {
    let root = tempfile::tempdir().unwrap();
    let target = Database::initialize(&root.path().join("db/library.sqlite3"))
        .await
        .unwrap();
    let exchange = fixture_exchange(vec![
        fixture_game('a', "First", root.path(), "First.exe"),
        fixture_game('b', "Reject", root.path(), "Reject.exe"),
    ]);
    sqlx::query("CREATE TRIGGER fixture_reject BEFORE INSERT ON games WHEN NEW.title = 'Reject' BEGIN SELECT RAISE(ABORT, 'simulated write failure'); END")
        .execute(&target.pool).await.unwrap();
    let rows = target.review_exchange(&exchange).await.unwrap();
    assert!(
        target
            .import_exchange(&exchange, &rows, &all_eligible(&[]))
            .await
            .is_err()
    );
    for (table, query) in [
        ("games", "SELECT count(*) FROM games"),
        ("library_sources", "SELECT count(*) FROM library_sources"),
        ("library_entries", "SELECT count(*) FROM library_entries"),
        (
            "game_field_overrides",
            "SELECT count(*) FROM game_field_overrides",
        ),
        (
            "game_installations",
            "SELECT count(*) FROM game_installations",
        ),
        (
            "installation_groups",
            "SELECT count(*) FROM installation_groups",
        ),
        (
            "installation_group_members",
            "SELECT count(*) FROM installation_group_members",
        ),
        ("launch_profiles", "SELECT count(*) FROM launch_profiles"),
        (
            "game_launch_defaults",
            "SELECT count(*) FROM game_launch_defaults",
        ),
    ] {
        let count: i64 = sqlx::query_scalar(query)
            .fetch_one(&target.pool)
            .await
            .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    sqlx::query("DROP TRIGGER fixture_reject")
        .execute(&target.pool)
        .await
        .unwrap();
    assert_eq!(
        target
            .import_exchange(&exchange, &rows, &all_eligible(&[]))
            .await
            .unwrap(),
        2
    );
    target.close().await;
}

#[test]
fn file_validation_rejects_unsupported_format_and_invalid_bindings() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("exchange.json");
    let game = fixture_game('a', "Fixture", root.path(), "Test.exe");
    let valid = serde_json::json!({"format": FORMAT, "version": VERSION, "games": [game]});
    let mut cases = Vec::new();
    let mut wrong = valid.clone();
    wrong["version"] = 2.into();
    cases.push(wrong);
    let mut wrong = valid.clone();
    wrong["games"][0]["entries"][0]["installations"][0]["group"] = 1.into();
    cases.push(wrong);
    let mut wrong = valid.clone();
    wrong["games"][0]["entries"][0]["installations"][0]["profiles"][0]["configuration"]["executableRef"]
        ["value"] = r"..\Escape.exe".into();
    cases.push(wrong);
    let mut wrong = valid.clone();
    wrong["games"][0]["unexpected"] = true.into();
    cases.push(wrong);
    let mut wrong = valid.clone();
    let repeated = wrong["games"][0].clone();
    wrong["games"].as_array_mut().unwrap().push(repeated);
    cases.push(wrong);
    for wrong in cases {
        std::fs::write(&file, wrong.to_string()).unwrap();
        assert!(read(&file).is_err());
    }
    std::fs::write(&file, valid.to_string()).unwrap();
    assert_eq!(read(&file).unwrap().games.len(), 1);
}

#[test]
fn an_oversize_file_is_rejected_before_deserialization() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("oversize.json");
    std::fs::File::create(&file)
        .unwrap()
        .set_len(MAX_BYTES as u64 + 1)
        .unwrap();
    let error = read(&file).err().unwrap();
    assert_eq!(error.code, ErrorCode::InvalidRequest);
    assert!(error.message.contains("64 MiB"));
}

fn selected(indices: &[usize]) -> ImportSelection {
    ImportSelection::Selected {
        indices: indices.to_vec(),
    }
}

fn all_eligible(excluded: &[usize]) -> ImportSelection {
    ImportSelection::AllEligible {
        excluded: excluded.to_vec(),
    }
}

#[test]
fn import_selection_modes_accept_only_their_own_fields() {
    assert!(
        serde_json::from_str::<ImportSelection>(r#"{"mode":"allEligible","excluded":[]}"#).is_ok()
    );
    for rejected in [
        r#"{"excluded":[]}"#,
        r#"{"mode":"allEligible","indices":[0]}"#,
        r#"{"mode":"allEligible","excluded":[],"indices":[0]}"#,
        r#"{"mode":"selected","indices":[0],"excluded":[]}"#,
        r#"{"mode":"selected","indices":[-1]}"#,
    ] {
        assert!(
            serde_json::from_str::<ImportSelection>(rejected).is_err(),
            "{rejected}"
        );
    }
}

#[tokio::test]
async fn select_all_never_imports_duplicates_or_excluded_rows_and_repeat_is_safe() {
    let root = tempfile::tempdir().unwrap();
    let target = Database::initialize(&root.path().join("db/library.sqlite3"))
        .await
        .unwrap();
    let exchange = fixture_exchange(vec![
        fixture_game('a', "Alpha", root.path(), "Alpha.exe"),
        fixture_game('b', "Alias", root.path(), "alpha.exe"),
        fixture_game('c', "Other", root.path(), "Other.exe"),
    ]);
    let rows = target.review_exchange(&exchange).await.unwrap();
    assert_eq!(
        rows.iter().map(|row| row.eligible).collect::<Vec<_>>(),
        vec![true, false, true]
    );
    for bad in [&[1][..], &[2, 2], &[3], &[0, 2]] {
        assert_eq!(
            target
                .import_exchange(&exchange, &rows, &all_eligible(bad))
                .await
                .unwrap_err()
                .code,
            ErrorCode::InvalidRequest
        );
    }
    assert_eq!(target.counts().await.unwrap().games, 0);
    assert_eq!(
        target
            .import_exchange(&exchange, &rows, &all_eligible(&[2]))
            .await
            .unwrap(),
        1
    );
    let repeated = target.review_exchange(&exchange).await.unwrap();
    assert_eq!(
        repeated.iter().map(|row| row.eligible).collect::<Vec<_>>(),
        vec![false, false, true]
    );
    assert_eq!(
        target
            .import_exchange(&exchange, &repeated, &all_eligible(&[2]))
            .await
            .unwrap_err()
            .code,
        ErrorCode::InvalidRequest
    );
    assert_eq!(target.counts().await.unwrap().games, 1);
    assert_eq!(
        target
            .manual_details(&exchange.games[0].id)
            .await
            .unwrap()
            .metadata
            .title,
        "Alpha"
    );
    target.close().await;
}
