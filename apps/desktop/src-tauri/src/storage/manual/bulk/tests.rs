// SPDX-License-Identifier: GPL-3.0-or-later
use super::{super::Action, *};
use crate::storage::{launch_profiles, manual::MutationRequest};
use tempfile::TempDir;

async fn fixture() -> (TempDir, Database) {
    let root = tempfile::tempdir().unwrap();
    let db = Database::initialize(&root.path().join("library.sqlite3"))
        .await
        .unwrap();
    (root, db)
}

fn executable(root: &TempDir, name: &str) -> PathBuf {
    let file = root.path().join(name);
    std::fs::write(&file, b"disposable executable fixture").unwrap();
    file
}

#[tokio::test]
async fn preview_and_cancellation_write_nothing_and_confirmation_only_writes_selected() {
    let (root, db) = fixture().await;
    let first = executable(&root, "Untouched.exe");
    let second = executable(&root, "Selected Game.EXE");
    let invalid = executable(&root, "Readme.txt");
    let directory = root.path().join("Fake.exe");
    std::fs::create_dir(&directory).unwrap();
    let paths = vec![first, second, invalid, directory];
    let preview = db.preview_executable_bulk_add(paths.clone()).await.unwrap();
    assert_eq!(preview[0].status, Status::Eligible);
    assert_eq!(preview[1].name, "Selected Game");
    assert_eq!(preview[2].status, Status::Invalid);
    assert_eq!(preview[3].status, Status::Invalid);
    assert_eq!(db.counts().await.unwrap().games, 0);
    drop(preview);
    assert_eq!(db.counts().await.unwrap().games, 0);

    let preview = db.preview_executable_bulk_add(paths).await.unwrap();
    for invalid in [&[][..], &[2], &[1, 1], &[100]] {
        let err = db
            .confirm_executable_bulk_add(&preview, invalid)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidRequest);
    }
    assert_eq!(db.counts().await.unwrap().games, 0);
    let created = db
        .confirm_executable_bulk_add(&preview, &[1])
        .await
        .unwrap();
    assert_eq!(created.len(), 1);
    let saved = db.manual_details(&created[0]).await.unwrap();
    assert_eq!(saved.metadata.title, "Selected Game");
    assert_eq!(
        saved.installations[0].root_path_ref,
        root.path().to_str().unwrap()
    );
    assert_eq!(saved.profiles.len(), 1);
    assert_eq!(
        saved.profiles[0].configuration.executable_ref,
        PathRef::InstallationRelative("Selected Game.EXE".into())
    );
    assert_eq!(db.counts().await.unwrap().games, 1);
    db.close().await;
}

