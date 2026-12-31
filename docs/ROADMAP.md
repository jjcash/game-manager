# Roadmap

Status: **M0 conditionally closed under accepted ADR-007 (2026-10-28), retaining exceptions E1–E5; M1.1 manual persistence and M1.2 Steam contract/fixtures are verified. M1.3 remains incomplete.** See [M1.2 evidence](development/M1.2_STEAM_DISCOVERY_VERIFICATION.md) and [PROJECT_STATUS](PROJECT_STATUS.md). Historical M0 sections record task-time decisions; original misses and release obligations remain. Accepted [ADR-008](decisions/ADR-008-steam-local-discovery-threat-model-b.md) records Steam discovery model B; M1.3C alone is authorized after that ADR merges into `main`, from a clean baseline containing it.

## M0 — Performance-validation prototype

- [x] Tauri desktop window with one dark theme — M0.1 native window and Rust IPC verified; see [evidence](development/M0.1_VERIFICATION.md).
- [x] SQLite database with 15,000 realistic synthetic game records — M0.2 also verifies 500, 2,000, 5,000, 12,320 and 25,000; see [database evidence](development/M0.2_VERIFICATION.md).
- [x] Virtualized Details View over actual Rust/SQLite summaries, bounded caching and keyboard navigation — M0.3.
- [x] Title/release sorting UI in both directions, stable ID ties and explicit NULL handling - M0.4.
- [x] Rust title substring search plus installation/source/year filters, bounded counts/windows - M0.4.
- [x] Real local synthetic thumbnails with bounded jobs/queue/result/disk caches - M0.5; see [artwork evidence](development/M0.5_VERIFICATION.md).
- [x] Synthetic background-load simulator with bounded progress, scheduling and safe cancellation — M0.6; isolated fixtures only.
- [x] Approve conditional M0 gate disposition — user accepted ADR-007 on 2026-10-28 with E1–E5; original misses and unverified release conditions remain.
- [x] Record initial Details View readiness, scrolling/frame intervals, IPC/query durations and memory point samples at 500, 12,320, 15,000 and 25,000 — M0.3; wider startup/load/long-session work remains open.
- [x] Run comparable real NVMe and HDD synthetic measurements — M0.7C reversed placement/load controls; M0.8 supplemental controls. OS-cold and lower-memory results are not implied.

Scale fixtures through 500, 2,000, 5,000, 12,320, 15,000 and 25,000 records. Use the known Ryzen 5 4500/64 GB system as one reference, plus lower-memory testing. Record release build/version, hardware, storage placement, cache state, dataset seed/version and concurrent work. TAS retains the original provisional targets; the M0.8 matrix distinguishes verified passes, misses and unverified conditions. Use the documented build/format/lint/test commands.

Exit: reproducible 15,000-game measurements and a documented architecture assessment; stress findings at 25,000. Keep M0 synthetic and independent of real stores/game installations.

### M0.1.1 — Continuous Integration Foundation

This CI foundation follows the verified M0.1 bootstrap. Its GitHub verification remains outstanding; the user's subsequent request separately authorized M0.2. See the [CI verification report](development/M0.1.1_CI_VERIFICATION.md) for commands, results, pinned versions, and limitations.

- [x] Prepare a Windows GitHub Actions workflow for pull requests to `main`, pushes to `main`, and manual runs.
- [x] Configure existing quality/build commands, pinned tools/actions, frozen dependency installation, dependency-only caches, least-privilege permissions, and cancellation of superseded runs.
- [x] Validate workflow structure and pass equivalent Windows local quality checks, frontend/Rust tests, and the release frontend/native build.
- [ ] Complete M0.1.1: approve commit/push, obtain a successful GitHub run, and record its URL/result. Local checks alone do not complete this milestone.

No installer publishing, deployment, signing, or benchmark gates are part of M0.1.1.

### M0.2 — SQLite Foundation and Synthetic Game Dataset

- [x] Rust-owned SQLx SQLite initialization, embedded checksummed migration, foreign keys on every connection, bounded pool and evaluated WAL configuration.
- [x] Initial canonical games, sources, library entries and installations with constraints/indexes; prototype simplifications documented.
- [x] Deterministic seed-configured generation at all six required sizes, with multi-entry/multi-copy relationships and bounded bulk transactions.
- [x] Explicit isolated benchmark paths, create-new/no-overwrite safety, purpose markers, incomplete-generation handling and Git exclusions.
- [x] Typed status/count/bounded summary services and narrow read-only commands; original app status behavior retained.
- [x] Verify initialization/reopen, constraints, pool FK policy, pagination, generation, path failures and migration/partial-batch failure preservation with disposable fixtures.
- [x] Record release database initialization/generation, closed file sizes and indexed title/release page timings at all sizes; preserve SSD environment, seed, parameters and iteration evidence.
- [x] Frontend checks, all-feature Rust formatting/Clippy/tests, release native build, isolated native smoke check, and documentation.

Complete; see [M0.2 verification](development/M0.2_VERIFICATION.md). These database-only results do not complete M0. HDD, OS-cold, lower-memory, scrolling, artwork and concurrent-background-work evidence remain outstanding. No real user/game data was used, and no Git commit or push was performed.

M0.3 subsequently connects this service to the actual frontend; see the verified slice below.

### M0.3 — Virtualized Details View and Frontend Performance Validation

