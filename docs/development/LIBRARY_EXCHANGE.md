# Manual library exchange v1

Under **Settings → Library export and import**, choose **Export manual library**
to create a new JSON file. Game Manager leaves existing destination files in
place. The file stores purely manual games and their effective metadata, manual
memberships and completion states, installation groups, and standalone launch
profiles including the default. A completed export reports the number of
records outside this scope.

Choose **Choose library file** to validate the exchange and review the games.
Review starts with every game unchecked. Existing game IDs and matching
standalone executable paths are disabled. Paths are compared lexically and
case-insensitively, including paths built from installation-relative profiles.
For shared executable paths in one file, at most one candidate is eligible.
Games with distinct IDs and no recorded executable can share a title.

Select individual games or choose **Select all eligible** to include every
eligible game across all review pages. Uncheck any games to exclude them.
**Clear selection** returns the review to zero selected. Choose **Import
selected games** to confirm the displayed count. Game Manager checks the
selection and duplicates again in the same transaction that writes
the new records. If eligibility changes or a write fails, the entire selection
is rolled back. Canceling the review writes nothing. Duplicate records retain
their existing local edits, installations, groups and launch profiles.

Version 1 accepts at most 25,000 games and 64 MiB per file. It validates
metadata and launch references using the same contracts as the editors and
displays review results in pages of 100. An export that exceeds either limit
fails without creating a destination file. Files may contain local paths and
literal launch arguments. Keep them private and verify imported configurations
before explicitly launching them. Paths are carried over exactly as configured.
Game Manager does not transfer game files, artwork, provider identities, or
application settings through exchange. Use database backup/restore for full
database recovery, with the separate artwork considerations documented in the
[local artwork report](M1.9_LOCAL_ARTWORK_VERIFICATION.md).

## Release gates

Review the exact candidate through the Windows Settings workflow with disposable
data. Confirm subset selection, cancellation, invalid files and stale matches,
transaction rollback, restart persistence and existing destination preservation.
Record the candidate tree, command results, and hosted quality status in the
private evidence record. Run release-scale checks with 15,000 and 25,000 games
and track installed-package lifecycle separately in the
[first library release gate](../ROADMAP.md#first-library-release--installed-windows-mvp).