#[tokio::test]
async fn repeat_matches_relative_and_absolute_profiles_without_touching_edits_or_grouping() {
    let (root, db) = fixture().await;
    let alpha = executable(&root, "Alpha.exe");
    let beta = executable(&root, "Beta.exe");
    let preview = db
        .preview_executable_bulk_add(vec![alpha.clone(), beta.clone(), alpha.clone()])
        .await
        .unwrap();
    assert_eq!(preview[2].status, Status::Duplicate);
    let games = db
        .confirm_executable_bulk_add(&preview, &[0, 1])
        .await
        .unwrap();
    let details = db.manual_details(&games[0]).await.unwrap();
    db.manual_mutate(&MutationRequest {
        game_id: games[0].clone(),
        expected_revision: details.revision,
        action: Action::SaveGroup {
            group_id: None,
            display_name: "My copies".into(),
        },
    })
    .await
    .unwrap();
    let details = db.manual_details(&games[0]).await.unwrap();
    db.manual_mutate(&MutationRequest {
        game_id: games[0].clone(),
        expected_revision: details.revision,
        action: Action::AssignGroup {
            installation_id: details.installations[0].id.clone(),
            group_id: Some(details.groups[0].id.clone()),
        },
    })
    .await
    .unwrap();
    let details = db.manual_details(&games[0]).await.unwrap();
    let profile = &details.profiles[0];
    db.manual_mutate(&MutationRequest {
        game_id: games[0].clone(),
        expected_revision: details.revision,
        action: Action::LaunchProfile {
            action: launch_profiles::Action::Save {
                profile_id: profile.id.clone(),
                expected_profile_revision: profile.revision,
                configuration: Configuration {
                    executable_ref: PathRef::AbsolutePath(alpha.to_str().unwrap().to_uppercase()),
                    ..profile.configuration.clone()
                },
            },
        },
    })
    .await
    .unwrap();
    let details = db.manual_details(&games[0]).await.unwrap();
    db.manual_mutate(&MutationRequest {
        game_id: games[0].clone(),
        expected_revision: details.revision,
        action: Action::Metadata {
            metadata: Metadata {
                title: "My title".into(),
                favorite: true,
                ..details.metadata
            },
        },
    })
    .await
    .unwrap();
    let before_repeat = db.manual_details(&games[0]).await.unwrap();

    let repeat = db
        .preview_executable_bulk_add(vec![alpha, beta])
        .await
        .unwrap();
    assert!(repeat.iter().all(|row| row.status == Status::Duplicate));
    let rejected = db
        .confirm_executable_bulk_add(&repeat, &[0])
        .await
        .unwrap_err();
    assert_eq!(rejected.code, ErrorCode::InvalidRequest);
    let after_repeat = db.manual_details(&games[0]).await.unwrap();
    assert_eq!(after_repeat.metadata.title, "My title");
    assert!(after_repeat.metadata.favorite);
    assert_eq!(after_repeat.revision, before_repeat.revision);
    assert_eq!(
        after_repeat.installations[0].group_id.as_ref(),
        Some(&before_repeat.groups[0].id)
    );
    assert_eq!(
        after_repeat.profiles[0].configuration,
        before_repeat.profiles[0].configuration
    );
    assert_eq!(db.counts().await.unwrap().games, 2);
    db.close().await;
}

#[tokio::test]
async fn stale_file_and_competing_add_reject_an_entire_selection() {
    let (root, db) = fixture().await;
    let alpha = executable(&root, "Alpha.exe");
    let beta = executable(&root, "Beta.exe");
    let paths = vec![alpha.clone(), beta.clone()];
    let preview = db.preview_executable_bulk_add(paths.clone()).await.unwrap();
    std::fs::write(&beta, b"changed length").unwrap();
    let stale = db
        .confirm_executable_bulk_add(&preview, &[0, 1])
        .await
        .unwrap_err();
    assert_eq!(stale.code, ErrorCode::Conflict);
    assert_eq!(db.counts().await.unwrap().games, 0);

    let preview = db.preview_executable_bulk_add(paths).await.unwrap();
    let competing = db.preview_executable_bulk_add(vec![beta]).await.unwrap();
    db.confirm_executable_bulk_add(&competing, &[0])
        .await
        .unwrap();
    let stale = db
        .confirm_executable_bulk_add(&preview, &[0, 1])
        .await
        .unwrap_err();
    assert_eq!(stale.code, ErrorCode::Conflict);
    assert_eq!(db.counts().await.unwrap().games, 1);
    let remaining = db.preview_executable_bulk_add(vec![alpha]).await.unwrap();
    assert_eq!(remaining[0].status, Status::Eligible);
    db.close().await;
}

#[tokio::test]
async fn write_failure_on_second_profile_rolls_back_first_game_and_all_related_writes() {
    let (root, db) = fixture().await;
    let preview = db
        .preview_executable_bulk_add(vec![
            executable(&root, "first.exe"),
            executable(&root, "second.exe"),
        ])
        .await
        .unwrap();
    sqlx::query(
        "CREATE TRIGGER fail_second_profile BEFORE INSERT ON launch_profiles
                 WHEN NEW.executable_value='second.exe'
                 BEGIN SELECT RAISE(ABORT, 'Fixture write failure'); END",
    )
    .execute(&db.pool)
    .await
    .unwrap();

    let failure = db
        .confirm_executable_bulk_add(&preview, &[0, 1])
        .await
        .unwrap_err();
    assert_eq!(failure.code, ErrorCode::Database);
    let counts = db.counts().await.unwrap();
    assert_eq!(
        (
            counts.games,
            counts.library_sources,
            counts.library_entries,
            counts.installations
        ),
        (0, 0, 0, 0)
    );
    let profiles: i64 = sqlx::query_scalar("SELECT count(*) FROM launch_profiles")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(profiles, 0);
    db.close().await;
}