- [x] Narrow typed info/window IPC, structured errors, existing 200-row server limit and deterministic canonical ordering.
- [x] TanStack Virtual fixed-height Details View, bounded TanStack Query pages, one active native page invocation and Zustand UI selection/position.
- [x] Loading, empty, partial failure/retry, refresh generations, stale-response cleanup, keyboard navigation and stable selection tests.
- [x] Explicit read-only synthetic dataset configuration, purpose/migration/completion/count validation and development diagnostics.
- [x] Pass existing/new checks (19 frontend and 18 Rust tests), production frontend and native Tauri builds.
- [x] Real native runs twice each at 500, 12,320, 15,000 and 25,000; actual end rows, wheel/rapid/distributed scrolling, selection, return navigation and emulated viewport/scaling.
- [x] Record timing/frame/memory evidence and limitations; inspect native 15,000-game UI and missing-database failure without creating a database.

Complete within this scope; see [M0.3 verification](development/M0.3_VERIFICATION.md). Initial usable Library commits measured 113.9–179.6 ms from component creation. Peak mounted rows were 26, retained page entries six and active native page invocations one. IPC tail latency and occasional long frames remain findings to investigate; no FPS, controlled cold-start or sustained-memory target is claimed. Physical Windows scaling, HDD and lower-memory validation remain outstanding. No commit/push or M0.4 work was performed during M0.3. M0.4 was subsequently authorized and is recorded below.

### M0.4 - Search, Filtering and Sorting

- [x] Typed validated criteria, parameterized Rust/SQLite predicates, correct canonical counts, bounded stable windows and allowlisted sort directions.
- [x] Literal substring/case/Unicode/punctuation semantics; benchmark FTS5 trigram against LIKE and document the selected scan-based strategy without a production index/migration.
- [x] Installation/source/year composition, global canonical summaries, inclusive years and explicit NULL/tie ordering.
- [x] Debounced accessible controls, reset/clear, distinct empty/no-match/error states, no stale results, focus/selection/scroll handling and bounded cancellation/cache behavior.
- [x] Pass 24 frontend and 23 Rust tests plus all local quality checks, production frontend/native builds.
- [x] Fifty-iteration database/plans scenarios at four sizes, 72 native query scenarios, and two 15,000-game M0.3 browsing comparisons.
- [x] Investigate correlated-count regressions and long frames; retain measured stress limitations rather than claiming every provisional budget achieved.

Complete within this scope; see [M0.4 verification](development/M0.4_VERIFICATION.md). Membership queries reduced the installed count-plus-page p95 from 295.17 to 101.24 ms at 15,000, while 25,000 still reached 262.10 ms. Native bounds remain 26 rows/six pages/one library request. Occasional long query-workload frames, HDD/lower-memory and sustained-memory checks remain open. No artwork/import/job work, commit/push or M0.5 implementation was performed. This describes the M0.4 handoff; the separately authorized M0.5 follows below.

### M0.5 - Bounded synthetic artwork and thumbnail pipeline

Complete within the synthetic prototype scope; see [M0.5 verification](development/M0.5_VERIFICATION.md). Real local thumbnails appear in the virtualized Details View through ID-only Rust access. Source byte/pixel limits, two jobs, a 32-entry frontend queue, 128-entry result caches and 256-file/4-MiB derived disk storage are enforced. Originals, thumbnails and temporary files have separate ownership; missing/corrupt assets preserve library interaction. No provider, importer, real-game scan or mod feature was added.

All local quality checks, 29 frontend/32 Rust tests and production builds passed; normal optimized startup and disabled benchmark selection were verified in an isolated root. Eight UI runs at 500/12,320/15,000/25,000, saturated-cache IPC/SQL probes, matched browsing controls, a CPU profile and a 20-pass memory run are documented. Primary release-scale installed SQL p95 reached 140.69 ms under continuous artwork; stress reached 299.79 ms. Long frames and shared-resource contention remain open. The longer short-run memory observation does not complete all M0 memory/hardware goals.

M0.6 was subsequently authorized and is recorded below. Query architecture/index changes remain a separate proposal.

### M0.6 - Synthetic background load and responsiveness

Complete within the synthetic prototype scope; see [M0.6 verification](development/M0.6_VERIFICATION.md). Tokio scheduling enforces one active/two queued jobs, a two-worker shared resource ceiling, bounded progress/history, typed state/failure and cooperative cancellation. Hashing/parsing and short workload write batches use independently generated disposable databases with the existing four-connection pool. Canonical benchmarks and ordinary application databases remain isolated. Normal production binaries omit job handlers and controls.

All applicable local quality checks, 36 frontend/44 Rust tests (28 default), production/benchmark builds and normal-launch isolation passed. Forty primary conditions at 500/12,320/15,000/25,000 retain 3,200 metadata and 3,200 page samples, with worker/backoff repeats, matched no-thumbnail mixed work, existing native regression drivers, paired M0.5/M0.6 artifacts, memory cycles, renderer traces and graceful shutdown/restart. Cancellation/failure preserves exact valid partial counts, not false completion.

The 150-ms filter/sort goal is not generally met, including some 15,000 cases; stress installed/not-installed/combined costs remain open. One worker reduces some query tails at slower artwork readiness; default stays two pending broader evidence. Reproduced long tasks are predominantly renderer Layout in focused traces, but the CSS trigger and unprofiled 235-ms outlier remain unknown. Memory is measured, not proven strictly bounded. HDD/lower-memory and long-session M0 gates remain open. M0.7A, M0.7B and M0.7C were subsequently authorized and are recorded below. No real importer, commit or push is included.

### M0.7A — Renderer layout profiling and optimization

Complete within this investigation scope; see [M0.7A verification](development/M0.7A_VERIFICATION.md).

- [x] Reproduce the installed-complement → all/release-descending transition with deterministic 15,000/25,000 fixtures and inspect renderer Layout wall/CPU/object/frame evidence.
- [x] Control CSS/DOM/diagnostics/artwork/order effects; isolate first-use Japanese font work and retain failed reproduction attempts.
- [x] Scope an optional explicit local fallback to titles; reject the broader global-font candidate and preserve placeholder/interface fonts, appearance and virtualization behavior.
- [x] Repeat alternating native artifact comparisons, warm trials, hidden diagnostics/no-artwork controls and matched untraced runs; record mixed commit/script/scroll findings without claiming every latency target passed.
- [x] Verify regression/accessibility semantics, real narrow-window resizing, existing native browsing/query scenarios, local checks/builds and normal-production isolation.
- [x] Preserve historical reports/outliers, correct process-memory ancestry sampling and document remaining font/frame/memory/layout limitations.

Median largest Layout is 58.822 → 31.838 ms at 15,000 and 78.020 → 20.271 ms at 25,000. No long task was observed in the 12 final-candidate first-use conditions, while some frame p99, script/commit and later-scroll measurements remain higher. Bounds stay 26 mounted rows/six pages/one active library request. The 235-ms historical task, legacy 718-MiB aggregate point, existing header offset/focus contrast and broader M0 hardware/startup/long-session gate remain open. No SQL/index/migration, worker-default, integration, mod, cloud or mobile work is included.

M0.7B and M0.7C were subsequently authorized and are recorded below.

### M0.7B — SQLite query and latency optimization

Complete within this investigation scope; see [M0.7B verification](development/M0.7B_VERIFICATION.md).

- [x] Establish a clean merged M0.7A baseline and measure foreground SQL before changing query behavior.
- [x] Capture actual bound SQL/plans and split count/page/ID selection/projection/acquisition; evaluate seven query shapes and two disposable covering-index candidates.
- [x] Select present-entry sets with indexed canonical membership, using existing indexes and no migration/count cache/denormalization; preserve exact M0.4 semantics.
- [x] Repeat 500/12,320/15,000/25,000 baseline/candidate SQL comparisons, including all sorts, complements, composed criteria and deep pages, with exact row/count checks and retained tails.
- [x] Verify presence/membership writes, concurrent WAL snapshots, existing cancellation/generations, all local checks/builds and ordinary production isolation.
- [x] Run native artwork/background controls, reverse-order repeats, direct filtered-window arrival probes, existing browsing/query scenarios, M0.7A font/layout controls and paired memory cycles; document mixed results.

Installed SQL count+page p95 improves 110.67/132.80 → 53.35/53.31 ms at 15,000 and 215.79/194.86 → 67.43/70.42 ms at 25,000. Native two-artwork-worker installed IPC p95 improves 149.0 → 79.5 and 307.3 → 139.5 ms. Forty untraced load conditions, four focused trace/four memory controls, 144 query scenarios and 320 filtered-window arrivals preserve 26 rows/six pages/one library request. Some not-installed/deep/write-load paths regress; stress title-tail pages still exceed 50 ms and process memory grows during the sampled cycles. These results do not complete the wider M0 gate.

At the M0.7B handoff, deep-page/write-load variability, finer arrival timing, longer memory, HDD/lower-memory and startup were open. M0.7C's subsequent findings follow; no integrations or later product work is included.

### M0.7C — Integrated performance and resource validation

Complete within the investigation scope; see [M0.7C verification](development/M0.7C_VERIFICATION.md). **The overall M0 performance gate remains open.**

- [x] Verify the merged M0.7B baseline, preserve binaries/hashes/reference seed and previous reports, and define remaining provisional budgets.
- [x] Reproduce first/deep pages under ordinary/artwork/write/mixed work; capture actual SQL/plans, pool/service/full invoke/protocol/target/full-window stages and order-reversed historical artifacts.
- [x] Run separated sustained memory controls, real cache saturation/eviction and four 150-cycle matched combined captures, with per-PID age-validated process memory, JS heap, jobs and idle recovery.
- [x] Compare zero/one/two artwork workers, CPU/hash/write/mixed jobs and foreground backoff in repeated reversed order; add active visible-thumbnail readiness and retain defaults after tradeoff assessment.
- [x] Measure whole-process/backend/shell/Library/rows/images startup separately; identify retained OS caches and unavailable creation/presentation/cold boundaries.
- [x] Test actual HDD/NVMe, bounded HDD contention and targeted relationship distributions; explicitly leave lower-RAM/other physical scaling unverified with future procedures.
- [x] Preserve title/placeholder fonts, geometry/focus/selection, pagination/stale-response/request/cache/job bounds; run automated and applicable native regressions/builds and production-isolation smoke.
- [x] Consolidate pass/fail/unverified budgets, limitations, historical outliers and remaining-M0 recommendations without claiming a passed wider gate.

Integrated page p95 exceeds 50 ms at release/stress, some stress command pairs exceed 150 ms, and release whole-app warm startup misses one second. Long mixed captures show finite late stabilization and idle recovery, without proving leak freedom. High membership/copy fanout exposes additional page costs. No SQL/index/schema/cache/default/admission change is adopted. The 235-ms task, 718-MiB historical point, physical lower-RAM/scaling, OS-cold and actual displayed-frame evidence remain open; the 15-pixel header offset/focus contrast remain separate UI follow-ups. Any next task needs separate authorization within remaining M0; M1 is not started. No commit or push.

### M0.7D - Whole-process startup profiling and optimization

Complete as an investigation; see [M0.7D verification](development/M0.7D_VERIFICATION.md). **The overall M0 performance gate remains open.**

- [x] Preserve the merged M0.7C baseline, retained artifacts, original reports and all seed-42 fixture hashes.
- [x] Add bounded monotonic/UTC native phase marks, frontend/navigation boundaries, separate window-construction profiling and explicit legacy/buffered/off observer controls.
- [x] Run 156 ordinary timing launches across 500/12,320/15,000/25,000 and zero/two artwork workers, with release-scale reversed-order repetitions; retain faster/worse cohorts and fresh/reused profiles.
- [x] Measure the dominant synchronous window/WebView aggregate separately from small application setup and database phases; record unavailable privileged system attribution.
- [x] Retain production initialization after rejecting unproven optimizations; preserve actual loaded-row usability and initialization errors/recovery.
- [x] Pass automated checks, both native builds, isolated normal launches and representative release/stress browsing/query/font/layout/artwork/job/native-resize regressions.

Final 15,000-game native-timing-off medians remain **1,034.6 / 1,128.6 ms** with zero/two workers. Window construction profiles are about **717-917 ms**, application setup **3-4 ms**, database tasks **21-39 ms** in small reused-profile controls. No WebView2-internal, AV, DLL or scheduling cause is fabricated; WPR cannot start in the current non-elevated session. No production optimization or uniform startup improvement is claimed, and worse artifact-associated differences remain unresolved. Page/load tails and prior M0 limitations remain open. M0.7E was subsequently authorized with the query scope below; further startup optimization is deferred. No commit or push.

### M0.7E — Relationship-heavy and deep-page query cost/benefit investigation

Complete as an investigation; see [M0.7E verification](development/M0.7E_VERIFICATION.md). **Accept the documented query limitation; retain M0.7B production queries. The M0 gate remains open.**

- [x] Confirm M0.7D merged baseline and preserve reference/derivative fixtures and historical reports.
- [x] Characterize exact counts, sorted IDs, bounded summaries, full pages, pool acquisition and native invoke/target/full-window costs separately.
- [x] Compare reference, sparse/dense, two justified intermediate recipes and existing extreme fanout; explicitly separate structural plausibility from unsupported prevalence.
- [x] Measure bounded query-only candidates and a representative covering-index screen, retain regressions and apply the cost-benefit stop rule.
- [x] Complete 32 matched/reversed native deep conditions and 16 continuous artwork/mixed conditions at 15k/25k; preserve one failed writer-guard attempt, safe-prefix audit and successful repeat.
- [x] Retain canonical/search/source/date/order/arbitrary-jump/resource/font behavior; pass final automated checks, native regressions, both build modes and normal-build isolation.
- [x] Revert the temporary production candidate, document zero added production DB storage/write/migration cost, remaining budgets and next-task recommendation.

Ordinary 15k benefits are modest/inconsistent; selected extreme page-p95 savings of 125–263 ms remain far over 50 ms and do not establish expected usage. Sparse and native release-scale regressions prevent a global change. No cache, flag, FTS, migration, keyset-only pagination, worker/pool increase, startup refactor or real integration is introduced. Remaining hardware/presentation/resource gates need separate disposition; M1 does not start automatically. No commit or push.

### M0.8 — Final M0 performance gate disposition

The [disposition report](development/M0.8_GATE_DISPOSITION.md) consolidates original numerical targets, technical passes/failures/unverified conditions, cost-benefit judgments and proposed exceptions. Focused tests reproduce deliberate writer-pool exhaustion and verify surfaced failure, cancellation, valid prefixes and recovery; they do not establish the historical unexpected timeout's cause. No pool/deadline/scheduler/query/startup change is selected.

**Accepted: conditional M0 closure with documented exceptions, by explicit user instruction on 2026-10-28.** [ADR-007](decisions/ADR-007-conditional-m0-performance-gate.md) records acceptance; the gate checkbox above records conditional closure. Original PRD/TAS/DSS targets stay unchanged. Missing low-RAM/cold-start/compositor evidence and feature-specific acceptance remain release/product obligations. No open-ended profiling or SQL program is proposed.

After approval, recommend a separately authorized small M1 core library-foundation slice. Do not start importing, providers, mod work or M1 automatically. Reopen only for the documented correctness/resource/representative-performance conditions, with a plausible cost-effective remedy. No commit or push.

## M1 — Library foundation

### M1.1 — Persistent Manual Library Foundation

**Complete and verified 2026-10-28.** Manual creation, explicit user metadata overrides, manual memberships and installation metadata, safe metadata-only removal, transactional persistence, restart and bounded Details View integration. Schema v2 extends application databases only; frozen generator-v1 benchmarks stay schema v1. See [verification](development/M1.1_VERIFICATION.md) for 45 frontend/37 default/60 benchmark-feature Rust tests, both native builds, persistence/isolation and 15k/25k regressions. No commit, push or later work is performed or authorized.

### M1.2 — Steam Local Discovery Contract and Fixtures

**Complete within scope, verified 2026-10-28:** local-source research, conservative installation/cache/ownership/account evidence, stable provider identity and user-override contracts, synthetic bounded parsers and adversarial fixtures. No production Steam read/import/write path or schema change. See [verification](development/M1.2_STEAM_DISCOVERY_VERIFICATION.md) for 17 contract tests, 46 frontend/54 default/77 benchmark-feature Rust tests, both native builds and persistence/isolation checks. A minimal modal Tab-boundary regression fix preserves the original native assertions. M0 E1–E5 remain accepted; M1.1 identity semantics remain intact.

Recommended next **separately authorized** slice: M1.3 read-only installed-app discovery preview with native metadata-root permissions, Windows confinement/race tests, bounded paging, warnings and cancellation. No account-file reads, binary caches, networking, catalog commit or entitlement claim. A later persistent-import milestone needs explicit provider origins/mappings/value storage and tested v2 migration. No M1.3 work is authorized or started by this recommendation.

### M1.3 — Steam read-only preview: incomplete

The [M1.3 stop](development/M1.3_STEAM_PREVIEW_VERIFICATION.md), [M1.3A investigation](development/M1.3A_WINDOWS_READER_SECURITY.md) and [M1.3B decision review](development/M1.3B_STEAM_DISCOVERY_DECISION.md) remain historical evidence. No safe native reader, production Steam discovery IPC or preview is implemented or verified. Accepted [ADR-008](decisions/ADR-008-steam-local-discovery-threat-model-b.md) supersedes the stronger M1.2/M1.3A provenance confinement requirement **only for credentials-free local Steam installed-app discovery**. It excludes deliberate same-user sensitive-file substitution from the confidentiality guarantee and does not guarantee exclusive hard-link provenance; observed multiple links must still be rejected before content reads. Consent, native identity/no-reparse access, exact allowlists, read-only bounds, privacy and fail-closed behavior remain required.

### M1.3C — Isolated Windows Steam Metadata Reader Feasibility

**Attempted from clean merged ADR-008 baseline `ea616e9`; security gate incomplete.** The [M1.3C feasibility report](development/M1.3C_WINDOWS_READER_FEASIBILITY.md) records an actual isolated Rust candidate, 11 native passes, a failed root-replacement fixture and unavailable symlink coverage. Recommendation: **defer Steam local discovery**. No safe reader is certified; parser integration and scan benchmarks were not undertaken. The unverified exit requirements below remain unchecked.

- [ ] Build a small isolated Rust candidate for one explicitly selected disposable local NTFS root, native retained root identity, literal relative `steamapps` access and exact manifest leaves.
- [ ] Verify no-reparse/conservative object validation, observed hard-link rejection before content reads, bounded existing-file read-only access, ordinary concurrent-update checks, cancellation and handle cleanup.
- [ ] Exercise disposable junctions, symlinks where available, root replacement, hard links, locked/unlocked external sentinels, malformed paths, concurrent changes, limits and cancellation; distinguish attempted opens from actual content reads and record gaps.
- [ ] Integrate the existing M1.2 manifest parser only after native access tests pass.
- [ ] Record implementation, supported Windows/filesystem scope, actual native tests, untested cases, resources, quality checks, changed files and cost-benefit assessment in `docs/development/M1.3C_WINDOWS_READER_FEASIBILITY.md`; recommend exactly one of “Resume M1.3” or “Defer Steam local discovery” under ADR-008's criteria, then stop.

No production UI/IPC, persistent grants, real Steam scanning, authentication/account access, game-directory traversal, migrations, importing/catalog writes or other storefront integrations. Manual-library architecture and M0 policy stay unchanged. No model A claim, automatic M1.3 resumption, later milestone, commit or push. M1.3 remains incomplete even if M1.3C succeeds; inconclusive evidence is not a successful reader.

### M1.4 — Offline library backup and restore

Explicitly authorized after deferring Steam discovery, from merged M1.3C closeout `7566c65`. Complete within the current-schema, local-storage scope in [M1.4 verification](development/M1.4_BACKUP_RESTORE_VERIFICATION.md) and [ADR-009](decisions/ADR-009-offline-library-restore-lifecycle.md). This brings database-only backup/restore forward from broader M5 reliability acceptance; it does not close M5 or certify arbitrary power loss. M1.3 remains incomplete and Steam discovery deferred.

- [x] Consistent committed SQLite snapshot, validation, disposable output and publication without overwriting.
- [x] Application-purpose/current-schema compatibility, integrity, relationships and overrides; no migration of selected backups.
- [x] Confirmed staging, process lock, closed-pool restart boundary, original preservation, startup replacement/verification and repeatable recovery tests.
- [x] Compact typed Settings workflow with native file pickers and explicit replacement confirmation.
- [x] Final optimized native workflow/restart and second launch, manual-library/isolation/startup-error and 15k/25k regressions; scoped verification report and screenshots.

No cloud, schedules, provider discovery/importing, launching or mod management. Retain M0 E1–E5 and all historical Steam research. No commit, push, merge or later milestone is authorized.

### M1.5 - Installation grouping and LaunchProfile identity contract

**Locally complete and verified 2026-10-29**, separately authorized from merged M1.4 `8ce5b51`. See [verification](development/M1.5_INSTALLATION_GROUPING_VERIFICATION.md) and [ADR-010](decisions/ADR-010-installation-grouping-and-launch-profile-identity.md).

- [x] Stable per-game user groups across memberships, one/zero groups per installation, explicit create/rename/assign/unassign/removal and restart persistence.
- [x] Forward application schema v3 with populated-v2 preservation, exact v2/v3 backup compatibility and active-copy-only upgrade/recovery; frozen benchmarks remain v1.
- [x] Compact bounded editor, conflict/focus/cancellation behavior, provider/override/presence preservation and metadata-only deletion.
- [x] Separate installation-bound LaunchProfile identity/lifecycle/default/revision contract with deterministic test-only associations; no production launch schema or engine.
- [x] 56 frontend/79 default/102 feature Rust tests, both warnings-denied Clippy configurations, both optimized Windows builds, native restart/backup/isolation and 15k/25k query/browsing regressions; six frozen fixture hashes unchanged.

M1.5 merged through PR #20 with passing GitHub CI; its original report retains task-time local status. M1.3 remains incomplete and Steam discovery deferred; M0 exceptions remain accepted. No commit, push, merge or subsequent milestone automatically.

### M1.6 - Manual LaunchProfile persistence and configuration

**Locally complete and verified 2026-10-29**, separately authorized from clean merged M1.5 `e50af1b` after PR #20 CI passed. See [verification](development/M1.6_LAUNCH_PROFILE_VERIFICATION.md).

- [x] User-owned standalone profiles with independent IDs/revisions and immutable installation bindings; explicit create/edit/duplicate/confirmed removal.
- [x] Tagged Windows lexical references, literal ordered argument arrays and optional working-directory references; no filesystem access or game execution.
- [x] Explicit revision-checked per-game defaults and restrictive installation/membership/manual-game deletion; group independence retained.
- [x] Forward schema v4, exact v2/v3/v4 snapshot validation, active-copy-only migration/recovery and preserved selected/original bytes.
- [x] Bounded 100-profile editor, native keyboard/restart/restore/isolation checks, 60 frontend/84 default/107 feature Rust tests, both Clippy configurations/builds and 15k/25k regressions; six frozen fixture hashes unchanged.

Mixed latency and worsened 25k deep-page tails remain documented under unchanged ADR-007; no query optimization is adopted. Launching, process execution, discovery/storefront integration and mod deployment remain outside this slice. M1.6 subsequently merged through PR #21 at `e69f781`, confirmed by the user and Git baseline before separately authorized M1.7. The historical report remains unchanged. No new remote CI claim is made.

### M1.7 - Standalone launch safety contract and native feasibility

**Locally complete within the isolated synthetic scope, 2026-10-29**, separately authorized from clean merged M1.6 `e69f781`. See [verification](development/M1.7_STANDALONE_LAUNCH_FEASIBILITY.md) and **proposed** [ADR-011](decisions/ADR-011-standalone-launch-execution-contract.md).

- [x] Execution-specific threat model and narrow future ID/revision/authorization contract, preserving ADR-010 and schema v4.
- [x] Test-only persisted preparation/revalidation and deterministic reference/working-directory policy; direct unelevated Win32 candidate with literal arguments and a NUL-only handle allowlist.
- [x] Harmless native fixtures verify argument vectors, stale context, native failures, privilege/handle boundaries, repeat/concurrent children and parent-exit behavior.
- [x] 12 native/96 default/119 feature Rust/60 frontend tests, both Clippy configurations and optimized Windows builds; production isolation and six frozen hashes unchanged.

Recommendation A: proceed to M1.8 production standalone launch **only with separate authorization**, real UI/IPC and maintenance admission, creation-only semantics and production-specific tests. No production launch command/action, schema or backup change is included here. ADR-011 is not automatically accepted. No commit, push, merge or later milestone automatically; Steam remains deferred and M0 E1–E5 remain unchanged.

### M1.8 - Production standalone launch integration

**Implemented with local regression verification on 2026-10-30 from merged M1.7 `5ff1b1f`; ready for code review subject to the external exact-tree native gate.** See [M1.8 verification](development/M1.8_PRODUCTION_STANDALONE_LAUNCH_VERIFICATION.md). ADR-011 is accepted for this adoption; earlier M1.7 descriptions retain their historical proposed status.

- Identifier-only local main-window IPC resolves user-owned standalone profiles on manual Windows installations under schema v4.
- Coherent preparation and final `BEGIN IMMEDIATE` revalidation span synchronous direct Win32 creation, with literal arguments, NUL-only inheritance and elevated-parent refusal.
- One active launch, no queue; restore/shutdown close admission and drain active work before service teardown.
- Explicit profile/default selection and deliberate Launch action; creation-only results, stale refresh and concise errors.
- Complete local native gates, production-path/native/frontend regressions and optimized builds determine acceptance. Hosted CI compiles native targets without executing them.

No storefront adapter, schema migration, process supervision, session/playtime tracking, mod activation or M1.9 work. No commit, push, PR or merge automatically.

### M1.9 — Local Artwork for the Manual Library

Separately authorized on 2026-10-30 from merged M1.8 `37ecb0b`. One local PNG/JPEG assignment per manual canonical game, native choose/replace, explicit clear, durable application-owned originals and bounded Details View/editor thumbnails. Schema v5 preserves exact v2/v3/v4/v5 backup compatibility and frozen benchmark schema v1. Database snapshots contain assignments but exclude image files; restore never restores or deletes originals. Missing originals remain placeholders. Cache eviction affects verified derived thumbnails only, with no original garbage collection.

The [M1.9 report](development/M1.9_LOCAL_ARTWORK_VERIFICATION.md) governs implementation, verification and limitations. Acceptance requires the complete local native launch gate against the final candidate tree. Hosted CI only compiles those native targets. No provider, storefront work, generic media framework, full-content backup, M2 or later milestone is authorized. Changes remain uncommitted for review.

Current-state closeout (2026-11-04): M1.9 implementation is committed at `092867f`. Independent review completed on 2026-11-04 across all 43 changed files, with no blocking correctness or security issue found. The original candidate tree `2fa2926977ecbeb98b9d52d21be5508cc9b86c22`, file inventory and native evidence correspond to that committed implementation; earlier uncommitted-state wording describes historical verification. The artwork failure explanation and documentation closeout form a new uncommitted review candidate with separate exact-tree evidence referenced in the report. Hosted M1.9 CI and final milestone acceptance remain pending.

### Broader remaining M1 scope

Extend the verified Game, LibraryEntry, Installation, grouping and LaunchProfile configuration foundation with separately authorized basic settings; local artwork storage is implemented in M1.9. Initial Steam import still depends on separately resolving the deferred reader gate. Preserve explicit user overrides, canonical identity and bounded queries; make future imports idempotent.

Exit: records persist through restart; repeated imports do not duplicate entries or erase local edits; browsing remains responsive. The proposed detailed DSS must become tested migrations rather than being assumed production SQL.

## M2 — Launching, sessions and background work

### M2.1 — Session tracking contract and native feasibility

Separately authorized 2026-11-04 from clean merged M1.9 `cb94e05`, on `feat/m2.1-session-tracking-feasibility`. An isolated test-support Windows wait set observes two direct children plus one stop event. Ten synthetic cases verify lifecycle, uncertainty, cancellation/failure, child survival, exact handle recovery and bounded concurrency. See [M2.1 report](development/M2.1_SESSION_TRACKING_FEASIBILITY.md) and external final exact-tree verification for actual results.

Recommendation **A: proceed to M2.2 production standalone session observation only with separate authorization** and review/acceptance of **Proposed** [ADR-012](decisions/ADR-012-bounded-standalone-session-observation.md). Direct-process evidence does not establish gameplay or generic handoff attribution. No production tracking, playtime persistence, new IPC/UI, migration, launch behavior change or M2.2 work is included. Existing v5/backup/artwork/query/performance contracts remain unchanged; no commit, push or PR is authorized.

### M2.2 — Production standalone session observation: accepted contract; implementation pending

M2.1 merged through [PR #25](https://github.com/jjcash/game-manager/pull/25) at `7e3ef53`; its required PR Windows quality check passed on the identical merged tree. The separate post-merge [run](https://github.com/jjcash/game-manager/actions/runs/41867369668) failed at `ManualArtwork.test.tsx:180` with `TypeError: listeners[0] is not a function` and remains unresolved; see the [contract revision review](development/ADR_012_PRODUCTION_CONTRACT_REVIEW.md). Historical M2.1 task-time statements above are preserved.

[ADR-012](decisions/ADR-012-bounded-standalone-session-observation.md) is **Accepted — 2026-11-08**, establishing architecture and product policy for one bounded slice: production creation-handle duplication, two combined ownership/debt slots, failure-safe transfer/control, opt-in schema-v6 process evidence, restart/restore reconciliation, minimal status/paged history and explicit terminal-history deletion. The five approved decisions require default-off opt-in recording, confirmed durable admission before native observation, a 10,000-record pause without automatic pruning, minimal explicit terminal-history deletion before persistence ships, and restricted game/installation/LaunchProfile deletion while referenced history remains. Ordinary launching remains available when observation is unavailable. Exact historical backup validation, active-copy-only upgrades, artwork preservation, native security and existing performance budgets remain required.

Outstanding implementation exit criteria: satisfy ADR-012's concurrency, ownership, receiver-loss, persistence-failure, lifecycle, history/deletion, migration and resource acceptance matrix, plus final native/hosted gates. No gameplay attribution, automatic totals, generic handoff/descendant discovery or provider integrations. Acceptance does not complete M2.2: production observation remains unimplemented and requires separate engineering authorization. This documentation publication neither starts implementation nor authorizes merging.

### Remaining M2 scope

Implement manual/standalone and supported Steam launching, multiple launch profiles, process handoff handling, confidence-aware sessions, persistent prioritized jobs, progress/cancellation and throttled notifications. Launching a process is not proof of accurate gameplay tracking.

Exit: supported launch/session workflows pass; concurrent imports do not block interaction; failures and uncertain tracking are explained.

## First library release — Installed Windows MVP

This gate delivers an offline library for already installed games and can start as a personal preview. It precedes M3–M5 and storefront integrations. The [PRD](specifications/PRD.md#11-first-library-release-acceptance-workflow) defines the release workflows.

- [ ] Verify manual single-game add and bulk add from user-selected executables. Show candidate names and executable paths, recognize duplicates, and commit only confirmed selections. Preserve local edits and grouping on unchanged repeats.
- [ ] Verify search, filtering, sorting, local artwork, and explicit standalone launching in a dark, keyboard- and mouse-accessible Details View. Check interaction responsiveness while bulk intake runs.
- [ ] Verify basic library export/import, database backup/restore, and recovery. Verify that upgrades preserve existing data and uninstall follows the documented retention policy. Document the backup scope.
- [ ] Choose the installer format, signing and update policy, and supported Windows matrix. Package and verify the actual installed workflow.
- [ ] Validate release-scale performance and resource behavior under the applicable budgets and documented ADR-007 exceptions.

Optional assisted detection can follow bulk add. Users choose which folders to scan and which candidates to add. Scans are read-only, bounded, and cancellable. Rescans flag new and missing installations for review. The user retains control of existing entries and edits. It can ship after the first library release. The cover grid, session recording, and wider background-job features have their own feature acceptance.

Exit: the installed release passes the applicable library, standalone launch, recovery, upgrade, and performance checks.

## M3 — Universal mod and safety foundation

After the first library release, implement mod inventory, immutable package store, safe archive inspection, profiles, adapter contracts, conflict planner, preview, original baselines, managed copy executor, interprocess installation lock, durable journal, verification and recovery. Include read-only detection and optional authorized adoption. Catalog unsupported mods without permitting unsafe deployment. Plan launch-time activation separately from copying.

Exit: disposable filesystem and fault-injection tests cover replacement, undeploy, profile switching, external edits, missing originals, unavailable drives and crashes at every durability boundary. No mutation of real games during tests.

## M4 — Initial game compatibility and launcher coordination

First candidate set: Half-Life 2 (Source), classic Doom II (WAD/PK3/source ports), Stardew Valley (SMAPI). Prototype feasibility determines the validated initial release subset. Record exact editions, builds, loader versions and mod formats. Launch-time activation must work without forcing every mod through file replacement.

Exit: end-to-end import, preview, activation, launch, deactivation and recovery for at least one validated game workflow; explicit support limits. All eight confirmed targets remain in the product plan, with Minecraft, Cyberpunk 2077, Skyrim, Baldur's Gate 3 and Terraria added incrementally. The listed targets do not constitute completed support or a strict implementation order.

## M5 — First mod-enabled release stabilization

Complete the first mod-enabled release from the PRD: actionable mod planning and recovery UI, keyboard and mouse support, supported game documentation, and safe deployment, activation, reversal, and upgrade on the installed Windows package. Re-run the established library, backup/restore, user-data retention and performance regressions with mod work enabled.

Exit: measured performance, data safety, fault recovery, and at least one validated end-to-end game workflow pass. Additional mod ecosystems ship in later increments.

## Subsequent library integrations — exact product priority

1. Steam
2. GOG
3. Epic Games
4. Ubisoft Connect
5. EA App
6. Amazon Games
7. Emulators — RomM, RetroArch, RetroAchievements; other emulators later
8. Battle.net
9. itch.io
10. Standalone executables

This is the exact product priority order. It does not require every integration before the MVP. Manual entry and standalone executable launching remain MVP requirements despite standalone discovery being last.

For each provider, separately specify owned-library import, installed detection, metadata, launching, sessions, achievements, authentication, rate limits, rescan behavior and offline failure handling. Product priority is not a guarantee of API feasibility or identical capability coverage. RomM manages ROMs, RetroArch emulates, RetroAchievements supplies retro achievement data.

## Subsequent mod capabilities

Expand game-specific adapters, loader compatibility and dependencies; add repository adapters (Nexus Mods, Thunderstore and potentially mod.io) where APIs and permissions allow. Metadata discovery and download authorization are distinct. Add link deployment only after managed-copy/recovery stability. Virtual filesystem support is a long-term independent backend design. Collections, sharing, advanced manager interoperability and installer-script interpretation require separate designs.

## Later product expansion

- Personal notes/journal, to-do, backlog, favorites, activity statistics and achievement integration.
- Screenshot/recording organization, game-save backup policies, fuller media presentation.
- Basic controller-friendly fullscreen, then richer fullscreen with trailers, music and achievements; supported per-game fullscreen launch preferences.
- Light theme, personal website-inspired theme, richer original/custom themes, home/dashboard/widgets and game statistics pages.
- Optional Android companion for library, stats and notes, then explicitly designed authentication/synchronization. Core remains offline-capable.
- Wand-inspired Game Tools: categorized maps, guides and utilities; richer map layers/markers/progress later.
- Trainers stage 1: external registry and explicit launch; stage 2: external integrations/presets; stage 3: possible native functionality for selected games after separate product/security design. No internal engine or provider is selected.
- Community extensions and an extension marketplace only after built-in features are stable and API/security/versioning boundaries are defined.

## Scope discipline

No Playnite migration requirement. No portable mode or portable-specific testing. Initial configurable installed paths do not imply live storage relocation or cross-computer portability. Provider and trainer implementations remain future work. Update [PROJECT_STATUS](PROJECT_STATUS.md) only with verified evidence.
