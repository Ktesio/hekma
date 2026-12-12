# Deferred Work

<!-- Entry convention (epic-6 retro, item 8): `summary:` states the gap; `evidence:` says why it is
     real; `resolved: <what landed> <date>` is the LAST key of the entry, appended only when the fix
     ships (with the PR/commit ref). An entry WITHOUT a `resolved:` line is open — the file is swept
     at each retrospective. -->

Findings surfaced incidentally during quick-dev reviews that are out of scope for the triggering change. Collected for later focused attention.

## Resolution convention (adopted 2026-09-05, epic-6 retro action item 8 / issue #167)

When a deferred entry is fixed, its bullet gains a trailing marker line — `resolved: <ref> <date>` — naming the PR, commit, or change that resolved it and the date. Resolved entries STAY listed (the record of what was once deferred is part of the audit trail); a sweep greps for entries without a `resolved:` marker. Un-resolved entries have no marker, so "still open" is greppable as the absence of `resolved:` within the entry.

## From AI-17 (pin workspace toolchain to 1.96.1) — review, 2026-07-06

- **Contributor docs still tell contributors to run bare `cargo` (fmt/clippy/test).** With the new `rust-toolchain.toml`, bare `cargo` resolves to the MSRV (1.96.1) locally for contributors without a `RUSTUP_TOOLCHAIN` override, while CI's fmt/clippy/test jobs now gate on latest `stable` (explicit `+stable`). This local-vs-CI toolchain skew is intentional but is not documented in the other contributor-facing files. Consider a one-line note (or a `+stable` reproduction hint) in: `CONTRIBUTING.md` (~L89-91), `docs/contributing.md` (~L15-24), `AGENTS.md` (~L14-16), `.github/pull_request_template.md` (~L7-9), `docs/github-repository-audit-checklist.md` (~L167-169), `.agents/skills/kt-release/SKILL.md` (~L58), and `scripts/prepare_kt_release.py` (~L244-246). `docs/testing.md` already documents the split; the rest do not. Low severity (surfaces as an occasional new-stable clippy/rustfmt CI nit, not a shipped bug).
  resolved: 2026-09-22 hardening batch (after docs/contributing.md + the PR template
  landed the note earlier) — CONTRIBUTING.md, the repository-audit checklist, and
  .agents/skills/kt-release/SKILL.md now carry the MSRV-vs-+stable note; the
  named scripts/prepare_kt_release.py path no longer exists (the script lives in
  the skill, whose reference was fixed to the full path).

- **Coverage CI job rebuilds `cargo-tarpaulin` on every fresh runner (no binary cache).** Pre-existing (predates AI-17): the `coverage` job in `.github/workflows/ci.yml` runs an unguarded `cargo install cargo-tarpaulin` with no `~/.cargo/bin` cache, so it recompiles tarpaulin (~several minutes) every run. The `semver` job already added a `${{ runner.os }}-cargo-semver-checks-bin` cache + `command -v` guard (AI-1); the coverage job could adopt the same pattern for symmetry and CI speed.
  resolved: the AI-23 coverage-cache work — the coverage job now has a dedicated
  `cargo-tarpaulin-bin` cache step (restore-keys seeded) plus the `command -v`
  guarded `cargo +stable install` (marker appended by the 2026-09-22 hardening
  batch; the fix shipped before the convention caught up).

## From Story 5-1 (managed filesystem Memory Backing) — three-layer review, 2026-08-23

- source_spec: `5-1-attach-a-managed-filesystem-memory-backing`
  summary: Attach/detach vs start TOCTOU — the backing row read/write and the supervisor's start-path snapshot are not mutually atomic (attach landing between a start's backing read and spawn; detach clearing the row after the read but before launch), and the terminal-state guard's check is separate from the row write.
  evidence: Real windows under AD-17's ADOPTED coarse two-mutex model (registry-lock-only attach was the ratified Task 4.4 design); consequences are bounded (a started agent with an injected dir whose row then vanishes, self-correcting at the next stop/start) and single-operator CLI usage makes them theoretical today. Belongs to AI-63(b)/AD-17's replacement locking-model decision due before Epic 7, not to this story.
  resolved: story 15-6 (spec-15-6-memory-atomicity, 2026-10-17) — the windows are closed at the shared SQLite store, not with locks (std mutexes are process-local; the CLI's one-Engine-per-command shape races across processes). Attach/detach run guard + conflict check + row write inside ONE BEGIN IMMEDIATE transaction; start's `→ starting` transition persists state + reads the authoritative backing in the same CONDITIONAL transaction (a mid-window attach/detach rolls it back with a typed, retryable refusal naming both sides); the guard-vs-write gap inside attach is closed by the in-txn guard re-evaluation; `busy_timeout` (5000ms, the stop-ladder precedent) bounds concurrent writers with a typed busy error. Locked model untouched (AD-17/AD-18 stand). Windows pinned by `crates/hekma-engine/tests/memory_atomicity.rs` (two-Engine same-root harness) + store-level rollback pins in `store/sqlite.rs`.

- source_spec: `5-1-attach-a-managed-filesystem-memory-backing`
  summary: SQLite migration steps are not crash-atomic — each SCHEMA_Vn batch runs before its `PRAGMA user_version` stamp, so a crash between them re-runs the batch on reopen and dies on "table already exists".
  evidence: Pre-existing pattern for V1→V4 (this story only followed it for V5); never observed in the wild because the batch+stamp window is milliseconds and desktop state DBs are small. Proper fix = wrap each step in BEGIN IMMEDIATE…COMMIT across ALL versions, one focused migration-hardening change.
  resolved: story 11-3 (B3, PR #181 / bee7d48) 2026-09-11 — `migrate_step` runs each
  version's DDL and its user_version stamp inside ONE BEGIN IMMEDIATE transaction,
  with the legacy-freeze fail-loud contract pinned (`migration_legacy_freeze_in_the_alter_window_fails_loud`)
  (marker appended by the 2026-09-22 hardening batch; the fix shipped before the
  convention caught up).

- source_spec: `5-1-attach-a-managed-filesystem-memory-backing`
  summary: Semantic split between store and registry — `StateStore::upsert_memory_backing` documents REPLACE-on-re-attach (kind + timestamp overwritten) while `Registry::attach_memory` promises idempotent re-attach keeps the original timestamp and never changes kind; any future caller bypassing the registry guard can violate the A-6 invariant through sanctioned store behavior.
  evidence: Both behaviors are individually documented and tested; the invariant currently holds only because every caller goes through the registry. Hardening option: make the store reject kind-changes on an existing row (UNIQUE conflict → typed error) so the invariant lives below the registry too.
  resolved: 2026-09-22 hardening batch (PR #232 / a5a763a) — port-level A-6 now lives below the registry: `StateStore::upsert_memory_backing` REJECTS a kind-change on an existing row (`StoreError::MemoryBackingKindConflict` naming attached + requested, row byte-unchanged), pinned by `upsert_memory_backing_rejects_a_kind_change_and_keeps_the_row` (store/sqlite.rs); a same-kind upsert keeps the documented REPLACE shape (the registry passes the ORIGINAL timestamp, so idempotence holds end to end), and story 15-6's `attach_memory_backing_txn` re-runs the same conflict check under the BEGIN IMMEDIATE write lock.

- source_spec: `5-1-attach-a-managed-filesystem-memory-backing`
  summary: Integration test helpers (fake-manifest writer, dump polling, tree snapshotting in tests/memory.rs) duplicate shapes already living in sibling integration files rather than a shared test-support utility.
  evidence: Same pattern grew per-file across registration/lifecycle/pause/interaction/logs/metering; each story copied the smallest shape it needed. Cost compounds across Epics 6–7 when manifest fixtures evolve (e.g. contract_version bumps touch N copies). Candidate: a `tests/support/` module (or `ktesio-conformance` test-fixture exports) once Epic 6's conformance kit forces the shape anyway. **Census update (Epic-7 review, 2026-09-09):** the duplication has grown — alongside `uj3::write_flow_manifest` there are now FIVE more near-identical manifest TOML writers (three in `crates/ktesio-engine/tests/events_subscription.rs` — `write_fake_manifest`/`write_lingering_manifest`/`write_crash_once_manifest` — the perf-budgets harness's `write_heartbeat_manifest`, and the embedding quickstart's `write_manifest`, the last deliberately standalone host code a consolidation must NOT absorb), plus two lag-accumulating `try_recv` drain implementations. A consolidation pass should fold the test-side writers into one shared fixture export and note which copies are load-bearing.
  resolved: 2026-09-22 hardening batch — the seven identical write_fake_manifest copies
  (budget, crash, fleet_totals, metering, lifecycle, cost, adoption) now delegate to
  `hekma_conformance::test_support::ManifestFixture` (the perf harness already used
  `heartbeat` since 10-3). The four remaining local writers (interaction, pause,
  observed_metering, memory) are genuinely parametrized per-suite shapes
  (runtime capability levels / injected config sections), not duplication — the
  consolidation is complete under the census's own load-bearing-copies rule.

## Deferred from: code review of 5-2-delegate-to-native-memory-with-an-explicit-boundary (2026-08-24)

- DC-3 detach/status wording not extended to name the delegation sentence — deferred to Epic 6's status surface: detach is kind-blind metadata removal and the story's ratified human surface is attach-only (NFR-7 sentences live in attach confirmations + docs).
- Reverse conflict direction (filesystem requested over an attached native backing) was untested at the REGISTRY layer only — one symmetric `!=` comparison with no registry-level test; the CLI-level reverse was proven in story 5-1. Forward direction (native over filesystem) is covered at both layers. Candidate: a symmetry test with AI-63(b) work.
  resolved: story 11-3 (memory robustness batch) 2026-09-11 — `attaching_filesystem_over_an_attached_native_backing_is_rejected_symmetrically` in `crates/ktesio-engine/src/domain/registry.rs` pins the registry-level reverse conflict (`MemoryBackingKindConflict { attached: "native", requested: "filesystem" }`, row and managed-dir state untouched).

## Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)

- source_spec: `_bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md`
  summary: PATH save/restore in the hermes e2e test is not panic-safe — an assert between the shim install and teardown skips the restore.
  evidence: `crates/ktesio-engine/tests/hermes.rs` installs the PATH shim mid-test and restores it only as trailing teardown code; a RAII/Drop guard (like the existing `_shim` guard) would make the restore unconditional. The shim-install site predates this diff (blind-3 asked only for save/restore).
  resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — the restore now runs through the `PathGuard`'s `Drop`, so it fires even when an assert between shim install and test end panics (the suite's module doc states the panic-safe guarantee).
- source_spec: `_bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md`
  summary: hermes.rs module doc claims later tests start from a pristine PATH — true only on the happy path while the restore is not panic-safe.
  evidence: `crates/ktesio-engine/tests/hermes.rs:21-28` "restored at teardown so any test added to this binary later starts from a pristine environment" holds only if no test panics between install and restore; wording should soften or follow the RAII fix above.
  resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — with the `PathGuard` Drop restore the claim is now unconditional; the doc names the guard and its panic-safety explicitly.
- source_spec: `_bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md`
  summary: The engine-tests OS-cfg allowlist covers the whole `crates/ktesio-engine/tests/` directory while only `memory.rs:605` uses cfg — narrow the allowlist to the single file.
  evidence: `.github/workflows/ci.yml` allowlist entry whitelists the directory; the corrected comment (vg-o2) names memory.rs:605 as the sole user. Narrowing is a CI behavior change, out of the comment-only scope of vg-o2.
  resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — the boundary gate's OS-cfg allowlist now ENUMERATES the engine test files (atomic_config_writes.rs, memory.rs) instead of whitelisting the whole tests/ directory; a new cfg use in any other test file must go data-driven (`OsId::current`) or join the enumerated list with a justification comment in the same change.
- source_spec: `_bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md`
  summary: No test pins that a manifest declaring kind `hermes` WITHOUT a `[lifecycle.start]` table yields NoStartTemplate with no builtin-table fallback.
  evidence: The new precedence test (blind-19) covers only manifest-with-start beating the builtin table; the no-start-table complement relies on pre-existing engine semantics in `resolve_start_launch` (`crates/ktesio-engine/src/adapter/mod.rs:275`).
  resolved: 2026-09-22 hardening batch (PR #231 / d28c94e) — `resolve_start_launch_of_a_hermes_manifest_without_start_yields_no_start_template` (adapter/mod.rs, its comment names this deferral) pins the complement: kind `hermes` without `[lifecycle.start]` yields `NoStartTemplate`; the builtin gateway launch is never a fallback for a manifest re-read.
- source_spec: `_bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md`
  summary: No user-facing doc that `model` is a silent no-op for the hermes kind (Decision 6) — discoverable only in code comments/tests.
  evidence: `docs/commands.md` hermes paragraph documents HERMES_HOME mapping but not the deliberately unmapped `model` key; pre-existing gap unrelated to the 13 triaged findings.
  resolved: PR #152 (docs/editorial) 2026-09-04 — the hermes paragraph now names `model` as a deliberately unmapped key.

## Deferred from: code review of spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real (2026-08-31)

- source_spec: `_bmad-output/implementation-artifacts/spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real.md`
  summary: architecture.md:68 breach-record sentence's "(…; tokens only)" parenthetical is stale since story 3-3 — `BudgetBreachEvent` also carries `dimension` plus `dollar_limit`/`dollar_observed`/`estimate_label` on dollar breaches (event.rs:507-525).
  evidence: The rewritten Budget-enforcement paragraph kept the pre-existing parenthetical; the dollar fields shipped in story 3-3 and the sentence was out of this story's minimal-edit scope.
  resolved: epic-6-retro remediation PR (docs hygiene batch, #165/D2) 2026-09-05 — the sentence now names `dimension` and the additive dollar fields.

- source_spec: `_bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md`
  summary: TCK polling helpers hard-code engine storage internals (usage_events/agent_instances SQLite schema, agents/<name>/logs/agent.log path, adapter.json snapshot layout) instead of public engine seams.
  evidence: Story 6-4 adversarial review (blind-hunter); coupling is intra-workspace and CI-tested today, but breaks silently if engine storage/layout changes. Switch to public engine APIs (e.g. read_agent_log) when available.
  resolved: story 15-3 (2026-10-17) — every read with an existing public seam now routes through it
  (read_agent_log for log polls incl. the heartbeat-freeze proof, O(1) fleet_entry for the
  registered metering source, adapter::resolve for the --dump pair, EnginePaths for every
  state-root-relative path; scoped to tck.rs — uj3.rs keeps its own path joins BY DESIGN as
  the recorded test-infra module, not the kit surface); the two reads with NO seam (usage row counts, the registered-snapshot
  launch boolean) stay direct with the frozen-v1 residual coupling documented on the helpers and in
  docs/adapter-contract.md — no silent breakage remains.
- source_spec: `_bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md`
  summary: TCK usage/observed row-count helpers conflate DB open/query errors with zero rows, producing misleading "have 0" timeout reasons instead of the actual error.
  evidence: Story 6-4 adversarial review (blind-hunter + edge-case-hunter); diagnostic polish only — the section still fails on timeout. Propagate Result through the helpers when touched next.
  resolved: story 15-3 (2026-10-17) — usage_row_count/observed_row_count return Result with named
  open/query errors, the shared wait poll propagates the FIRST read error immediately (never a
  "have 0" timeout), and the inverted pin (usage_row_helpers_name_db_errors_and_propagate_them_
  immediately) proves the immediacy under the full 30s budget.
- source_spec: `_bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md`
  summary: All post-registration pre-section failures (tempdir, Engine::open, snapshot read) are mislabeled "registration failed" across all 8 report sections.
  evidence: Story 6-4 adversarial review (blind-hunter + edge-case-hunter EC1); needs a stage-differentiated error type plus new covered arms — deferred to avoid thinning the 95% coverage margin in this story.
  resolved: story 15-3 (2026-10-17) — the Stage enum (StateRoot/EngineOpen/Registration/
  CapabilitiesRead/SnapshotRead) renders per-stage prefixes on every selected section; all five
  arms pure-render-pinned, Registration keeps the byte-identical compat prefix, StateRoot has a
  real unusable-root trigger, SnapshotRead's corruption shapes are helper-level pinned (the engine
  rewrites the snapshot at registration, so a post-registration corruption is not cheaply
  reachable through the pipeline).
- source_spec: `_bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md`
  summary: TCK harness is non-configurable — private 30s section timeout, fixed temp state root, no per-section selection — limiting third-party CI environments.
  evidence: Story 6-4 adversarial review (blind-hunter); API-surface design beyond story 6-4's captured intent; candidate for a future ergonomics story alongside the 6-6 contract freeze.
  resolved: story 15-3 (2026-10-17) — additive TckConfig (section_timeout, state_root,
  SectionSelection) + run_conformance_with; run_conformance/run_mock_conformance delegate to the
  Default byte-for-byte (both consumer suites green untouched), subset runs yield fewer entries in
  the fixed order with the report shape unchanged (schema_version stays 1).

- source_spec: `_bmad-output/implementation-artifacts/spec-epic-6-retro-remediation.md` (epic-6 retro #163/B11 residual)
  summary: The subject-declared `memory.dir` delivery proof covers only the hermes builtin (an engine test over the shim `--dump` seam); a THIRD-PARTY manifest adapter's own declared delivery is still proven only on the TCK probe twin's env var — the memory section has no subject-delivery leg for manifest subjects.
  evidence: Retro remediation review (blind-hunter finding on the remediation diff, 2026-09-05): closing it generally needs a subject `--dump` seam convention for manifest adapters, which is a contract/docs decision (document the `--dump` proof convention) rather than test-only work.
  resolved: story 15-3 (2026-10-17, Fibery 174) — the `--dump` subject-delivery convention is
  documented in docs/adapter-contract.md, and the TCK memory section carries the manifest-subject
  leg: a manifest subject declaring memory.dir whose launch carries `--dump <path>` gets its OWN
  delivery proven (dump echoes the managed dir through its declared env var; a `--drop-env`
  negative control proves the leg runs); adapters without a seam keep the probe-twin proof.

## Deferred from: implementation of spec-7-2-subscribe-to-engine-events-with-stable-schemas (review triage, 2026-09-09)

- source_spec: `_bmad-output/implementation-artifacts/spec-7-2-subscribe-to-engine-events-with-stable-schemas.md`
  summary: Bus delivery is at-most-once in the crash window — a process crash between a durable event append and its bus publish loses that ONE event from the stream (the durable logs stay complete). A resync/gap-detection helper (e.g. a per-instance commit cursor a host could use to detect a gap and re-read through the query APIs) is DEFERRED, not built in-story.
  evidence: EC1-3 crash-window findings on the 7-2 review triage. Append-then-publish is the story's ratified order ("never publish what did not commit" — pinned by the VG1 append-failure silence tests); closing the window would need either publish-before-append (violates the committed-truth guarantee) or a durable per-subscriber cursor (a new persistence surface, inside the spec's Never list). The recourse is documented on the bus module and in docs/architecture.md: the query APIs (`transition_events`, `budget_breach_events`, ledger reads) return the committed truth regardless of any crash.
  resolved: story 10-3 shipped the helper — `Engine::resync_events` / `Blocking::resync_events` + `ResyncCursor` (committed transitions/breaches/ledger rows → `EngineEvent`s, exact per-family commit order, torn-tail tolerant, cursor-idempotent), acceptance-tested in `crates/ktesio-engine/tests/resync_events.rs` and documented in docs/embedding.md + testing.md and the bus module docs (2026-09-10)

## Deferred from: implementation of spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade (review triage, 2026-09-09)

- source_spec: `_bmad-output/implementation-artifacts/spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade.md`
  summary: A Host-provided diagnostic sink — the closure for the TWO allowlisted AD-12 stderr diagnostics (`domain/supervisor.rs`'s memory-delivery notice and enforcement breadcrumb). Routing them through a sink the Host injects (instead of best-effort `eprintln!`) is a PUBLIC-API design change, beyond the story's additive scope — deferred to a future story.
  evidence: The embed-clean audit (`crates/ktesio-engine/tests/embed_clean.rs`) allowlists exactly these two sites, each pinned by a fragment unique to its emission with a count==1 assertion; the allowlist exists precisely because the closure is an API change, not a deletion. Until closed, any new engine diagnostic repeats this review.
  resolved: story 10-2 (PR #180 / b590dc8) 2026-09-10 — DiagnosticSink shipped (opt-in, default stderr byte-identical), both AD-12 diagnostics routed through one choke point, the audit allowlist emptied with count==1 pins (marker appended by the 2026-09-22 retro sweep — the fix shipped before the convention caught up).

- source_spec: `_bmad-output/implementation-artifacts/spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade.md`
  summary: The `RUN_NONCE` cross-process caveat — a documented LIMITATION, to be kept visible: the RunId uniqueness tie-breaker guarantees PER-PROCESS uniqueness only (exactly what a multi-engine single-process host needs); cross-process uniqueness is NOT claimed (separate roots keep separate ledgers; conflation would only matter for merged ledgers, which Ktesio does not do).
  evidence: Documented on the allowlist entry in `crates/ktesio-engine/tests/embed_clean.rs` and in the embed-clean section of `docs/testing.md`; recorded here so a future change that ever merges ledgers (or externally consumes Run ids as globally unique) re-triages the nonce deliberately instead of inheriting the caveat silently.

## Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)

- source_spec: `_bmad-output/implementation-artifacts/spec-7-5-benchmark-the-performance-budgets.md`
  summary: Trend tracking against prior runs (baseline-file comparison) — the perf harness prints one self-contained, gated report per run but nothing compares runs over time (e.g. a committed baseline JSON the harness diffs against, with a bounded regression delta and a documented update procedure).
  evidence: Each run's record is preserved (the CI perf-budgets job log + the uploaded JSON artifact, and local stdout), so the raw material exists; but detecting a slow multi-week drift (e.g. reads creeping from 6 ms toward 100 ms) is manual. A baseline file adds storage + churn questions (which platform's baseline is canonical; how updates are ratified) that deserve a focused change rather than riding this story's gate work.
  resolved: story 15-5 (2026-10-17) — `--baseline`/`--write-baseline` + the additive ×1.15 ratchet over every gated metric (improvements free; exactly-at-limit within; non-positive baselines surface `no-ratchet` and keep their absolute gate; gating CI mode only — the canonical baseline's own leg — other platforms report-only), the ONE committed canonical baseline `benches/baselines/perf-ubuntu-x86_64.json` updated by PR (the visible diff IS the ratification; procedure + provenance note in docs/testing.md), ratchet math and baseline error arms pinned by the example's gate-math tests.

- source_spec: `_bmad-output/implementation-artifacts/spec-7-5-benchmark-the-performance-budgets.md`
  summary: A RATIFIED subscriber-active budget is future work. NFR-4 is measured (and gated) with ZERO subscribers, while Epic 7 ships a subscription surface; the perf harness now MEASURES the subscriber-active overhead (one active subscriber; CPU/RSS per instance + read p99, with deltas vs the unsubscribed baseline in the report's `subscriber_overhead` block) but REPORTS it without gating — there is no ratified budget to gate against. A future spec should propose the budget (e.g. a bounded delta vs the unsubscribed figures) and flip the block from reported to gated.
  evidence: Epic-7 adversarial review (2026-09-09): the figures are now collected every run (so a future budget lands with historical data already recorded), but gating a number nobody ratified would be a silent budget invention — the same anti-pattern the 7-5 gate-math pins exist to prevent.
  resolved: story 10-3 ratified the budgets from the observed 2026-09-10 local run (CPU Δ −0.015 pts, RSS Δ +0.01 MiB, read-p99 Δ +0.7 ms) at 0.25 pct-points / 2 MiB / 100 ms with the CPU gate's tolerance shape (strict locally, ×1.5 on CI) — three hard gates appended to `evaluate_gates`, pinned by the example's gate-math tests, recorded in docs/testing.md's budget table (2026-09-10)

- source_spec: `spec-11-1-engine-robustness-batch.md`
  summary: Windows adopted-process exit-code retrieval — AI-13's "exit code unavailable" rationale is Unix-specific; on Windows the HANDLE opened at adoption could yield the code via GetExitCodeProcess.
  evidence: Blind-hunter finding from the 11-1 review (2026-09-11); belongs in the cross-platform batch (11-5).
  resolved: story 11-5 (2026-09-11) — the adopted-handle poll in `crates/ktesio-engine/src/backends/windows/mod.rs` (`WindowsProcess::reap_if_exited`, adopted arm) already reads the REAL exit code via `GetExitCodeProcess` and reports `Exited { code: Some(n) }`, so a Windows adopted exit flows into the crash cause's `Exited(Some)` arm carrying its true code; the supervisor's `CrashInput::Exited(None) if adopted` cause (domain/supervisor.rs) is now documented as the Unix-shaped case (Windows reaches it only for a genuinely unreadable code), and `ai13_adopted_process_exit_records_the_unavailable_exit_code_cause` (tests/adoption.rs) records the per-OS split. Windows-hosted proof: the `windows-latest` matrix leg runs the adoption suite + the cfg(windows)-hosted backend tests; compile-checked on Unix via `cargo check -p ktesio-engine --target x86_64-pc-windows-gnu`.
- source_spec: `spec-11-1-engine-robustness-batch.md`
  summary: Windows AI-14 fail-closed spawn arm has no runtime test on any host (compile-checked + clippy-clean on x86_64-pc-windows-gnu only).
  evidence: Blind-hunter + verification-gap findings from the 11-1 review (2026-09-11); needs a Windows CI leg → 11-5 (AI-29/35/38/54 batch).
  resolved: story 11-5 (2026-09-11) — a `#[cfg(test)]` module in `crates/ktesio-engine/src/backends/windows/mod.rs` (cfg-allowed in the boundary gate's backends home) hosts the arm's tests ON the `windows-latest` CI leg: `spawn_of_a_real_child_verifies_a_nonzero_creation_time_and_stops_clean` drives the production spawn of a real `fake_agent` and asserts the verified non-zero creation-time fingerprint (never the `0` sentinel), and `start_time_read_fails_closed_for_an_absent_pid` pins the failed-read path (`None` from the `process_start_time` seam) that the spawn arm fails closed on. Compile-checked on Unix via `cargo check -p ktesio-engine --lib --profile test --target x86_64-pc-windows-gnu`.
- source_spec: `spec-11-1-engine-robustness-batch.md`
  summary: Engine-observed usage channel remains lossy under store failure (drain_observed_for is deliberately best-effort; no cursor, no retry) — governance/billing durability incomplete for un-cooperative agents.
  evidence: Blind-hunter finding from the 11-1 review (2026-09-11); durability design for the observed channel needs a product/ops call → 11-6.
  resolved: epic-12 story 12-4 (2026-09-15) — Islam ratified the AI-20/AI-47 proposal set ("recommended across the board"); the observed drain now mirrors the self-reported AI-41 treatment in `crates/ktesio-engine/src/domain/supervisor.rs`: a commit failure parks the minted events (`Supervised::observed_park`, retried as-is — never re-minted), the retry is bounded at 3 same-front failures with a loud SKIPPED diagnostic, the pending buffer itself is CAPPED at `OBSERVED_PARK_MAX_EVENTS` (1024 — review loop 1: the mechanism without which the park was unshippable; an unbounded buffer would have traded a store outage for engine-memory exhaustion), overflowing drops the OLDEST events with a loud diagnostic, and the terminal drain announces the loss explicitly (mode-aware diagnostics, review round 2's wording fix) — never silent best-effort loss. Pinned by the supervisor's `an_observed_drain_*` / `an_observed_poisoned_event_*` / `an_oversized_observed_park_*` / `a_terminal_observed_drain_failure_*` tests; the shared ingest-failure diagnostic is caller-factual for both channels (and MODE-aware per review loop 1: a MidRun drain states the park-and-retry truth, a terminal drain announces the loss without a retry claim).
- source_spec: `spec-epic-12-durable-detach-observed-channel.md`
  summary: Fleet surfaces (`list`/`show`/`--json`) carry no detached/supervision-mode indicator, so an operator cannot see which running instances survive command exit or sit in the enforcement window.
  evidence: epic-12 step-04 blind-hunter (round 2, 2026-09-15) — the honesty lives only in the one-time start stderr note; a visible cell/field (the honest `—` cell pattern) is a product-surface decision.
  resolved: story 15-2 (PR #281 / 9a2ceaa, 2026-10-17) — the fleet surfaces carry the supervision indicator: `list`/`show` render the `detached` cell and `--json` the matching field, so instances surviving command exit (or sitting in the enforcement window) are visible in the fleet view (cli/agent.rs, "Story 15-2 (Fibery 176): the supervision indicator").
- source_spec: `spec-epic-12-durable-detach-observed-channel.md`
  summary: The engine-level cross-lifetime detach e2e (`detached_start_survives_a_clean_engine_exit_and_the_next_engine_adopts`) still runtime-skips on the linux-x86 CI leg (pre-existing #109 mitigation); the CLI-level e2e covers the behavior there, but the facade-level harness runs only on macOS/Windows legs.
  evidence: epic-12 step-04 verification-gap reviewer (rounds 1+2, 2026-09-15) — compensation verified (unskipped `kt`-binary e2e on Linux); fold into the #109 re-exec-deadlock follow-up.
- source_spec: `spec-epic-12-durable-detach-observed-channel.md`
  summary: pause × detach cross-lifetime edge — a detached handle paused (SIGSTOP) in-process and then dropped at command exit strands the child frozen and unsupervised until a later command resumes/stops it.
  evidence: epic-12 step-04 edge-case-hunter (round 1, 2026-09-15) — needs a product call (resume-before-release vs kill vs document-only; documented-only in commands.md today); the backend handle does not track pause state, so it is not a trivial patch.
  resolved: story 15-2 (PR #281 / 9a2ceaa, 2026-10-17) — ratified and implemented: `release_detached_paused` (supervisor/lifecycle.rs, "Story 15-2 (Fibery 178)") SIGCONT-resumes a detached paused child at the releasing engine's exit with a surfaced note — EXCEPT a budget-breach pause, which stays stopped (resuming it would run unsupervised in the enforcement-free window); a child that exited first and the breach-shaped stay-stopped arm each carry their own surfaced note.
- source_spec: `spec-epic-12-durable-detach-observed-channel.md`
  summary: A detached child that exits long after its handle dropped is reaped only once at drop — a long-lived embedding host can accumulate zombie entries until the host exits (kt CLI processes exit immediately, so CLI usage is unaffected).
  evidence: epic-12 step-04 edge-case-hunter (round 1, 2026-09-15) — a lazy-reaper arm in the backend (poll detached children this process spawned) is a small design task for an embedding-focused story.
  resolved: 2026-09-22 hardening batch — the detached arm of `UnixProcess::drop`
  hands a still-alive child to `spawn_detached_reaper` (a blocking wait thread,
  AD-12 thread precedent; zero shared state), pinned by
  `a_detached_handle_dropped_while_the_child_is_alive_reaps_the_later_exit`
  (ECHILD observable).
- source_spec: `spec-epic-12-durable-detach-observed-channel.md`
  summary: In-memory park loss at engine death (observed pending buffer + self-reported parked tail die with the process) is acknowledged only in a code comment — the AI-18 comment-only-caveat shape; the crash window skips un-drained usage silently at adoption (cursor re-drifts to log end).
  evidence: epic-12 step-04 blind-hunter (round 1, 2026-09-15) — pre-existing crash-window family from Epic 3; an adoption-time diagnostic naming the possible un-flushed usage window would make it surfaced-not-silent.
  resolved: 2026-09-22 hardening batch — the successful-adoption path emits the
  park-loss note through the DiagnosticSink choke point
  (`domain/supervisor/reaper.rs` adopt_orphans), pinned by
  `adopt_orphans_surfaces_the_park_loss_window_on_a_successful_adoption`.
- source_spec: `spec-epic-12-durable-detach-observed-channel.md` (story 12-1, triaged 2026-09-15 from the windows-latest CI hang)
  summary: On Windows, a DETACHED agent ends up holding its spawning `kt` command's stdio pipe write-ends — any script that CAPTURES `kt agent start --detach` output (pipes) blocks until the agent exits; interactive terminals are unaffected (no pipes).
  evidence: the CLI detach test's forensic harness (agent_cli.rs `run_kt_agent_bounded`, 56ee766) proved kt EXITS (~1s, try_wait Ok(Some)) while its stdout/stderr pipes never EOF; std's spawn is documented to restrict inheritance to the child's own three stdio handles (attribute list), so the leak mechanism is unexpected — investigate (suspects: the Stdio::from(file) inheritable-dup path interacting with the job assignment, or a std behavior change) before fixing (candidates: explicit handle pinning at the Windows detached spawn, or DETACHED_PROCESS when the capture files already carry the output).
  routed: engine Windows detached-spawn handle handling — next Windows-touching story.
  resolved: story 15-4 (PR #283 / 800934c, 2026-10-17) — root cause found and fixed: std's default
  Windows spawn passes NO PROC_THREAD_ATTRIBUTE_HANDLE_LIST while bInheritHandles stays
  TRUE, and every stdio std provides (Stdio::from(File)/null()/piped()) is created or
  duplicated INHERITABLE — the detached child inherits the WHOLE inheritable-handle table,
  including the spawner's own pipe write-ends. The in-repo belief that std restricts
  inheritance to the child's three stdio handles was FALSE. Fix: the engine clears
  HANDLE_FLAG_INHERIT on its own three stdio handles around a detached spawn (panic-safe
  guard). DETACHED_PROCESS alone would NOT fix it (console flags do not touch handle
  inheritance).

## Deferred from: three-layer review of spec-15-1 (2026-10-16)

- source_spec: `spec-15-1-acp-real-agent-verification-opencode-hermes`
  summary: The real-agent smokes' visible skip NOTES (both the HEKMA_TEST_REAL_AGENT_SMOKES=0 opt-out and the HEKMA_TEST_REAL_AGENT_TURNS unset skip) are eprintln'd but INVISIBLE under a plain `cargo test` run — libtest captures stderr of passing tests, so the surfaced-not-silent posture only shows under the documented `--nocapture` commands; testing.md now says so.
  evidence: Verification-gap reviewer (review round 1): `turn_smokes_enabled`/`real_smokes_opted_out` notes emit via eprintln; a plain harness run shows `... ok` with no note. Pre-existing family behavior (the 14-4 gemini opt-out note has the same shape); a harness-level fix (e.g. a --format jitter or a note-via-test-name) is a test-infra decision beyond this story.
  resolved: story 16-1 (spec-16-1-skip-note-visibility, 2026-10-18) — the notes now write straight to the process's real stderr (`hekma_conformance::note_uncaptured`, fd 2 via `File::from_raw_fd` + `ManuallyDrop`, best-effort never-panic), so every real-agent smoke skip note is visible under a plain `cargo test`; the 3 silent binary-absent skips gained the same noted skip, and testing.md's limitation sentence flipped. Shipped in PR #296.

## Deferred from: three-layer review of spec-15-2 (2026-10-16)

- source_spec: `spec-15-2-detached-continuation.md` (review round 1, 2026-10-16)
  summary: Between-commands gap lines written to the raw `agent.log` BEFORE a `logs --follow` command starts remain INVISIBLE on every surface — the follow loop's raw cursor primes at the CURRENT end (so the pre-existing raw backlog never streams), and the one-shot `logs` reads the attributed capture only. The backlog is reachable today only through the attributed generations a live tailer ever wrote.
  evidence: Spec 15-2 review round 1 triage (the round's one DEFERRED finding): the priming rule is deliberate (replaying the whole raw file would duplicate lines the attributed view already carries), but a gap with NO attributed copy — output written while no engine session existed, before the follow command started — has no surface at all. Surfacing it is a PRODUCT/SURFACE decision, not a mechanical fix: a bounded raw backlog (e.g. the last N raw lines below the cursor) or a `--raw` mode changes what `logs` means and must be ratified as a surface choice (AI-58 draft-then-ratify), not slipped in as a review patch.
  resolved: story 16-2 (spec-16-2-raw-backlog-follow-prime, RATIFIED by Islam as the bounded-follow-backlog option; PR #298 / 2a028cb, 2026-10-18) — the follow's raw fallback cursor now primes at the last N complete lines (default 200, HEKMA_LOGS_BACKLOG_LINES), gap lines stream at follow start under the once-per-session qualifier, a gap beyond the window names its skipped count, and garbage env falls back to the default with a stderr note.

## Deferred from: three-layer review of spec-15-6 (2026-10-17)

- source_spec: `spec-15-6-memory-atomicity.md` (review round 1, 2026-10-17)
  summary: A `record_transition` failure AFTER the `→ starting` store transaction commits leaves the state committed with its transition EVENT unrecorded (no `instance.log` append, no bus publish, no attributed capture line) — the start then aborts with `EngineError::Log` while the row says `starting` (reconciled to `failed` only by a later adoption/reaper pass). The event append runs deliberately AFTER the commit (a subscriber never sees an uncommitted event, story 7-2's ordering obligation), so the window is between the store COMMIT and the durable log append.
  evidence: The round's single DEFER: a PRE-EXISTING window the old autocommit `set_state` path shared verbatim (state commit → event append had the same gap); the 15-6 extraction into `transition_with_backing_snapshot` made it VISIBLE but did not widen it. Not a regression of this story — closing it means either folding the event append into the store transaction (durable log as a store write — an architecture change to AD-12's file-based event log) or a compensating state-revert on append failure (its own partial-failure window); both are design decisions for a focused story, not review patches. Stated honestly in docs/architecture.md's concurrency section.
  resolved: story 16-3 (spec-16-3-transition-append-compensation; PR #302, 2026-10-18) — a failed post-commit event append now compensates the row back to `prior` with the Log error naming the compensation; a failed compensation names both failures and leaves the row honestly at `new`; the success path is byte-identical. docs/architecture.md's concurrency section now states the compensated semantics.

## Deferred from: sprint-change-proposal-2026-09-30-hosted-platform-readiness (correct-course, Batch; approved 2026-09-30)

- source_spec: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md` (privilege separation + attested egress)
  summary: In-container enforcement that the agent cannot bypass (privilege separation between the Service Host and the agent, plus an attested-egress header an external choke point can verify) is DEFERRED; the first Host keeps enforcement of record at its external choke point.
  evidence: the proposal §1 threat-model finding; docs/design/metering-agents-you-dont-control.md:94 (the loopback bind is not a sandbox)
- source_spec: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md` (windowed + runtime-hour budgets)
  summary: Per-window (daily/monthly) and runtime-hour (compute-time) budgets stay DEFERRED; trigger: a Host asks for either against Hekma's own evaluator.
  evidence: PRD FR-18 note (per-window deferred); ARCHITECTURE-SPINE.md Deferred list
- source_spec: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md` (lifecycle hooks)
  summary: Pre-start / pre-stop lifecycle hooks (e.g. state hydrate/dehydrate for ephemeral disks) are DEFERRED; trigger: a Host shows its own hook machinery failing where engine hooks would not.
  evidence: the proposal §4.6 item 3
- source_spec: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md` (declarative fleet file)
  summary: A declarative fleet file reconciled at Service Host boot is DEFERRED; trigger: a Host runs more than one agent per Service Host (the first Host runs one per container).
  evidence: the proposal §4.6 item 4; Story 17.2 scope (renumbered from 15.2)
- source_spec: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md` (incremental SSE relay + multi-route upstreams)
  summary: The store-and-forward relay (whole-body buffering, up to 64 MiB) and the single upstream per instance stay; incremental SSE relay and multi-route upstreams are DEFERRED; trigger: a Host whose model path streams to the agent, or reaches more than one upstream.
  evidence: crates/hekma-engine/src/metering/listener.rs:147-162, 372-393
- source_spec: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md` (approval routing + `hekma conformance` CLI)
  summary: ACP `session/request_permission` stays auto-denied (D3) and the TCK stays a Rust library; routing approvals to the Host and a conformance CLI for non-Rust adapter authors are DEFERRED; triggers: the first Host that surfaces approvals to its users, and the first non-Rust adapter author.
  evidence: ARCHITECTURE-SPINE.md AD-19 (permission requests answered denied); hekma-conformance is publish=false and library-only
- source_spec: `spec-17-1-host-mode-spec-the-shim-crate-and-the-lock-model.md`
  summary: CI-runner serve-shape headroom watch — the run of record's tight budget (~1.03× CPU headroom at 1.94%/instance, effective 10) was measured on an 8-core local host; the blocking CI serve step runs on 2-4 vCPU shared runners where oversubscription shifts the process-wide aggregate math.
  evidence: docs/testing.md serve-shape measured record (2026-10-19 run + provenance note: heavier development loads measured 6.55-7.61%/instance); .github/workflows/ci.yml perf-budgets serve step. Trigger: the first red CI serve run — a maintainer call on the ×1.5 tolerance vs reader count, not a silent re-baseline.

## Deferred from: three-layer review of spec-17-2 (2026-10-19)

- source_spec: `spec-17-2-hekma-serve-the-long-running-host.md` (review round 1, 2026-10-19)
  summary: Real Windows Ctrl+C e2e for the host needs a console-event harness — the serve CLI e2e's POSIX legs use `kill`/SIGTERM shapes that have no Windows equivalent a test can inject without a helper that attaches to the child's console and fires CTRL_C_EVENT; on Windows the same host surface is exercised by the signal-injected factory tests (the lib-level `serve_with_signal` runs with an immediate factory) and by the real `ctrl_c` stream registration, but no test drives a REAL console event into a serving child.
  evidence: crates/hekma/tests/serve_cli.rs (the is_windows runtime-skip arms); crates/hekma-host/src/signals.rs (the windows arm registers the real handler; only the event injection is missing). Trigger: the first Windows-specific serve-shutdown defect — build the console-event harness (a helper that GenerateConsoleCtrlEvent(CTRL_C_EVENT) into a shared-console child) rather than arguing the path works.
- source_spec: `spec-17-2-hekma-serve-the-long-running-host.md` (review round 1, 2026-10-19)
  summary: Fleet-drain wall clock — the review's finding 4 asked for parallel stop ladders ("total ≈ one window, not Σ"); the host now ISSUES all stops concurrently and joins them (the correct seam), but the engine's stop ladder runs under the supervisor mutex for its whole duration (graceful window included — `Engine::stop` locks, then `supervisor.stop` → `backend.stop(handle, window)` inside the lock), so escalated stops QUEUE: worst case Σ(window) over the fleet, past a 90 s service-manager budget at ten agents × 30 s. Making the ladders parallel means releasing the supervision lock during the window phase — the archived per-instance lock-model plan, an architecture decision (draft-then-ratify), never a review patch; the coarse two-mutex model was measured and re-ratified by the serve-shape scenario for its shape.
  evidence: crates/hekma-engine/src/engine.rs (`Engine::stop`'s lock-then-ladder closure); crates/hekma-engine/src/domain/supervisor/lifecycle.rs (`stop_inner` → `backend.stop(&mut handle, window)` under `&mut self`); docs/testing.md serve-shape scenario (the ratified lock model); the host-side issue-all/join structure is in place (crates/hekma-host/src/drain.rs) and becomes parallel the moment the engine's stops do.

## Deferred from: implementation of spec-17-4 (2026-10-19)

- source_spec: `spec-17-4-export-for-ephemeral-hosts-outbox-and-log-capture-modes.md` (cross-lifetime capture-mode read honesty)
  summary: The capture-read refusals (`Off` refuses every capture read naming "log capture is off"; `Metadata` refuses the attributed read naming `--log-capture metadata`) consult the ENGINE INSTANCE's own mode (`Supervisor::log_capture_mode`), so they hold same-lifetime (the serve host's engine, any embedder passing `EngineOptions::log_capture`). A SECOND engine on the same state root — the ordinary `kt agent logs <name>` CLI process — opens with the DEFAULT mode (`full`), so an off-hosted state root's log read answers SUCCESS + EMPTY instead of the refusal: honest absence fails cross-lifetime because the mode under which the spawn ran was never persisted (the off-mode spawn deliberately wrote no files, so there is nothing to derive the fact from — the outbox-seq rederive pattern has no analog here).
  evidence: crates/hekma-engine/src/engine.rs `capture_read_refusal` + the four guarded read methods (mode from `inner.supervisor`); crates/hekma-engine/tests/outbox_export.rs pins the refusal same-lifetime only. Closing it means persisting the engine-wide capture posture at host open (a new small state-root record written by EVERY serve open — including `full`, so a mode switch un-stales it — and read by the guard when the opening engine's own mode is the default) — a durable state-schema addition and a host-vs-CLI open distinction: an architecture decision (draft-then-ratify per AI-58), not a review patch. Trigger: a Host (or the retrospective) treats the cross-process empty-read as a defect against AI-18's "surfaced, not silent".

## Deferred from: review round 1 of spec-19-1 (2026-10-23)

- source_spec: `spec-19-1-governance-conformance-vectors.md` (review round 1, 2026-10-23)
  summary: Skip-arm-on-read-error in `enforce_budget` — a failed totals/cost read degrades to 0 and the decision runs on the fabricated total (a zero ceiling fires a breach on a fabricated 0 total). Pre-existing 3-2/3-3 degrade-to-zero semantics; story 19-1 review round 1 added the surfaced-not-silent diagnostic (the supervisor's enforcement breadcrumb names the instance + the degraded scope, decisions unchanged). Changing the DECISION (skipping the arm / failing closed on a degraded read) is a money-path behavior change deferred to its own story.
  evidence: `crates/hekma-engine/src/domain/supervisor/usage.rs` — the four `surfaced_read` sites in `enforce_budget` (the zero substitute flows into `governance::GovernanceInput`); the behavior pinned by `a_failed_totals_read_surfaces_the_degradation_and_decides_on_the_zero` (supervisor tests, via the cfg(test) `totals_read_fault_names` seam): breach fires exactly once with limit 0 / observed 0 on degraded reads, diagnostic surfaced. Trigger: a Host reports a misfire (a breach attributed to a read failure rather than real usage).

## Deferred from: implementation of spec-17-5 (2026-10-20)

- source_spec: `spec-17-5-static-linux-release-and-the-container-recipe.md` (static aarch64 Linux — musl AND glibc)
  summary: Static aarch64 Linux release artifacts are DEFERRED — the release matrix gains only the `x86_64-unknown-linux-musl` leg this story; there is no ARM Linux archive (musl or glibc) for a Host to download, and the musl recipe is x86_64-only.
  evidence: the spine's Deferred item (`_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md:359`, the static-aarch64 entry); the story bullet (`_bmad-output/planning-artifacts/sprint-change-proposal-2026-09-30-hosted-platform-readiness.md:379`, "aarch64 is deferred"); the release matrix (`.github/workflows/release.yml:16-43` — the four existing legs plus this story's x86_64 musl leg, still no ARM leg). Trigger: the first Host runs ARM containers, or an ARM Linux release runner is available.
- source_spec: `spec-17-5-static-linux-release-and-the-container-recipe.md` (installer prefers the static musl archive on Linux — supervisor ruling 2026-10-20)
  summary: The Linux installer keeps handing out the glibc archive; making it PREFER the static musl archive on Linux (so plain-installed binaries also run on scratch/distroless and musl systems) is DEFERRED — the static archive stays a manual release-page download for containers/scratch.
  evidence: supervisor ruling 2026-10-20 (spec change log, Ask First ruling 2): switching the Linux default is a real behavioral change — `scripts/public/install.sh` `detect_release_target` (`:282-295`, the target detection with no musl arm; `:406`, the asset name) and its pinned installer tests (`scripts/test_automation.py`, the `install prebuilt x86_64-unknown-linux-gnu (hekma + hkm)` contract) would all move. Trigger: a Host asks for it.


## Deferred from: sprint-change-proposal-2026-10-23-adoptability (correct-course, Batch, 2026-10-23)

- source_spec: `sprint-change-proposal-2026-10-23-adoptability.md` §4.6 (composite marketplace GitHub Action)
  summary: The agents-in-CI recipe ships as workflow YAML + a docs page; the wrapped, marketplace-publishable composite Action is deferred out of v1 scope (D3, ratified 2026-10-23 — in-repo recipe).
  evidence: FR-47's consequences name the recipe + dogfood lane only; the epic section's 20.2 bullet "The composite marketplace Action is deferred". Trigger: a third-party user asks for it.
- source_spec: `sprint-change-proposal-2026-10-23-adoptability.md` §4.6 (full otel SDK / gRPC transport)
  summary: AD-21 option (b) — the opentelemetry + opentelemetry-otlp crate family — stays rejected for v1 and recorded as the standing alternative behind the hand-rolled OTLP/HTTP+JSON exporter.
  evidence: AD-21's alternatives paragraph (ARCHITECTURE-SPINE.md). Trigger: a real traces consumer (post-19.4) or a vendor must-have the hand-rolled path cannot meet.
  19-4 (2026-11-13): kept deferred. The per-call records now exist and are readable (`hekma calls`, `GET /v0/calls`), but no traces consumer or vendor must-have has appeared; the trigger stands.
- source_spec: `sprint-change-proposal-2026-10-23-adoptability.md` §4.6 (Prometheus native scrape endpoint)
  summary: A `/metrics` pull reader on the Control API is deferred; the OTel-Collector bridge covers the Prometheus need (option (c), rejected by Islam 2026-10-23, kept reachable).
  evidence: AD-21 alternatives paragraph. Trigger: a pull-model minority asks after the collector bridge is documented.
- source_spec: `sprint-change-proposal-2026-10-23-adoptability.md` §4.6 (per-agent collector routing)
  summary: Per-instance collector endpoints / tenant headers are deferred; v1 exports one fleet-wide stream to one configured endpoint.
  evidence: AD-21's config surface (one `--otlp-endpoint`). Trigger: a multi-tenant Host needs per-agent routing.
- source_spec: `sprint-change-proposal-2026-10-23-adoptability.md` §4.6 (ledger-sourced exporter re-derivation)
  summary: Exact cumulative accuracy after a bus lag/crash — re-deriving counters from the Usage Ledger instead of bus accumulation — is deferred; v1 surfaces drops honestly (`hekma.otlp.dropped`, restart note) per AI-18.
  evidence: the bus contract's at-most-once crash-window semantics (`crates/hekma-engine/src/domain/bus.rs:50-68`); AD-21's "No durable telemetry persistence" rule. Trigger: a metrics consumer requires lossless-grade figures despite the surfaced-drop honesty.
- source_spec: `sprint-change-proposal-2026-10-23-adoptability.md` §4.6 (gallery install UX)
  summary: `hekma adapter add <name>` fetching checksummed gallery manifests is deferred; the gallery is a read-only docs catalog validated in CI for v1.
  evidence: FR-48's consequences (curated docs page + CI validation only). Trigger: gallery traffic justifies a submission + install flow.

## Deferred from: review round 1 of spec-18-1 (2026-10-24)

- source_spec: `spec-18-1-readiness-probes.md` (review round 1, 2026-10-24)
  summary: The probe wait holds the supervision lock for up to the declared `timeout_ms`, so every OTHER instance's supervision (reaper passes, crash detection, restart execution) pauses while one instance's probe waits — the same accepted bounded-wait posture as the ACP handshake, and the declared budget caps the pause, but a multi-instance host starting an instance with a long probe budget freezes its co-hosted instances' supervision for that long. A lock-free wait (release the lock during the poll loop, or run the wait off-path) is the fix.
  evidence: `crates/hekma-engine/src/domain/supervisor/spawn.rs` — the readiness-probe block runs `run_probe` synchronously inside the start path's `&mut self` scope; docs/manifest.md's `[readiness]` section now states the pause and advises short budgets for multi-instance hosts. Same architecture class as the 17-2 fleet-drain wall-clock deferral (parallel stop ladders need the lock model revisited) — an architecture decision (draft-then-ratify per AI-58), never a review patch. Trigger: a Host runs several agents and reports co-hosted supervision gaps during starts.
- source_spec: `spec-18-1-readiness-probes.md` (review round 1, 2026-10-24)
  summary: A host killed MID-PROBE-WAIT (crash, kill -9) leaves the instance row `starting` with a possibly-orphaned process: the readiness-timeout failure never lands (the start path died holding the lock), and the open-time reconcile does not classify a `starting` row whose process is still alive as probe-failed — the next command adopts the surviving process and proceeds as if no gate had been declared. Honest classification needs a starting-row + live-process + declared-probe arm in the open/reconcile path (or a persisted probe-start marker the reconciler can time out).
  evidence: `crates/hekma-engine/src/domain/supervisor/spawn.rs` — the transition to `failed` runs only in-process (the `TimedOut` arm); the adoption path (`orphan`/open reconcile) has no readiness arm. The detached-start story's terminal-state guarantee holds only same-lifetime. Trigger: a Host kills the service mid-start and reports the instance stuck `starting` (or a running agent that never passed its gate).
- source_spec: `spec-18-1-readiness-probes.md` (review round 1, 2026-10-24)
  summary: The readiness tests' `free_port()` helper binds port 0, reads the port, and drops the listener — a TOCTOU window where another process can claim the port between the drop and the fake_agent's re-bind. A flake would look like a probe timeout or a bind failure in the wrong test. The std-only fix is a passed prebound `TcpListener` (the fake_agent inherits or re-uses it), which needs a fixture-side seam.
  evidence: `crates/hekma-engine/tests/readiness.rs` `free_port()` (bind 0 → local_addr → drop); `crates/hekma-conformance/src/bin/fake_agent.rs` `serve_http_ready` re-binds by number. Trigger: an observed CI flake on the http-get readiness tests — fix the seam, do not retry-loop the port grab.
  **Resolved 2026-11-14 by the 24-3 phase 3 build:** a `starting` row with a live process is settled at adoption: `running` with `adopted-unconfirmed` naming the probe, or `adapter-ready` when none was declared. Re-running the probe at adoption is the stricter alternative, not built.

## Deferred from: review round 1 of spec-18-2 (2026-10-24)

- source_spec: `spec-18-2-liveness-unresponsive.md` (review round 1, 2026-10-24)
  summary: Per-tick liveness evaluation budget (D1) — each reaper pass evaluates every `running` instance's declared check with no per-pass cap, so a host co-hosting N liveness-declaring instances pays N checks per ~250 ms tick (an http-get check is a real loopback connection). A per-pass budget or round-robin (cap checks per pass, rotate the remainder across passes — windows are seconds-wide, a one-pass deferral is invisible) is deferred.
  evidence: `crates/hekma-engine/src/domain/supervisor/reaper.rs` — the liveness arm iterates `self.running` unconditionally on every pass; docs/manifest.md's `[liveness]` section states the cost model honestly. Trigger: a Host co-hosts enough liveness-declaring instances that a pass's check fan-out is measurable.
- source_spec: `spec-18-2-liveness-unresponsive.md` (review round 1, 2026-10-24)
  summary: Clock-step test harness (B2a) — the liveness window tests sleep real wall-clock time (windows of 250-2500 ms, several seconds per drill) and are exposed to scheduler jitter at their bounds; a virtual-clock harness (step the reaper's clock deterministically) would make them instant and jitter-proof. Needs a clock seam through `Supervisor` (an injected `Instant`-source), an architecture-adjacent change to the reaper's shape — not a review patch.
  evidence: `crates/hekma-engine/tests/liveness.rs` (the wall-clock waits and `saturating_sub` slop bounds); `crates/hekma-engine/src/domain/supervisor/reaper.rs` (`std::time::Instant::now()` read directly in the window arms). Trigger: an observed timing flake in the liveness suite on CI, or the next window-semantics story that would otherwise add more sleeping drills.
- source_spec: `spec-18-2-liveness-unresponsive.md` (review round 1, 2026-10-24)
  summary: Open-window visibility (B2b, the P9 defer path) — while a declared window is OPEN (signal failing, not yet expired) the operator has no queryable view of that fact: `fleet`/`show` carry the lifecycle state and the last failure cause, not "a liveness window has been open for X ms". Surfacing it needs a new field on the versioned `FleetEntry` schema (a public wire/JSON surface change — additive, but a schema bump with conformance-report implications), never a silent in-memory-only read.
  evidence: `crates/hekma-engine/src/fleet.rs` (the versioned `FleetEntry`); the window state lives only in `Supervised::liveness_failing_since` (`crates/hekma-engine/src/domain/supervisor/mod.rs`), in-memory, dropped with the engine. Trigger: an operator asks to see open liveness windows (the diagnostic pair + the expiry are the only surface today).
- source_spec: `spec-18-2-liveness-unresponsive.md` (review round 1, 2026-10-24)
  summary: NTP clock-step resilience for file-age freshness (the production side of the round's clock findings; the B2a entry above is the test-harness cousin) — `file_fresh` derives a heartbeat's age from the file's WALL-CLOCK mtime against `SystemTime::now()`, so a FORWARD NTP step instantly stales every healthy heartbeat (fleet-wide StartWindow → mass unresponsive restarts; the `Instant`-based window only bounds each blast to one window) and a BACKWARD step grants a hung agent fresh-status for the whole step (a future mtime is clamped to age 0 = fresh). Amended at the 18-4 review round (2026-10-24, D3): the DRAIN's idle_file wait rides the SAME `file_fresh` predicate (2 s slack), so the same distortion applies — a forward step can stale a genuinely-idle agent's marker and burn a drain's bound; a backward step can read a still-working agent's marker as idle and complete the drain early. The drain-level mitigations are documented honesty (the 2 s slack, the bound, the wall-clock note in the manifest docs), not a fix. Deeper mitigations (mtime-monotonic cross-check, or deferring the first post-step failure) are heuristics with their own failure modes — not a review patch.
  evidence: `crates/hekma-engine/src/domain/probe_kinds.rs` (`file_fresh` — `metadata().modified()` vs `SystemTime::now()`, future-mtime clamp) — shared by the liveness heartbeat AND the drain idle wait (`crates/hekma-engine/src/domain/supervisor/drain.rs` calls it with `DRAIN_IDLE_FRESH_SLACK_MS`); the liveness window clock in `crates/hekma-engine/src/domain/liveness.rs` is `Instant`-based (monotonic) but the SIGNAL it observes is wall-clock. Trigger: a fleet on stepping-NTP infrastructure reports false liveness windows or missed staleness across a step — or a drain completes/times out wrongly across one.


## Deferred from: review round 1 of spec-18-3 (2026-10-24)

- source_spec: `spec-18-3-exit-code-classes.md` (review round 1, 2026-10-24 — patch-round finding)
  summary: A fake_agent fixture flag for a TRUE 7→75→7 interleave — per-launch exit selection. Today launch args are snapshotted at registration (a manifest rewrite cannot change a chain's relaunch args) and `--crash-times` bounds crashes to the FIRST N launches, so an armed self-crash always lands BEFORE any declared `--exit-with` on the same launch and the declared exit fires on EVERY launch. The result: charged crashes can only precede requested recycles in a chain, and the review's ideal drill — build a requested-recycle streak, then charge a STABLE crash, then prove the streak was forgiven (depth restarts at 1) — is unbuildable. The review round pinned the mechanics instead: the B3 rework (7,7,75,75) kills the charging/zeroing mutants and pins the surfaced depth, and the streak-drop is unconditional in `plan_restart` (A2/A6). A flag like `--exit-with-launches "4:=75"` (exit-with only on launch N+) — or an exit bound tied to the crash-state counter — would unlock the true interleave drill.
  evidence: `crates/hekma-conformance/src/bin/fake_agent.rs` — `--exit-with` fires unconditionally in the linger loop for every launch; `effective_crash_after` bounds only the crash; the C5 cross-check deliberately keeps bounded `--crash-times` configs legal at any deadline (the B3 shape depends on it); `crates/hekma-engine/tests/exit_codes.rs` `restart_requested_exit_relaunches_without_charging_the_counter` documents the shape deviation. Trigger: a story needs to prove stable-crash streak forgiveness end-to-end, or the review of a future restart-policy story asks for a charged-crash-after-recycles drill.
- source_spec: `spec-18-3-exit-code-classes.md` (review round 1, 2026-10-24 — item D1)
  summary: Adoption resolves liveness and exit codes via TWO INDEPENDENT reads of the same manifest file — `adapter_launch_facts` is called twice in the adoption path (once for the liveness resolution, once for the classes), so a manifest rewritten between the two reads yields MIXED-GENERATION supervision (liveness from generation A, exit codes from B) for the adopted instance's lifetime. The fix is a read-once resolver variant that resolves every declared section from ONE parsed document — it touches the three-sibling resolver API (`resolve_readiness_probe`/`resolve_liveness_check`/`resolve_exit_codes` all take the manifest path independently), an API-shape change beyond a review patch.
  evidence: `crates/hekma-engine/src/domain/supervisor/reaper.rs` — the adoption path's two `adapter_launch_facts` + read + parse round-trips; the "don't spam the same degradation twice" ordering note only holds because the liveness call happens to run first (blind-hunter finding, review round 1). Trigger: a host reports mixed-generation supervision (a liveness window from one manifest generation governing an exit-code table from another) after a manifest rewrite lands mid-adoption.


## Deferred from: review round 1 of spec-18-4 (2026-10-24)

- source_spec: `spec-18-4-cooperative-pause-drain.md` (review round 1, 2026-10-24 — item D1)
  summary: The drain's whole bounded phase runs UNDER THE INSTANCE'S SUPERVISION LOCK — step (a)'s command, step (b)'s idle/child wait, all of it — so OTHER instances' reaper-driven supervision (readiness probes, liveness checks, crash detection) pauses for up to the drain's bound while one drain waits (documented in the manifest docs, the readiness section's accepted-posture precedent). A3's child-poll inside the wait exists precisely BECAUSE of this hold: the ~250 ms reaper cannot poll the child for us from outside the lock, so the drain polls it directly. The rework — a wait that parks without holding the lock (a lock-free parked-drain state the reaper observes, or a supervisor-channel poll seam) — changes the supervisor's lock architecture, not a review patch. The current shape is honest about the trade and bounded by the drain's own three-tier bound.
  evidence: `crates/hekma-engine/src/domain/supervisor/drain.rs` (the wait loop polls `self.backend.poll` under the lock — the code comment names the defer); `crates/hekma-engine/src/domain/supervisor/mod.rs` (the supervision lock the reaper's per-instance work also takes). Trigger: a host co-hosting many instances reports supervision stalls (late probes/liveness windows) that correlate with long drains, or a future drain feature needs the reaper to act during the wait.
- source_spec: `spec-18-4-cooperative-pause-drain.md` (review round 1, 2026-10-24 — item D2)
  summary: The lifecycle-command overrun kill is SINGLE-PID — `run_bounded_command` kills the direct child only (`kill_and_reap_bounded` → `std::process::Child::kill`, plus the `KillOnDrop` fire-and-forget guard), NOT the child's process group / job object (the STOP ladder's escalation is group-based; this seam is not). A pause command that spawns its own children and then overruns its cap leaves those GRANDCHILDREN orphaned and running after the kill — the engine reports the overrun honestly (with the bounded-reap note when even the direct child would not confirm), but the collateral processes are the adapter's to manage. A process-group/job-object lifecycle for spawned commands needs a backend-trait seam (spawn-into-group + group-kill across Linux/macOS/Windows job objects) — an adapter-api/backend shape change, not a review patch.
  evidence: `crates/hekma-engine/src/domain/supervisor/drain.rs` (`run_bounded_command` — plain `Command::spawn`, `kill_and_reap_bounded`, `KillOnDrop`; no `process_group`/job-object plumbing, contrast the stop ladder's group-based escalation); the B7 TERM-immune drill (`sh -c "trap '' TERM; sleep 60"`) pins the direct-child kill only. Trigger: an adapter's pause command reports orphaned grandchildren after a cap kill (or a review of a future command-spawning surface asks for group semantics).


## Deferred from: spec-20-3 review triage (2026-10-24)

- source_spec: `spec-20-3-adapter-gallery.md` (review finding: fragment anchors unvalidated)
  summary: check_docs strips `#fragment` targets, so the gallery's deep anchors (adapter-contract.md#…, agents.md#the-re-validation-duty) break silently when a heading is reworded — fragment-existence validation is deferred.
  evidence: scripts/check_docs.py validate_link skips http(s) and fragments (:242-248); ten gallery pages lean on deep anchors. Trigger: the first heading reword breaks a gallery link.
- source_spec: `spec-20-3-adapter-gallery.md` (review finding: lane cost as the gallery grows)
  summary: the gallery lane runs the full TCK suite serially per manifest (~4s each today); pacing (subsets, parallelization, or a budget cap) is deferred until the manifest count grows.
  evidence: gallery_manifests.rs single-loop design; measured 3.7-3.9s per manifest at one entry. Trigger: manifest entries grow past a handful or the lane exceeds its budget on windows-latest.
- source_spec: `spec-20-3-adapter-gallery.md` (review finding: same comment error upstream)
  summary: crates/hekma-engine/tests/hermes.rs carries the same misattributed SAFETY comment ("edition 2024 requires the unsafe block") — fixed in the gallery test, deferred there (untouched file).
  evidence: set_var/remove_var are unsafe on all editions since Rust 1.82; the workspace is edition 2021. Trigger: any change touching that block.

## Deferred from: implementation of spec-20-2-agents-in-ci (2026-10-24)

- source_spec: `spec-20-2-agents-in-ci.md` (installer version pin / musl target knob)
  summary: The installer has neither a version pin nor a musl target knob — `scripts/public/install.sh` resolves the LATEST release and hands out the glibc archive only — so a CI workflow wanting a reproducible, checksum-verified binary must download the static musl archive directly (curl + `sha256sum -c`, the docs/agents-in-ci.md recipe) instead of using the installer. Growing the knob touches the installer contract (a public release surface) and its pinned installer tests (test_automation.py's install contract cases), so it is out of a docs-page story's scope by design (the spec's pre-decided checkpoint 3).
  evidence: `scripts/public/install.sh` `detect_release_target` (no musl arm, no version env) and the docs/agents-in-ci.md step-1 honesty note that names the gap; the lane/page split in the spec change log (the dogfood lane builds the branch binary precisely because no pinned-install surface exists). Trigger: a user asks for pinned (or musl) installs.

## Deferred from: implementation of spec-20-1-otlp-telemetry-export (2026-10-25)

- source_spec: `spec-20-1-otlp-telemetry-export.md` (pre-decided gate: https deferred)
  summary: The OTLP exporter accepts http:// endpoints ONLY in v1; an `https://` value is a typed startup refusal naming the deferral. Reopens when a user names an https collector as a real need — the work is a TLS connector on the host's POST client (the engine's metering listener already proves the hyper-rustls shape, vendored roots) plus a self-signed-root test seam, all inside `crates/hekma-host/src/otlp/client.rs`.
  evidence: `crates/hekma-host/src/otlp/client.rs` `build_post_url` (the https arm returns the named-deferral refusal); `docs/telemetry.md` "The https deferral" section documents the local-collector bridge as the supported posture. Trigger: a user names an https collector as a real need. **RESOLVED 2026-11-14 by 24-5 (`otlp-metrics v2`).**
- source_spec: `spec-20-1-otlp-telemetry-export.md` (epic context: ledger-sourced re-derivation)
  summary: Ledger-sourced lossless re-derivation of the exported counters (closing the at-most-once crash/lag window) stays deferred — already recorded by the 2026-10-23 entry for the bus contract; the exporter inherits it unchanged and its restart-reset is documented in `docs/telemetry.md`.
  evidence: the 2026-10-23 deferred entry for the event bus's at-most-once window; `docs/telemetry.md` "Restart-reset semantics".
- source_spec: `spec-20-1-otlp-telemetry-export.md` (three-layer review, 2026-10-25: cost series from ordinary usage)
  summary: Per-usage-event cost in the `UsageUpdate` engine payload — an additive `cost` field on `UsageUpdateEvent` (the engine already computes derived cost per commit for enforcement) that lets the OTLP exporter feed `hekma.usage.cost` from EVERY usage event instead of only cumulative-scope dollar breaches, so an instance that never breaches its cap still exports a cost series.
  evidence: `crates/hekma-host/src/otlp/payload.rs` `observe` (the BudgetBreach arm is the only cost feed — the Cumulative-scope gate); `docs/telemetry.md` "The cost-series limitation" names the gap honestly. Engine-side additive field (no shape break; serde `default` + `skip_serializing_if` like the 3-3 dollar fields). Trigger: a consumer needs cost series without dollar breaches.
- source_spec: `spec-20-1-otlp-telemetry-export.md` (three-layer review, 2026-10-25: exporter health surface)
  summary: Exporter health on the Control API — a `/v0/telemetry` (or fleet-shape) endpoint reporting the exporter's live state (configured endpoint, last delivery outcome, dropped-counter value, in-flight count) so an operator can see the export surface without reading stderr or the collector's side.
  evidence: the exporter's state lives only inside its task (`crates/hekma-host/src/otlp/task.rs` `MetricState`) and surfaces through notes + the `hekma.otlp.dropped` self-metric — no queryable surface exists; the Control API's mount order (exporter stops before/with the API) already gives the shutdown story. Trigger: an operator asks for exporter state without the collector path.

## Deferred from: implementation of spec-19-2-the-wire-fence-block-breach-action (2026-10-30)

- source_spec: `spec-19-2-the-wire-fence-block-breach-action.md` (Design Notes: when the fence lifts)
  summary: A live Run's wire fence does not lift when its ceiling is raised; it lifts only when the Run ends (the next Run re-checks the ceiling at start). Live un-fencing needs a trigger on config write that clears the `block` reasons whose ceilings now sit above the totals, alongside the within-Run latch re-arm.
  evidence: `crates/hekma-engine/src/metering/fence.rs` (bits are only ever set; the fence lives with the listener); readiness 2026-10-30 finding (refuted to low), option 1 taken. Trigger: story 21.6 (`hekma budget`, the within-Run latch re-arm) — clear the matching fence reasons in the same change.
  resolved: story 21-6 (`spec-21-6-selectors-and-hekma-budget.md`: every raise path — `hekma budget set`, an instance `budget.*`/`cost.rate.*` config write, a Policy change — runs the one `runs::limits::re_arm` pass, which clears the matching fence reasons per reason through `WireFence::clear`; docs/hosting.md and docs/commands.md fence sections updated) 2026-11-12
- source_spec: `spec-19-2-the-wire-fence-block-breach-action.md` (Design Notes: Restart Policy relaunch)
  summary: A Restart Policy relaunch begins a new Run in today's code (a fresh run id and per-run total), so a per-run `block` fence does not carry into it; a fenced agent that crashes and is relaunched gets a fresh per-run budget each relaunch, bounded only by the Restart Policy and any cumulative ceiling. Surfaced by a diagnostic at relaunch (`note_relaunch_lifts_per_run_fence`) and in docs/hosting.md.
  evidence: `crates/hekma-engine/src/domain/supervisor/spawn.rs` mints a fresh `RunId` on every (re)spawn; the spine's Run (AD-25) spans Restart Policy relaunches. Trigger: story 21.2 (the AD-25 Run that spans relaunches) — carry the per-run fence reasons across a relaunch in the same change.
  resolved: story 21-2 (`spec-21-2-runs-as-first-class-entities.md`: a relaunch keeps the Run, so the per-run latch and fence carry; the relaunch diagnostic is removed) 2026-11-02
- source_spec: `spec-19-2-the-wire-fence-block-breach-action.md` (AI-55 adversarial review, finding 8)
  summary: A fenced instance reads only `running` in the Fleet listing and `agent status`; the fence shows on the engine diagnostic line, in the breach event (`action: "block"`) and to the agent itself (every model call gets the 402), but not on the operator's state surface. A "fenced (`<code>`)" marker on the Fleet budget cell or status would close it.
  evidence: `FleetEntry`/`BudgetView` (crates/hekma-engine/src/domain/fleet.rs) carry the configured action, not the live fence; the fence lives on the listener (`WireFence`) with no read path to the Fleet. Trigger: the AD-26 disposition surface (stories 23.1/23.4 store the per-Run disposition on `runs` for `hekma ps`) — show `block` there; earlier if an operator reports a fenced agent read as healthy.
  resolved-in-part by story 21-5 (2026-11-12): the listing slice landed — `hekma ps` rows carry the latched (dimension, scope, action) set and render `breach[block]`, so a fenced agent reads as breached-with-block on `ps` from this story (`--json` carries `latched`). The full disposition surface (held-call count, oldest held age, per-call records) stays 23.4.

## Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)

- source_spec: `spec-21-1-the-store-writer-and-run-scale-storage.md` (Design Notes: the outbox in state.db; the resync cursor)
  summary: The per-instance history reads still return a whole history: `resync_events` keeps its per-family count cursor (a position is a row ordinal, so the read walks the instance's rows in keyset pages and skips the prefix in memory), and `transition_events` / `budget_breach_events` return every row. The same is true of `classify_pause_kind`, which scans the transition history for the last pause under the coarse locks. The O(history) cost is unchanged from the file reads they replace, but AD-27 says every list read is keyset-paginated with a bounded page.
  evidence: `crates/hekma-engine/src/domain/resync.rs` (`read_committed`), `Registry::transition_events` / `breach_events`, `supervisor/lifecycle.rs` (`classify_pause_kind`). Trigger: story 21.5 (`hekma ps`, the first keyset-paged listing and Control API pagination) — add a row-id cursor to the per-instance event reads and a "last transition into state" query.
  re-deferred by story 21-5 (2026-11-12): `hekma ps` never reads per-instance event history (the listing reads runs/labels/run_policy/rollups/latches only, and the SSE replay reads the outbox, already seq-keyset) — the trigger did not fire. New trigger: story 24.4's scale pass, or the first paging consumer of per-instance events.
- source_spec: `spec-21-1-the-store-writer-and-run-scale-storage.md` (Design Notes: batching)
  summary: Drained usage is one acked writer job per event, so a drain pass of N events costs N batch transactions; the 512-event / 250 ms batching only applies to unacked jobs, whose first producer is the shared proxy's per-call records. A drain pass could submit its events as one job with per-event SAVEPOINTs and keep the park-and-retry per event.
  evidence: `supervisor/usage.rs` (`ingest_usage` per event; the drains break on the first failed event); the bench (`store::writer::tests::bench`) measures the per-job cost. Trigger: story 24.4's scale benchmark, or a measured drain stall above the FR-10 bound.
- source_spec: `spec-21-1-the-store-writer-and-run-scale-storage.md` (Design Notes: launch generation)
  summary: An agent that re-emits a self-reported usage line it first emitted before an adoption is counted again, because the adoption bumped the launch generation in the dedup key. The engine itself never re-reads such a line (the drain anchors at end of file on adoption), and the error is an overcount, AD-8's safe direction.
  evidence: `store/run_store_sqlite.rs` (`idx_usage_events_dedup` on instance, run, generation, sequence); `supervisor/reaper.rs` bumps the generation at adoption. Trigger: story 21.2 (a Run that spans relaunches) — decide whether self-reported rows key on the agent process's launch and observed rows on the engine's attach.
  re-deferred by story 21-2 (2026-11-02): the Run now spans relaunches but the dedup key is unchanged (instance, run, generation, sequence); the overcount stays the safe direction. New trigger: story 23.1, when proxied usage keys on call ids and self-reported usage is the only sequence-keyed source.
- source_spec: `spec-21-1-the-store-writer-and-run-scale-storage.md` (AD-27 scope)
  summary: Ended-Run compaction (a compacted-Run rollup, then deleting `runs` detail rows), the calls store and the published snapshot are not in this story: they need the `runs` table (21.2), the shared proxy (23.1) and the snapshot publisher (21.2).
  evidence: readiness resolution 2026-10-30 names 21.2 for the snapshot publisher and 23.1 for the calls store; `usage_rollup_run` is keyed by (instance, run id) until `runs` exists. Trigger: story 21.2 (re-key the per-Run rollup by run and add the compaction window), 23.1 (calls store).
  19-4 (2026-11-13): the calls store's read half is resolved (the read port, `Engine::list_calls`/`call`, `/v0/calls`, `hekma calls`). Rotation and retention stay with story 24.4.
  partly resolved by story 21-2 (2026-11-02): the snapshot publisher ships; `usage_rollup_run` stays keyed (instance, run) and becomes a subtree total (each ancestor under its own instance). Still open: ended-Run compaction and the retention window. New trigger: story 21.5 (`hekma ps --all` and the retention window it lists against).
  resolved-in-part by story 21-5 (2026-11-12): the window's default and its READ-side meaning land (`ENDED_RUN_RETENTION_DAYS = 7` bounds both `hekma ps` views; docs/runs.md). The configurable knob and compaction (deleting detail rows into compacted rollups) stay with 24.4 — one mechanism, one owner; a knob with no enforcement behind it would hide rows without removing them. New trigger: story 24.4.
- source_spec: `spec-21-1-the-store-writer-and-run-scale-storage.md` (AI-55 adversarial review, finding 7)
  summary: `usage_events.instance_id` is nullable since schema 12, and SQLite treats NULLs as distinct in a UNIQUE index, so a self-reported row with no instance would never dedup against its replay. Nothing writes an instance-less row yet.
  evidence: `store/run_store_sqlite.rs` (`idx_usage_events_dedup` on instance, run, generation, sequence). Trigger: the first instance-less writer (story 21.2's Runs or 23.1's proxied usage) — key instance-less rows on (run, generation, sequence) or require a call id.
  re-deferred by story 21-2 (2026-11-02): child Runs' rows carry the hosting instance, so 21.2 writes no instance-less usage. New trigger: story 23.1.

## Deferred from: implementation of spec-21-2-runs-as-first-class-entities (2026-11-02)

- source_spec: `spec-21-2-runs-as-first-class-entities.md` (Design Notes: child Runs)
  summary: A child Run's own `pause`, `stop` and `block` Breach Actions are refused at open even when the hosting process has a wire path, because holding or rejecting one Run's calls does not exist yet; the verb × Control Depth cells for `announced` hold/reject and Breach Actions stay `pending`.
  evidence: `domain/runs/ops.rs` (`action_refusal`), `domain/runs/verbs.rs` (`available: false` cells), `crates/hekma-conformance/fixtures/verb-depth.json`. Trigger: story 23.4 (wire hold / reject) — accept them, execute them over the child's calls, and flip the fixture cells.
- source_spec: `spec-21-2-runs-as-first-class-entities.md` (Design Notes: child usage before 23.1)
  summary: No public surface submits usage to a child Run; the pipeline evaluates any Run's ancestor chain, but only engine tests attribute usage to a child (`Supervisor::commit_run_usage`, cfg(test)). A Host's child Runs therefore carry ceilings and cascade, but meter nothing until attributed calls exist.
  evidence: `domain/supervisor/runs.rs` (`commit_run_usage`); the readiness ruling scoped 21.2 to registry, rollup and cascade bookkeeping. Trigger: story 23.1 (the shared proxy attributes calls by run identity) — route attributed usage through the same pipeline job.
- source_spec: `spec-21-2-runs-as-first-class-entities.md` (Design Notes: the snapshot)
  summary: The Run snapshot is published copy-on-write, so a publish costs O(open Runs) pointer copies, and each engine process publishes its own (a child opened by a CLI engine reaches `hekma serve`'s snapshot only when that host next reloads it, which nothing does yet).
  evidence: `domain/runs/snapshot.rs` (`RunSnapshot::with`), `Registry::open` (the one initial load). Trigger: story 21.4 (one data-path owner: the CLI routes writes through the host, so one writer publishes) and story 24.4 (O(changed entries) publish at scale).
- source_spec: `spec-21-2-runs-as-first-class-entities.md` (Design Notes: depth changes)
  summary: The `depth-fallback` Anomaly is raised only when a Run's depth changes; nothing raises it yet in production, since children are refused unexecutable actions at open and supervised Runs carry their actions in instance configuration.
  evidence: `domain/runs/ops.rs` (`sync_depth`). Trigger: story 21.3 (Policy-inherited Breach Actions fall back to `warn` with an Anomaly) — raise the same Anomaly from Policy resolution.
- source_spec: `spec-21-2-runs-as-first-class-entities.md` (AI-55 adversarial review, finding 2)
  summary: Between a planned relaunch being dropped (its engine exited during the backoff) and the next engine open, the Run reads `active` with the `failed` Anomaly; the open's sweep then ends it (`relaunch-not-run`). A concurrently running host that does execute the relaunch reopens it, so the Run can read `ended` briefly before it runs again.
  evidence: `domain/runs/ops.rs` (`end_runs_without_a_process`, the reopen in `ensure_supervised`), called from `adopt_orphans`. Trigger: story 21.4 (one data-path owner executes every plan) — the window closes.

## Deferred from: implementation of spec-21-4-one-data-path-owner (2026-11-02)

- source_spec: `spec-21-4-one-data-path-owner.md` (Design Notes: the auto-started host lifetime)
  summary: The auto-started host's idle check counts `starting`/`running`/`paused`/`stopping` instances as live, so a `failed` instance whose Restart Policy relaunch is still in its backoff does not hold the host: an idle window that elapses inside a crash-loop backoff (no command for 30 s) drains the host and the relaunch never runs. The row stays `failed` with its crash cause — honest, but the restart is lost.
  evidence: `crates/hekma-host/src/lib.rs` (`autostart_idle_exit`) reads `Engine::list` states only; the backoff plan lives in the reaper task (`engine.rs` `spawn_reaper`), which has no public "restart pending" read. Trigger: story 21-2 (Runs carry their status durably) — count a Run with a pending relaunch as live, or expose the reaper's pending plans.
- source_spec: `spec-21-4-one-data-path-owner.md` (Design Notes: reads stay local)
  summary: A read-only command's `logs --follow` decides ONCE, when it starts, whether to stream the raw `agent.log` fallback: on when the Service Host holds no live attributed capture for that instance (`/status` `live_capture`), off when it does. If the host starts the instance while the follow runs, the fallback stays on and a line can show twice (raw and attributed) until the follow is restarted; if the host exits mid-follow, the raw lines stop until the follow is restarted. The in-process CLI re-checked its own engine every poll, but that engine never held another command's tailer either, so the double-report case is not new.
  evidence: `crates/hekma/src/cli/agent.rs` (`logs`, `host_holds_live_capture`). Trigger: the 21.5 `hekma ps` supervision read — re-check the capture each poll (a cheap `/status` call) or stream through the host.
  re-deferred by story 21-5 (2026-11-12): `hekma ps` is a one-shot read with no polling, so the trigger did not fire. New trigger: story 21.7 (`hekma top`, the surface that polls).
- source_spec: `spec-21-4-one-data-path-owner.md` (Design Notes: engine notes)
  summary: The engine notes a write raised ride back in the `x-hekma-engine-notes` header by TIME WINDOW, not by causation: a note another concurrent request (or the host's reaper) raised while a write ran is printed on that write's stderr too. The old in-process engine printed the same bytes (its own reaper ran during the command), so nothing is lost, but two concurrent commands can each see the other's note.
  evidence: `crates/hekma-host/src/control/notes.rs` (`NoteTap` captures every open request); the engine's diagnostic sink carries no request id. Trigger: an engine diagnostic API that tags a note with the instance (or Run) it concerns — filter the capture by the request's instance.
- source_spec: `spec-21-4-one-data-path-owner.md` (independent review, finding 6)
  summary: A routed lifecycle verb prints the state from the host's post-commit Fleet read-back, not the instance the engine call returned. If that read-back fails after the change committed (a concurrent remove, a store error), the command exits non-zero although the start/stop applied; an agent that dies within the read-back window prints `failed` where the in-process CLI printed `running`.
  evidence: `crates/hekma-host/src/control/routes.rs` (`read_back_show` after `start`/`stop`/`pause`/`resume`); `crates/hekma/src/cli/agent.rs` (`Routed::instance_or_err`). Trigger: the next Control API document change for the lifecycle verbs — carry the engine's returned instance beside the read-back, or answer a failed read-back after a commit with a note instead of an error.
- source_spec: `spec-21-4-one-data-path-owner.md` (independent review, finding 7)
  summary: `<state-dir>/serve.log`, where every auto-started host appends its output, is never rotated or trimmed.
  evidence: `crates/hekma-host/src/local.rs` (`spawn_detached` opens it append-only). Trigger: the first report of a large `serve.log`, or the log-capture bound work for host logs — rotate at a size bound like the agent logs.

## Deferred from: implementation of spec-21-9-bound-labels (2026-11-03)

- source_spec: `spec-21-9-bound-labels.md` (Design Notes: the Policy hook)
  summary: Every committed bound-label change (verb, config write, relaunch, adoption) calls `domain::runs::policy::labels_changed` inside the same writer job, but the hook returns no changes: Policies do not exist yet. A Run created with configuration labels does not call it (creation is not a label change), so Policy resolution at creation is 21.3's own step.
  evidence: `domain/runs/policy.rs` (no-op body; under test it notes each call on the returned `RunChanges`, which pins every path), `domain/runs/ops.rs` (`write_labels`). Trigger: story 21.3 — fill the hook with the Run's Policy re-resolution and resolve Policies at Run creation.
- source_spec: `spec-21-9-bound-labels.md` (Design Notes: Selectors; Routing)
  summary: The CLI resolves a Selector locally (one indexed read of state.db, read-only), confirms, then labels exactly the listed ids with one `PATCH /v0/runs/{id}/labels` per Run through the local Service Host; the Control API has no Selector resolution or set token.
  evidence: `crates/hekma/src/cli/label.rs` (`run`, the routed write in `apply`), `Engine::select_runs`. Trigger: story 21.6 (Selector set tokens on the Control API and on every verb).
  resolved: story 21-6 (`POST /v0/runs/select` mints a set token; `hekma label --selector` selects through the host and applies ONE `PATCH /v0/runs/labels`; the lifecycle verbs and `hekma budget` ride the same `cli/fanout.rs`) 2026-11-12
- source_spec: `spec-21-9-bound-labels.md` (Design Notes: Caller guard)
  summary: The Caller guard (`labels::check_caller_labels`) has one caller today, the child open, where it is vacuous for a fresh Run; the store's Caller upsert (`RunRecords::replace_labels` with `LabelSource::Caller`, which never replaces a bound row at the SQL level) has no production caller yet.
  evidence: `domain/runs/ops.rs` (`open_child`), `store/runs_sqlite.rs` (`replace_labels`, `#[cfg_attr(not(test), allow(dead_code))]` on the port method). Trigger: stories 22.1/23.1 (announce and identity-header Caller labels) — route every Caller-label write through both.
  partly-absorbed: story 22-1 (2026-11-12) — a Run-Key child open routes its Caller labels through `check_caller_labels` (`domain/runs/keys.rs::open_child_as` → `ops::open_child`). There is still no Caller label update after creation, so the Caller upsert's first caller stays with 23.1/23.2. Re-pointed trigger: stories 23.1/23.2 (identity-header and announce Caller labels).
  resolved: story 23-2 (a re-announce of an open identity upserts its Caller labels through `check_caller_labels` and `replace_labels(LabelSource::Caller)` — `domain/runs/announce.rs::renew`; the port method's dead-code allow stays only on its doc) 2026-11-13
- source_spec: `spec-21-9-bound-labels.md` (Design Notes: the planners)
  summary: A configured key replaces a Caller label on the same key, and if the configuration later drops the key, the Caller's value does not come back (the Caller row was replaced, not shadowed). The same holds for a verb label set over a Caller key and then removed. Bound wins by design; the Caller can set the label again where its surface allows.
  evidence: `domain/runs/labels.rs` (`plan_config_sync`, `plan_label_change`). Trigger: an operator or Host report of a lost Caller label, or story 23.1 if identity-header labels need to survive an Operator override.

## Deferred from: implementation of spec-21-3-policies (2026-11-10)

- source_spec: `spec-21-3-policies.md` (Design Notes: Scent-Check in 21-3)
  summary: Scent-Check behavior (`off`/`shadow`/`enforce`) does not exist; 21-3 stores the field on every Policy row, resolves it through the tie order and refuses `shadow`/`enforce` at create/change with `scent-unavailable`. The modes take effect — and Q9's per-environment default is decided — with story 22.3, which never overwrites an Operator-edited default Policy.
  evidence: `domain/runs/policy.rs` (`ScentCheckMode`, the resolver's scent arm), `registry_policy.rs` (`ScentUnavailable` refusal); PRD §13 Q9 interim. Trigger: story 22.3.
  resolved: story 22-3 (the `scent-unavailable` refusal is gone and the modes act per call at the proxy: `metering/proxy/forward.rs` Scent-Check arm, `WireError::UnscentedCall`; Q9 decided as `off`, the default Policy seed untouched) 2026-12-01

- source_spec: `spec-21-3-policies.md` (Design Notes: the policy change job)
  summary: A Policy change's re-arm covers the POLICY trigger only; `hekma budget` and plain config-write raises re-arm with story 21.6 (which generalizes the same rule and clears matching fence reasons), and Selector set tokens on the Control API are 21.6's too — the CLI resolves a Selector locally today.
  evidence: `registry_policy.rs::re_arm` (the policy-change job); FR-60's budget-trigger sibling lands with 21.6. Trigger: story 21.6.
  resolved: story 21-6 (`re_arm` promoted to `domain/runs/limits.rs`, its rule the pure `governance::re_armed_keys`; the budget job and the config-write path call it; Selector set tokens on the Control API) 2026-11-12

- source_spec: `spec-21-3-policies.md` (Design Notes: What 21-3 does NOT do)
  summary: Wire Runs' enforcement through the shared proxy — the snapshot entry carries the resolution but nothing reads it on a call path until 23.1; until then depths below `supervised` execute no action (the depth fallback covers them honestly). `hekma ps` (21.5) carries the "kept on pause by upgrade" note to the Run-first surface; today the note lives on `fleet`/`show`/`run show`.
  evidence: `runs/policy.rs` (the snapshot entry), `cli/agent.rs::breach_default_note`; FR-49's verb×depth table. Trigger: stories 23.1, 21.5.
  resolved-in-part by story 21-5 (2026-11-12): `hekma ps --json` items carry `kept_on_pause` (the marker reached the Run-first surface); the compact table omits it by width discipline. Trigger: story 23.1 for the enforcement half.
  resolved: story 23-1 (the shared proxy reads the published snapshot entry per call and applies the fence, the verb dispositions and the Scent-Check Mode: `metering/proxy/forward.rs` `serve_resolved`; the `kept_on_pause` half reached `hekma ps --json` with 21-5) 2026-12-01

- source_spec: `spec-21-3-policies.md` (I/O Impact Matrix)
  summary: The hekma-engine semver baseline does NOT move for 21-3 — the orchestrator ruled (2026-11-09) that every story in this unreleased cycle stays on 0.12.0, whose 0.11→0.12 bump already permits breaking changes; the new `EngineEvent`/`Anomaly`/`RunError` variants and `FleetEntry` field are breaking additions within the unreleased 0.12.0, announced in the Unreleased banners. No follow-up baseline bump is owed for this story.
  evidence: CHANGELOG.md + docs/RELEASE_NOTES.md Unreleased banners; 21-2's 0.11→0.12 bump (PR #376). Trigger: none.

- source_spec: `spec-21-3-policies.md` (Verification — the bench)
  summary: The 21-1 writer bench's AFTER numbers on this branch: 10,000 pipeline events seeded at ~6,583/s (two runs: 6,583/s and 6,704/s on one build, ±2% noise), acked write p99 257 µs, usage-commit-to-decision 1.39 ms — inside 21-1's gates (batch ≤250 ms, acked p99 ≤50 ms, commit-to-action ≤1 s). The BEFORE side (the merge-base build) was not rebuilt in this session to keep the in-flight suite's target dir stable; the per-event path added one `Arc` clone and the pure resolve over a one-Policy set beside the existing config read, and the two same-build runs' spread already brackets the expected delta.
  evidence: `registry_policy.rs` (`PolicyCache`, `resolved_limits`); `store/writer/tests.rs::writer_bench_default_seed` runs of 2026-11-10. Trigger: story 24.4's scale benchmark, or the independent review demanding the base-build number.
  resolved-in-part by story 24-4 (2026-12-01): `perf-budgets --run-scale` now gates the acked-write p99 at 10k, 100k and 1M Runs (`run_scale_acked_write_p99_le_50ms`, `docs/testing.md` ladder table: 6.0 ms at 100k, 34.5 ms at 1M); the merge-base BEFORE number for 21-3's per-event path was still never measured. Trigger: a reviewer demanding the base-build number.

- source_spec: `spec-21-3-policies.md` (independent review round 4 — READY with follow-ups)
  summary: Multi-engine edges the final review rated low, left for a follow-up. (1) A supervising engine that drains usage in the same tick just after another engine's raise evaluates against its stale cached ceiling and latches again; its reload re-check never releases latches, so that key stays latched for the Run (mostly under `warn`). (2) A policy-change job stamps its own fingerprint, which also covers another engine's change committed just before it, so that change's reload re-check is skipped (a raised `block` fence stays up, fail-closed; a lowering fires one call late). (3) The relaunch re-apply reads latches with `unwrap_or_default()`, so a read error skips re-applying a latched `pause` with no diagnostic. (4) The reload re-check lifts the fence before evaluating (a tiny window) and skips silently on a read error. (5) The fingerprint has one-second resolution, and its `:` and `|` separators could be ambiguous (practically unreachable). (6) A child priced at a stored Policy Rate keeps it after an instance `cost.rate.*` write. (7) With a degraded cache, `block` on an instance with no wire listener acts as `warn`. Tests: the L1 fingerprint test can pass across a second boundary even with its fix reverted, the N6 facade test does not pin its "nothing claimed, no event" branch, and the new supervisor tests leave a 10-minute `fake_agent` running when an assertion fails.
  evidence: `domain/supervisor/usage.rs` (relaunch re-apply, reload re-check), `domain/registry_policy.rs` (change job stamp, fingerprint). Trigger: the first multi-engine deployment (embedder plus host), story 21.6 (which reworks the re-arm), or any report of a latch that never re-fires.

## Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)

- source_spec: `spec-21-5-hekma-ps.md` (Design Notes: SSE ids, filter and resume)
  summary: The `/v0/events` Selector filter evaluates each event's subject Run against its CURRENT labels (snapshot first, one store read when absent) — labels-at-event-time is not stored anywhere, so a Run whose labels changed between the event and the stream's delivery delivers against the new set. Documented as a limitation in docs/control-api.md; no data exists to do better.
  evidence: `hekma-host/src/control/sse.rs` (`passes_selector`), `Engine::event_subject_labels`. Trigger: a Host report of a surprising filter decision, or a story that stores labels-at-event-time.
- source_spec: `spec-21-5-hekma-ps.md` (Design Notes: the bench mode)
  summary: The `--ps-seed` gate binds at the CI seed (10k) with the once-retry policy; the 10k/100k/1M ladder and a proxy p99 stay the scale substrate story's (24.4), which owns the proxy and the compaction work the ladder exercises. A local 100k number is recorded in docs/testing.md's measured table (30.06 ms p99, 2026-11-12).
  evidence: `crates/hekma-engine/examples/perf-budgets.rs` (`run_ps_scenario`, `PS_GATED_METRICS`); docs/testing.md. Trigger: story 24.4.
  resolved-in-part by story 24-4 (2026-12-01): the 10k/100k/1M ladder landed as `perf-budgets --run-scale` (`run_run_scale_scenario`, CI at 100k, the 1M row in `docs/testing.md`); the proxy composition (`run_scale_proxy_p99_le_10ms`) is not built. Trigger: the proxy p99 at each rung.
- source_spec: `spec-21-5-hekma-ps.md` (Design Notes: per-row detail)
  summary: Instance-less Runs (wire Runs) read zero usage on the listing until 23.1 re-keys the rollups — the row's usage block shows an honest zero, never a fabricated figure. Cumulative usage and cumulative headroom appear only on process-owning rows by design.
  evidence: `domain/runs/listing.rs` (`assemble`'s instance arm). Trigger: story 23.1 (the shared proxy attributes usage to wire Runs).
  resolved: story 23-1 (the shared proxy re-keyed the rollups by run id; `domain/runs/listing.rs::assemble` reads `run_rollup_by_id` for an instance-less Run, so a wire Run's usage is real; the doc comment above `assemble` still says zero and is stale) 2026-12-01
- source_spec: `spec-21-5-hekma-ps.md` (adversarial review 1, M6 — the listing half)
  summary: `Engine::list_runs` still assembles its page under the registry mutex (the registry owns the one read-only connection), so a large listing briefly contends with the supervisor's poll. The SSE filter half is fixed (the snapshot fast path answers open Runs lock-free), and the API default page is now 50, not 1000, so an unparameterised read is ~300 point reads, not ~6,000. Measured: the first page plus counts is 6.08 ms p99 at 10k Runs and 30.06 ms at 100k (docs/testing.md), the same lock posture as `run show`, `export_events` and every other read facade.
  evidence: `engine.rs` (`list_runs`), `domain/registry.rs` (`list_runs`, the shared `store` reader). Trigger: story 24.4's scale pass (a reader-connection pool outside the registry lock), or a measured supervision-latency regression with listings in flight.
- source_spec: `spec-21-5-hekma-ps.md` (adversarial review 1, L2 — the plan facts)
  summary: The plan pin now reads the production statements and forbids any walk of `runs` outside the v16 listing indexes. Two plans remain linear in their index: `--all`'s open arm and the healthy count walk `idx_runs_open` (every open Run; the count also probes the table for `status`/`anomalies`), and the ended arm sorts the window's rows per page (`USE TEMP B-TREE`). After an `ANALYZE` on a mostly-open store the planner may prefer a bare scan for the count-all and healthy arms; Hekma never runs `ANALYZE` today. A covering partial index `(run_id) WHERE status='active' AND anomalies=''` would make the healthy count index-only.
  evidence: `store/runs_sqlite.rs` (`listing_arms`, `listing_healthy_count`), `store/runs_sqlite/tests.rs` (`the_listing_queries_read_indexes_only_never_a_table_scan`); 6/30 ms at 10k/100k. Trigger: story 24.4's 1M-Run ladder, or the first `ANALYZE` the engine runs.
  resolved-in-part by story 24-4 (2026-12-01): schema v25's `idx_runs_healthy` makes the healthy count index-only (pinned as `COVERING INDEX`) and the 1M ladder ran (90.9 ms first page); the `--all` open arm still walks `idx_runs_open`, the ended arm still sorts per page, and the engine still never runs `ANALYZE`. Trigger: a measured planner miss or the first `ANALYZE`.
- source_spec: `spec-21-5-hekma-ps.md` (adversarial review 1, L6)
  summary: `GET /v0/runs` and `GET /v0/events` ignore unknown query parameters (a typo such as `?selectr=` answers the unfiltered view with 200), and a duplicated parameter gets axum's plain-text rejection instead of the versioned envelope. This is the house convention for every query struct (`ExportQuery`, the Run reads); changing one route alone would make the API inconsistent, and changing all is a Control API contract change.
  evidence: `hekma-host/src/control/routes.rs` (`RunsListQuery`, `ExportQuery`), `control/sse.rs` (`EventsStreamQuery`) — no query struct uses `deny_unknown_fields`. Trigger: a Control API v1 contract pass, or a user report of a silently ignored parameter.
- source_spec: `spec-21-5-hekma-ps.md` (adversarial review 1, L7 — owner rows)
  summary: The `--ps-seed` rows are all child Runs (`process_owner = 0`), so the bench never measures an owner row's extra `usage_rollup_instance` read. The read is one primary-key probe per owner row, and at most one owner per instance is open (the partial unique index), so a 50-row page pays it at most 50 times; the report block keeps its house `story`/`budget_source` keys like the default and serve blocks.
  evidence: `domain/runs/listing.rs` (`seed_perf_rows`, `assemble`), `examples/perf-budgets.rs` (`ps_seed_rows`). Trigger: story 24.4's ladder (seed one open owner per instance and ended owners in the window).

- source_spec: `spec-21-5-hekma-ps.md` (independent review round 2 — READY with follow-ups)
  summary: Low follow-ups from the second review pass. (1) A long, lazily drained SSE replay can overflow the 1,024-slot event ring; the handover then emits a `lagged` frame whose `skipped` count covers events the client already received (nothing lost or duplicated, the frame is wrong) — heal a resume-mode lag by re-reading the outbox. (2) While a Selector filters out a long run of replayed events, the replay loop never checks for shutdown. (3) With a Selector the view arms no longer use their partial index and each page builds the full match set twice (measured ~20–40 ms per page and 70 ms per count at 200k matching Runs) — fold into the 24.4 listing-scale entry. (4) `latest_process_run` may attribute a pre-owner transition (such as `starting`) to the previous, ended owner Run and its labels (unverified on the start path). (5) The CI `--ps-seed` step re-runs every default perf gate (more minutes, more flake exposure); folding the flag into the serve step would avoid it. Also: `writable_api_state` leaks one engine and temp dir per test; the lazy-replay test pins order and dedup but not laziness.
  evidence: `crates/hekma-host/src/control/sse.rs` (the handover and replay loop), `crates/hekma-engine/src/store/runs_sqlite.rs` (the view arms with a Selector), `RunRecords::latest_process_run`, `.github/workflows/ci.yml` (the perf job). Trigger: story 24.4 (listing scale), a Host report of a false `lagged` frame, or the next CI-minutes review.

## Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (Design Notes: `budget show`; the select route)
  summary: 21-5 (`hekma ps`, `list_runs`, `RunSummary`) was not merged into the 21-6 base, so `hekma budget show --selector` pages over the capped Selector read (at most 1000 Runs, sorted by run id, `--limit`/`--cursor` applied client-side) instead of 21-5's indexed listing pages; `POST /v0/runs/select` answers each Run as its `RunRecord` (run id, depth, wire path, status, Anomalies, parent, instance) rather than `RunSummary`; a bare `hekma budget show` (every open Run) is refused — name a target or a Selector; and the set act's lost-patience note points at `hekma run show <run-id>` rather than `hekma ps`.
  evidence: `crates/hekma/src/cli/budget.rs` (`show`), `crates/hekma-host/src/control/dto.rs` (`SelectDocument.runs`), `crates/hekma/src/cli/host_client.rs` (`transport_error`). Trigger: story 21-5 merging — move `budget show --selector` onto `list_runs` paging, answer `select` with `RunSummary`, list every open Run with no target, and name `hekma ps` in the note.
  resolved: the 21-5 merge into ktesio/21-6-selectors-budget (2026-11-12) — `POST /v0/runs/select` answers each Run as its `RunSummary` listing row (`Engine::select_run_summaries`: the capped act set assembled in one snapshot); `hekma budget show --selector` and a bare `hekma budget show` page the Run listing (`list_runs`, the `--all` view, its opaque cursor) instead of a client-side cap; the set act's lost-patience note points at `hekma ps --all`. Pinned by `budget_cli` (bare show, a malformed cursor), the `budget_cli` Unix paging leg, and `control_api`'s select rows.

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (Design Notes: Where a set limit lives; What 21-6 does NOT do)
  summary: The Caller authority rule is a seam: `LimitActor::Caller` may only tighten (`raise-forbidden`), but no surface issues a Caller credential yet — the Control API maps its one bearer class to `Operator`, the CLI is the Operator. Since the first review round a Caller writes its OWN layer (`caller.*` rows), applied only where tighter than every other layer, so a later Operator, Host or Policy tightening wins again; open for 22.x: whether an Operator or Host `--clear` should also reach the Caller's layer (today each actor class edits only its own layer, so an Operator cannot lift a Caller's self-imposed limit), and how the Caller layer is surfaced to the Caller itself.
  evidence: `domain/runs/limits.rs` (`plan_limits` authority check), `crates/hekma-host/src/control/routes.rs` (`LimitActor::Operator`). Trigger: stories 22.x (Run Keys and announce credential classes) — map those classes to `Caller`/`Host`.
  resolved: story 22-1 (2026-11-12) — a Run Key maps to `RunActor::Caller` (→ `LimitActor::Caller`) on `PATCH /v0/runs/{id}/limits`, within its own subtree and re-validated in the job. The open question is decided: an Operator or Host `--clear` also clears the field in the Caller's layer (the Operator outranks; `domain/runs/limits.rs` `plan_limits` `caller_cleared`, pinned by `an_operator_clear_lifts_a_callers_row_too_the_operator_outranks`); an Operator SET never touches the Caller layer. The Caller layer is not surfaced to the Caller itself (a Run Key has no read route — AD-20); `limits-changed` now names the layer it describes (`limits_layer`).

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (Design Notes: Slow verbs on a set)
  summary: A set act issues its per-Run calls concurrently, but the engine's coarse registry/supervisor locks serialize the stop ladders and drains, so a set's worst case is the sum of its windows; the CLI bounds its wait (10 s + each Run's bound, capped at 10 minutes) and reports that it stopped waiting.
  evidence: `crates/hekma-host/src/control/routes.rs` (`set_act`), `crates/hekma/src/cli/fanout.rs` (`set_wait`). Trigger: the lock-model rework (parallel ladders), or an operator report of a set stop outliving the CLI's wait.

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (Design Notes: Run → instance verb mapping)
  summary: A child Run's `stop`/`pause`/`resume`/`drain` are refused per Run (`verb-unavailable`, naming the depth) because the wire-verb cells at `announced` are unavailable; hold/release/reroute/reject do not take a Selector yet. The fan-out module is verb-agnostic for them.
  evidence: `domain/runs/verbs.rs` (`run_verb_target`), `crates/hekma/src/cli/fanout.rs`. Trigger: story 23.4 (wire hold/reject) — flip the cells and adopt the fan-out for the hold family.
  resolved: story 23-4 (`hekma hold|release|reroute|reject` take `--selector` through the fan-out: `crates/hekma/src/cli/hold.rs` `fanout::run_selector`; `run_verb_target` still refuses a child's stop/pause/resume/drain by design) 2026-12-01

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (the budget job's dry run)
  summary: A `--dry-run` of `hekma budget set` plans the re-arm and breach-at-once over the Run's OWN level (the pure `governance::rearm`), while the act evaluates the full ancestor chain; on a child Run the plan can miss a breach an ancestor's ceiling would fire, and it never applies a process action. Reported as planned, subject to the act. The opposite gap too (review round 1, L5): the dry run reports what WOULD fire from the pure rule even for an instance no engine supervises here, where the act only re-arms and the lowering waits for the supervising engine — "subject to act" in the docs covers it.
  evidence: `domain/runs/limits.rs` (`plan_limits`, `LimitsPlan::dry_outcome`). Trigger: an operator report of a dry run that under-reported a breach, or the ancestor-chain dry run a later story needs.

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (Design Notes: the config-write trigger)
  summary: The config-write re-arm runs on every `budget.*`/`cost.rate.*` write, so a `budget.breach_action` change re-fires an already-latched breach under the new action at the write (the latch is keyed by action) instead of at the next usage event, and it re-resolves only the instance's process-owning Run — a child priced at a stored instance-sourced Rate stays one read behind until its next re-resolution (the 21-3 round-4 item 6, unchanged).
  evidence: `domain/registry_limits.rs` (`rearm_after_config_write`), `domain/supervisor/runs.rs` (`sync_run_policy`). Trigger: an operator report of a surprising breach event at a config write, or the child re-resolution 21-3's item 6 names.

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (the 21-3 round-4 follow-ups whose trigger named this story)
  summary: 21-6 promoted the re-arm unchanged and reviewed the seven multi-engine edges 21-3's round 4 left (a stale cached ceiling latching again after a foreign raise, the self-stamped fingerprint, the relaunch re-apply's `unwrap_or_default`, the reload re-check's lift-before-evaluate window and silent read-error skip, the fingerprint's second resolution and separators, the child's stored Rate, `block` acting as `warn` under a degraded cache): none is in the budget job's path (it reads the store inside its writer job, not the cache), so they keep their first-multi-engine-deployment trigger. One sibling 21-6 adds: a budget-job or config-write raise committed by an engine that does NOT supervise the agent unlatches the rows, but the supervising engine's fence only re-checks on a policy-table reload, so its `block` reason stays up (fail closed) until that engine's next reload or the Run ends — the CLI never hits it (every write goes to the supervising Service Host). The new 21-6 supervisor tests stop their agents with a kill-on-drop guard; the 21-3 tests' 10-minute `fake_agent` leak on a failed assertion is unchanged.
  evidence: `domain/supervisor/usage.rs`, `domain/registry_policy.rs`, `domain/supervisor/tests.rs` (`KillOnDrop`). Trigger: the first multi-engine deployment (embedder plus host), or any report of a latch that never re-fires.

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (I/O Impact Matrix)
  summary: No semver baseline move and no version bump for 21-6: the new `RunEventKind`, `RunError`, `Case` and `CoverTag` variants and the new `RunLimits`/`RunEvent` fields are breaking additions within the unreleased 0.12.0 (the cycle rule), announced in the Unreleased banners.
  evidence: CHANGELOG.md + docs/RELEASE_NOTES.md Unreleased banners. Trigger: none.

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (independent review round 1, L2 — a product question for the owner)
  summary: For the Caller authority rule, a Breach Action's tightness is the Policy tie order (warn < pause < stop < block), so a Caller may change its Run's `stop` to `block` as a "tightening". `block` is cooperative — it fences the model calls at the Metering Proxy, and an agent that calls its provider directly is not fenced — so the workload itself could trade a process kill for a fence it can bypass. Latent: no surface issues a Caller credential yet (every route is the Operator). Whether `block` and `stop`/`pause` are comparable for authority, or need an order of their own, is the owner's call.
  evidence: `domain/runs/policy.rs` (`action_tightness`), `domain/runs/limits.rs` (`caller_loosens`, the authority check in `plan_limits`). Trigger: stories 22.x (the first Caller credential class) — decide the authority order before a Caller can set an action.
  interim: story 22-1 (2026-11-12) made it reachable and took the conservative reading until the owner rules — a Caller's `block` never replaces `pause` or `stop` (refused `raise-forbidden` at write, and ignored by the resolver: `policy::caller_action_tightens`; governance case `policy-caller-block-never-replaces-stop`). `block` over `warn` is still a Caller tightening. Re-pointed trigger: the owner's ruling on the authority order (Islam).

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (independent review round 1, L4 — inherited from 21-3)
  summary: The budget job and the config-write re-arm resolve through `policy::resolve` over `store.policies()` directly, not through the registry's cached set and its fail-closed tail (`finish_resolution`: a degraded cache or a missing `default` row tightens the action to `pause`). In that degraded state the budget job can fire a breach at once under the looser resolved action (`warn`) and the next usage event fire the same crossing again under `pause`: two breach records for one crossing, and the budget job reporting a looser action than enforcement uses. Only reachable with the default Policy row missing or the policy read failing; 21-3's `resolve_run` (the config-write path before this story) has the same shape.
  evidence: `domain/runs/limits.rs` (`resolve_with`), `domain/registry_limits.rs` (`rearm_after_config_write`), `domain/registry_policy.rs` (`finish_resolution`). Trigger: a degraded-state report of a doubled breach, or the next change to the resolution paths — route the budget and config-write jobs through the same fail-closed tail.

- source_spec: `spec-21-6-selectors-and-hekma-budget.md` (independent review round 2 — READY with follow-ups)
  summary: Seven lows from the second review pass, six latent until a Caller credential exists: N1 the resolver compares a Caller action with the pre-depth-fallback action while the authority check uses the post-fallback one (a Caller `pause` over a fallen-back Policy `block` commits and has no effect); N2 a Caller tightening an unpriced Policy dollar cap clears `unpriced-model`; N3 the `limits-changed` event and the snapshot don't name the Caller layer; N4 a child-open write's action row is re-attributed to the next writer; N5 a Caller cannot clear its own dormant row; N6 the `run-<d>-<d>` agent-name fix is not carried to `budget` and `label`; N7 no governance vector covers the Caller layer. Nits: `budget show` fails a page when a listed Run disappears mid-read; a committed verb's failed Fleet read-back is dropped silently.
  evidence: the review report (orchestrator scratchpad, adversarial-review-2.md); `domain/runs/policy.rs` (the Caller layer), `domain/runs/limits.rs` (the authority check), `domain/runs/ops.rs`, `crates/hekma/src/cli/`. Trigger: story 22.1 (handed to its build, which issues the first Caller credential).
  resolved: story 22-1 (2026-11-12, ktesio/22-1-run-keys) — N1-N7 folded in with a mutation-checked test each (`registry_limits_tests.rs` `n1_`…`n5_`, `fanout_cli.rs` `an_agent_named_like_a_legacy_run_id_is_still_the_agent`, the six `policy-caller-*` governance cases); the Operator clear now reaches the Caller layer; L2 taken conservatively (see the L2 entry above).

- source_spec: `spec-22-1-run-keys.md` (Deferrals: the shared proxy's halves of R1.6/R1.8/R1.12)
  summary: Nothing on the wire reads a Run Key in this story (today's per-instance listener attributes by socket). The shared Metering Proxy must look a presented key up by hash in the snapshot's key index (`RunSnapshot.keys`, already published), refuse the next call after a revocation while calls already forwarded complete, answer an unknown or revoked key with a typed body that echoes nothing, and refuse a token in a URL (the listener already does — the proxy must keep it). `KeyEntry.process_owner`/`launch_generation` carry what P5's loopback rule needs there.
  evidence: `domain/runs/snapshot.rs` (`KeyEntry`, `RunSnapshot::key`), `metering/listener.rs` (`credential_in_url_response`, the `x-hekma-run-key` strip). Trigger: story 23.1 (the shared proxy and `X-Hekma-Run-Key` identification).
  resolved: story 23-1 (`metering/proxy/identify.rs` looks a presented key up by hash in `snapshot.keys`, answers a revoked key `KeyVerdict::Revoked` from the recently-revoked set and unknown otherwise, and refuses a credential in the URL with `Refusal::CredentialInUrl`) 2026-12-01

- source_spec: `spec-22-1-run-keys.md` (Deferrals: R1.7 held calls)
  summary: A call held at the proxy whose Run Key is revoked before release must be rejected at release with the typed revoked-credential response, never forwarded. No call can be held yet.
  evidence: `domain/runs/keys.rs` (revocation commits and publishes before ack; a held-call path will need to re-read the key index at release). Trigger: story 23.4 (wire hold/release).
  resolved: story 23-4 (`metering/proxy/forward.rs` re-validates a released held call against the CURRENT snapshot: a revoked key answers `WireError::CredentialRevoked` and is never forwarded, R1.7) 2026-12-01

- source_spec: `spec-22-1-run-keys.md` (Design Notes: the supervised launch; Ask First 11)
  summary: The pre-record window: a supervised launch's Run Key is minted before spawn but committed with the launch record (after the ~300 ms startup survival window), so a request presenting it in that window is refused as unknown (fail closed; documented in docs/run-keys.md). An engine crash between spawn and commit leaves a key nobody ever honours.
  evidence: `domain/supervisor/spawn.rs` (mint at 2b-run-key; commit in `write_spawn_record_new_launch`). Trigger: story 24.1 (the Shim commits the spawn record before launch, AD-23), which removes the window; R1.17 (Shim secret custody) lands there too.

- source_spec: `spec-22-1-run-keys.md` (Deferrals: announce credentials)
  summary: `hk_ann_` announce credentials have their format, class, store CHECK value, key-index slot and authority-matrix row (Heartbeat, OtlpIntake — no route yet), but nothing issues one: there is no endpoint binding to scope one to, and no announce endpoint or heartbeat route.
  evidence: `domain/credential.rs` (`TokenClass::Announce`), `crates/hekma-host/src/control/auth.rs` (the matrix). Trigger: story 23.1 (`hekma binding`, announce-credential issuance) and story 23.2 (the announce endpoint, heartbeats and Leases).
  resolved: story 23-2 (`POST /v0/runs/announce`, `POST /v0/runs/{id}/heartbeat` and close by the creating credential; the matrix opens `Announce → Announce | Heartbeat | OtlpIntake | RunClose`) 2026-11-13
  resolved-too: story 23-3 (the OtlpIntake cell has its route, `POST /v1/metrics`) 2026-11-13

- source_spec: `spec-22-1-run-keys.md` (Design Notes: the snapshot index)
  summary: Cross-engine revocation propagation: a second engine on the same state dir (an embedder beside `hekma serve`) publishes its own snapshot, so a revocation it commits reaches the host's snapshot only on the host's next open. Harmless for the Control API — every Run Key action is a write that re-validates the key's row inside its job, and a snapshot miss falls back to one store read (`Engine::credential_state`) — but a proxy that reads only the snapshot would honour a key another engine revoked.
  evidence: `domain/runs/keys.rs` (`caller_check`), `crates/hekma-host/src/control/auth.rs` (`authorize`'s store fallback, now on the engine's lock-free credential reader). Trigger: story 23.1 (the proxy reads only the snapshot) and story 24.4 (snapshot scale and cross-process publication).
  resolved: story 23-1 (the foreign-commit reload: `domain/registry.rs` `data_version` check republishes a fresh base when another engine commits a revocation; 24-4 added `writer_data_version` so own commits do not reload) 2026-12-01

- source_spec: `spec-22-1-run-keys.md` (Deferrals: one shared token generator)
  summary: 21-6's `hkset_` set tokens are minted and hashed by the host (`ring`), while Run Keys use the engine's `credential::mint` and std-only SHA-256. Two generators for two token families; folding the set token onto the engine's generator (and its no-fallback rule) is a host-auth change.
  evidence: `crates/hekma-host/src/control/sets.rs`, `crates/hekma-engine/src/domain/credential.rs`. Trigger: the next host-auth change.

- source_spec: `spec-22-1-run-keys.md` (Design Notes: Breadth)
  summary: The Caller breadth cap counts ALL open children of the parent (`open_children`), not only those a Caller opened, so an Operator-opened child counts against a Caller's 1000; and an announce-created Run has no cap yet. Simpler and stricter; revisit with announce.
  evidence: `domain/runs/keys.rs` (`open_child_as`). Trigger: story 23.2 (announce creates Runs).
  resolved: story 23-2 (announce claims count in the per-binding cap, the per-parent cap and the new per-root cap; the all-children counting rule is kept) 2026-11-13

- source_spec: `spec-22-1-run-keys.md` (security review pass 1, L8)
  summary: The Caller breadth cap bounds one PARENT, not one key: nesting is 8 deep, so a single Run Key can create about 1000^7 Runs, each its own writer job, and every `publish_changes` clones the whole snapshot (Runs and key maps), so the cost per write grows with N. Accepted for this story (the spec's breadth rule); the fix is a per-root-key (or per-subtree) cap counted inside the open job.
  evidence: `domain/runs/keys.rs` (`open_child_as`, `MAX_CALLER_OPEN_CHILDREN`), `domain/runs/snapshot.rs` (`RunSnapshot::with` clones). Trigger: story 23.2 (announce creates Runs and revisits the breadth rule) or story 24.4 (snapshot scale), whichever lands first.
  resolved: story 23-2 (`MAX_ROOT_OPEN_DESCENDANTS` = 1,000 open Runs per root subtree, counted inside `open_child_as` and the announce job; the snapshot-clone cost stays with 24.4) 2026-11-13

- source_spec: `spec-22-1-run-keys.md` (security review pass 1, L9 remainder)
  summary: `hekma rm --force` now drops the removed instance's Runs' keys from the published key index in the same commit (fixed in the review's fix round), but the `tokens` rows themselves still go with the instance through `ON DELETE CASCADE`, so `hekma run keys` can no longer list them; the credential events in the outbox keep the history. Decide whether a removed instance's credential rows should be kept as an audit trail (and the foreign key relaxed).
  evidence: `store/tokens_sqlite.rs` (`tokens.run_id … ON DELETE CASCADE`), `domain/registry.rs` (`remove`). Trigger: story 23.1 (the proxy and its audit surface) or the first audit-export story, whichever lands first.

- source_spec: `spec-22-1-run-keys.md` (security review pass 2, L5 remainder)
  summary: The metering listener's exposed-credential queue holds 64 distinct values between two reaper drains; past that a credential seen in a URL is refused but not revoked. Fix round 3 made the drop visible (counted, and the next drain writes a diagnostic naming `hekma run revoke-keys`), but it does not revoke synchronously: the listener task holds no engine or store handle, so a revocation from it needs a new seam (a channel to the supervisor, or a resolver over the published key index that prefers values that resolve). Impact is small: the listener refuses before dialling upstream and keeps no log, so the dropped value never reached a third-party log.
  evidence: `metering/listener.rs` (`ExposedTokens`, `note_exposed`, `EXPOSED_QUEUE_MAX`), `domain/supervisor/usage.rs` (`drain_exposed_for`). Trigger: story 23.1 (the shared proxy reworks the forwarding path and owns its revocation).
  resolved: story 23-1 (obsolete: the per-instance listener and its `ExposedTokens` queue were retired in ad62a930; the shared proxy refuses a credential in the URL in `metering/proxy/identify.rs` before dialling and by design does not revoke it, `docs/metering-proxy.md`; no queue is left to overflow) 2026-12-01

- source_spec: `spec-22-1-run-keys.md` (Design Notes: Display once; secret scanning)
  summary: The `hk_run_`/`hk_ref_`/`hk_ann_` prefixes are distinctive enough for secret scanners, but they are not registered with GitHub secret scanning (a follow-up outside the code).
  evidence: `docs/run-keys.md` (The format). Trigger: the first public release carrying Run Keys.


## From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13

- source_spec: `spec-23-1-shared-metering-proxy.md` (Design Notes: Streaming, back-pressure and timeouts)
  summary: Responses through the proxy are buffered whole, so a streamed completion's first token reaches the client only when the whole response has (time to first token equals the full response time).
  evidence: `metering/proxy/forward.rs` (the `Limited` body collect before relay); docs/metering-proxy.md and docs/testing.md say so. Trigger: wire hold mid-stream (story 23.4) or a time-to-first-token report from a user.

- source_spec: `spec-23-1-shared-metering-proxy.md` (Design Notes: Hints)
  summary: A hint's `x-hekma-labels` apply only when it creates the Run; later different labels on the same hint are ignored. Caller label updates come with announce.
  evidence: `domain/runs/wire.rs` (`ensure_wire_run` takes the labels on creation only). Trigger: story 23.2 (announce and Caller label updates).
  partly-absorbed: story 23-2 (2026-11-13) — a re-announce updates the Caller labels; a bare hint with different labels is still creation-only. Re-pointed trigger: a user report that hint labels must update.

- source_spec: `spec-23-1-shared-metering-proxy.md` (Design Notes: Bind and auth posture)
  summary: The proxy binds `127.0.0.1` only; IPv6 loopback (`::1`) is not served.
  evidence: `metering/proxy/mod.rs` (the loopback check refuses any other address). Trigger: a user report that needs `::1`.

- source_spec: `spec-23-1-shared-metering-proxy.md` (Design Notes: Pricing wire Runs)
  summary: Cumulative ceilings bind an Agent Instance, which a wire Run lacks, so a Policy cumulative ceiling matching a binding's Runs is "not applicable" and never fires; only per-run ceilings and those of the Runs above apply.
  evidence: `domain/runs/policy.rs` (cumulative scope keyed by instance). Trigger: a Host asking for a binding-level all-time ceiling.

- source_spec: `spec-23-1-shared-metering-proxy.md` (Design Notes: Identification)
  summary: The recently-revoked set (Run Keys revoked in the last 24 hours, told apart from unknown ones) is bounded at 100 000 hashes, oldest out; past that an older revoked key answers "unknown".
  evidence: `domain/runs/snapshot.rs` (`RevokedSet`, `RECENTLY_REVOKED_MAX`), pinned by `the_revoked_set_keeps_at_most_its_bound_oldest_out`. Trigger: story 24.4 (snapshot scale).

- source_spec: `spec-23-1-shared-metering-proxy.md` (build: the owner's question in the ledger)
  summary: `hekma agent start --detach` still refuses an `engine-observed` agent (exit 5), though under a Service Host the proxy's sticky port means a later host serves the agent's base URL again. Lifting the refusal changes a frozen exit-code contract and the `start --help` text.
  evidence: `domain/supervisor/spawn.rs` (`DetachRefused`), `crates/hekma/tests/agent_cli.rs` (`start_detach_of_an_engine_observed_instance_is_refused_with_exit_code_5`). Trigger: the owner's ruling (decisions ledger, item 9).

- source_spec: `spec-23-1-shared-metering-proxy.md` (Deferrals: existing entries this story closes)
  summary: The earlier entries naming story 23.1, as this build leaves them.
  evidence: the spec's Deferrals list and the build's tests.
  resolved: story 23-1 (2026-11-13, ktesio/23-1-shared-proxy):
  - 21-1 instance-less dedup: a usage row on a Run with no Agent Instance must carry a call id (`store/run_store_sqlite.rs`), and proxied rows key on (run, call id).
  - 21-1 calls store: created (`<state dir>/calls/`), with rotation left to 24.4.
  - 21-2 child usage before 23.1: attributed calls commit through the pipeline job.
  - 21-3 wire enforcement through the proxy: done for `warn` and `block` (`block` at any depth with a wire path); `pause`/`stop` below supervised stay with 23.4.
  - 21-5 wire usage on the listing: the Run rollup is keyed by run id; `run show` reads it too (a bug fixed in this build).
  - 22-1's proxy halves of R1.6/R1.8/R1.12, and announce-credential issuance: done.
  - 22-1 cross-engine revocation: picked up within 1 s by the foreign-commit reload; the O(changed) refinement stays with 24.4.
  The 19-2 fenced-marker entry stays with 23.4, and the 21-9 Caller upsert's first caller with 23.2.

## From spec-19-4 (per-call records for Hosts) — build, 2026-11-13

- source_spec: `spec-19-4-per-call-records-for-hosts.md` (Design Notes: No subscription, on purpose)
  summary: No live tail of per-call records; a Host follows calls through the committed usage event (it carries the call id) and polls `view=problems` or `disposition=block` for refusals.
  evidence: `store/calls_read.rs` reads pages only; no event or SSE frame was added. Trigger: a Host asking to follow calls without polling (it also decides an insertion sequence that survives segment rotation).

- source_spec: `spec-19-4-per-call-records-for-hosts.md` (Design Notes: Deferred-work decisions)
  summary: No Selector or subtree filter over calls: `run=` lists one Run's own calls, never its children's.
  evidence: the records carry a run id but no Run chain or labels. Trigger: a Host asking for fleet-wide or parent-rollup call views (needs a label or chain join, a calls-store step).

- source_spec: `spec-19-4-per-call-records-for-hosts.md` (Design Notes: Deferred-work decisions)
  summary: Calls still in flight (`open_calls`) are not listed.
  evidence: the reader reads closed records only. Trigger: story 23.4's held-call surface.

- source_spec: `spec-19-4-per-call-records-for-hosts.md` (Ask First O1)
  summary: Reading calls is Operator-only; there is no tenant-scoped read credential.
  evidence: the calls routes sit in the Operator family (`hekma-host` auth table). Trigger: the owner's ruling on O1, or a multi-tenant Host asking for scoped reads.

- source_spec: `spec-19-4-per-call-records-for-hosts.md` (Design Notes: Deferred-work decisions)
  summary: The model text is masked on read (a credential-shaped value reads as `[redacted]`), not on write; the stored value can still hold it.
  evidence: `domain/calls.rs` `expose_model`; the writer's `record_model` checks only length and visible ASCII. Trigger: the next change to what the proxy writes (mask in `record_model` too).

- source_spec: `spec-20-1-otlp-telemetry-export.md`, re-pointed by spec-19-4
  summary: `gen_ai.client.operation_duration` still has no producer: the OTLP exporter reads the event bus, and per-call records are not events.
  evidence: the per-call timings now exist in the calls store (`latency_us`, `upstream_us`). Trigger: a Host or Operator asking for latency histograms in OTLP (the producer is then a calls-store read in the exporter or a per-call event).

- source_spec: `spec-19-4-per-call-records-for-hosts.md` (build)
  summary: `perf-budgets --calls-seed` runs standalone with absolute gates (like `--proxy`), not as a block of the default report with the baseline ratchet.
  evidence: `examples/perf-budgets.rs`; the canonical baseline carries no calls metric. Trigger: a regression the absolute gate misses, or the next baseline re-seed (fold the four p99 figures into the ratchet then).

## From spec-22-2 (key custody, a preview) — build, 2026-11-13

- source_spec: `spec-22-2-key-custody.md` (Ask First O1; the security review's §11 gate)
  summary: Custody ships as "preview — not yet supported"; the docs may call it supported only when P1, P4 and P7 are ruled and carried in the spine (with P8's sentence) and both stories' criteria pass in CI.
  evidence: `docs/run-keys.md` (Key custody section and banner), `docs/metering-proxy.md`, the CHANGELOG and RELEASE_NOTES banners. Trigger: Islam's rulings, recorded in the spine.

- source_spec: `spec-22-2-key-custody.md` (Design Notes: the strip/insert set and response redaction)
  summary: Response redaction scans the buffered response; it moves to a sliding window when incremental relay ships.
  evidence: `metering/proxy/forward.rs` `redact_response` over the whole buffered body; the proxy asks for `accept-encoding: identity` under custody so the bytes are readable. Trigger: incremental streaming relay.

- source_spec: `spec-22-2-key-custody.md` (Ask First O10)
  summary: Host memory hardening is Linux-only (non-dumpable, `RLIMIT_CORE` 0); macOS and Windows are documented, not set.
  evidence: `backends/unix` `harden_host_memory` under `target_os = "linux"`; the hosting docs' per-OS table. Trigger: a macOS or Windows host deployment that needs it (`PT_DENY_ATTACH` and the WER exclusion are the candidates).

- source_spec: `spec-22-2-key-custody.md` (Ask First O10)
  summary: The `secret_revealed` event is recorded by `hekma agent config get --reveal` (through `Engine::note_secret_revealed`); an embedding application that calls `reveal_secrets` directly records nothing unless it calls `note_secret_revealed` first.
  evidence: `engine.rs` `reveal_secrets` is a read-only path (it runs on a read-only engine, which cannot write the event); the embedding docs name the call. Trigger: a Host that reveals keys through the facade.

- source_spec: `spec-22-2-key-custody.md` (Design Notes: the engine-observed refusal)
  summary: An `engine-observed` agent whose provider key Hekma does not hold is refused at start (AD-22, FR-19); one whose upstream is a local `http` gateway must opt out of custody (`provider.custody = "off"`), because a custodied key goes only over `https`.
  evidence: `domain/supervisor/spawn.rs` `custody_start`; 40 existing tests now hold a key with custody off. Trigger: Islam's answer to ledger item 29 (keep, narrow, or a grace release).

## From spec-22-3 (Scent-Check Modes) — build, 2026-11-13

- source_spec: `spec-22-3-scent-check-modes.md` (Ask First O7)
  summary: No OTLP counter for unscented calls yet; the count surfaces through the `unscented` Anomaly, the proxy's counters and its once-a-minute note.
  evidence: `metering/proxy/forward.rs` `unscented_served` / `unscented_refused`. Trigger: `otlp-metrics v2` (24-5). **RESOLVED 2026-11-14 by 24-5 (`otlp-metrics v2`).**
  resolved: story 24-5 (`hekma.calls.unscented` with `outcome` served/refused, `crates/hekma-host/src/otlp/v2.rs`) 2026-12-01

- source_spec: `spec-22-3-scent-check-modes.md` (Design Notes: what 22-3 does not do)
  summary: Per-call records do not carry a `scented` field, and the Host read surface cannot filter unscented calls (only `disposition=enforce` refusals).
  evidence: `domain/calls.rs` (no column); the unscented flag rides only to the close job. Trigger: a Host asking to list unscented served calls (a calls-store field).

- source_spec: `spec-22-3-scent-check-modes.md` (the I/O matrix's reserved rows)
  summary: Credentialed and uncredentialed announce, and proxy-access-only calls, have no Scent-Check rows yet.
  evidence: the matrix's reserved row. Trigger: 23.2 (announce) and 22.5 (proxy-access acceptance).
  partly-absorbed: story 23-2 (2026-11-13) — the announce rows are filled: an announcing call is served under every mode (`enforce` included) and its Run takes `unscented` under `shadow` (`metering/proxy/forward.rs`). Proxy-access-only calls stay with 22.5.
  resolved: story 22-5 (the proxy-access-only row: a `hk_pxy_` call carries no `token_id`, so `metering/proxy/forward.rs`'s unscented arm applies to it under `shadow` and `enforce`; `identify.rs` tests pin that a proxy-access call is unscented; the announce rows were filled by 23-2) 2026-12-01

## From spec-23-2 (announce and Leases) — build, 2026-11-13

- source_spec: `spec-23-2-self-announce-run-identities-and-leases.md` (Ask First O4)
  summary: The CrewAI and LangGraph helpers are not built; `docs/announce.md` carries the framework-agnostic recipe (the announce header, then the Run Key).
  evidence: `docs/announce.md`. Trigger: the follow-up story that ships the helpers with CI lanes against real flows (the house rule gates "supported" on real-flow validation).

- source_spec: `spec-23-2-self-announce-run-identities-and-leases.md` (Design Notes: one identity across channels)
  summary: A Host-opened child's external id lives in the `host` namespace (21-2), which does not unify with `run:<parent>` beneath the same parent, so a Host-opened child and a header announce of the same id beneath its parent are two Runs.
  evidence: `domain/runs/keys.rs` (`open_child_as` binds `host`/`caller:<run>`), `domain/runs/announce.rs` (`AnnounceClaim::key`). Trigger: a Host that opens children and lets them announce.

- source_spec: `spec-23-2-self-announce-run-identities-and-leases.md` (Ask First 3)
  summary: The Lease and the windows are host settings (`MeteringProxyOptions.leases`), not Policy limits; there is no per-Policy or per-Run window.
  evidence: `domain/runs/lease.rs` (`LeaseOptions`). Trigger: an FR for a Policy-scoped window.

- source_spec: `spec-23-2-self-announce-run-identities-and-leases.md` (Design Notes: the OTel channel)
  summary: The OpenTelemetry announce channel is not built; the announce job's claim shape (`AnnounceClaim`) is what it will send.
  evidence: `domain/runs/announce.rs`. Trigger: story 23.3.
  resolved: story 23-3 (inbound OTLP announces through the same job: `domain/runs/telemetry.rs` calls `announce` with an `AnnounceClaim`) 2026-12-01

- source_spec: `spec-23-2-self-announce-run-identities-and-leases.md` (Design Notes: the header channel)
  summary: A header announce whose pair cannot be minted (the OS random source failed) still claims the identity and creates the Run, with no credentials; the call is served, and the client has no key to present.
  evidence: `metering/proxy/forward.rs` (`claim_announce`). Trigger: a report of an RNG failure on a host.


## From spec-23-3 (inbound OTLP and observed Runs) — build, 2026-11-13

- source_spec: `spec-23-3-inbound-otlp-and-observed-runs.md` (Design Notes: what 23-3 does not do)
  summary: The receiver reads OTLP/HTTP+JSON only; protobuf and gRPC answer `415` naming the Collector translation (docs/telemetry.md carries the recipe).
  evidence: `crates/hekma-host/src/otlp/intake.rs` (`is_json`). Trigger: a named client or SDK that cannot post OTLP/HTTP+JSON through a Collector.

- source_spec: `spec-23-3-inbound-otlp-and-observed-runs.md` (Design Notes: deferrals)
  summary: No per-binding switch for the intake; the announce credential is the switch (no credential, no intake).
  evidence: `crates/hekma-host/src/control/auth.rs` (the OtlpIntake cell). Trigger: an Operator asks for one.

- source_spec: `spec-23-3-inbound-otlp-and-observed-runs.md` (Design Notes: deferrals)
  summary: Each identity in a batch is its own writer job; multiple posts are not batched into one job.
  evidence: `crates/hekma-host/src/otlp/intake.rs` (`metrics_intake`), `domain/runs/telemetry.rs` (`ingest`). Trigger: a measured writer-load report at Run scale.

- source_spec: `spec-23-3-inbound-otlp-and-observed-runs.md` (Design Notes: no new exported counter)
  summary: The intake's skips, bound-key labels and re-bases are host diagnostics and `partialSuccess` only; no exported OTLP counter yet.
  evidence: `crates/hekma-host/src/control/auth.rs` (`AuthDiagnostics::intake`). Trigger: `otlp-metrics v2` (24-5). **RESOLVED 2026-11-14 by 24-5 (`otlp-metrics v2`).**
  resolved-in-part by story 24-5 (2026-12-01): the intake's skips export as `hekma.telemetry.received{outcome=skipped}` (`otlp/v2.rs`); bound-key labels and counter re-bases remain host diagnostics only (`AuthDiagnostics::intake`). Trigger: a request to export those two.

- source_spec: `spec-23-3-inbound-otlp-and-observed-runs.md` (Design Notes: one job, and the diff is the idempotence)
  summary: The counter is per (Run, token type), summed over the batch's points; a client that reports several series per token type (one per model, say) must send all of them in every batch, as cumulative exporters do, or the sum goes down and re-bases. A batch with points for several models prices unpriced unless the Run's Policy sets a flat Rate.
  evidence: `domain/runs/telemetry.rs` (`ingest`). Trigger: a client that sends partial series, or a request for per-model pricing of telemetry.

## From spec-23-4 (wire hold, release, reroute and reject) — build, 2026-11-14

- source_spec: `spec-23-4-wire-hold-release-reroute-reject.md` (Tasks: hold.rs; AC: hold-full)
  summary: The `hold-full` and `held-dropped` Anomalies are not raised; a full queue is a typed 503 and a counted refusal, and a dropped held call names its cause on the Run's `last_hold_end` and in its record.
  evidence: `metering/proxy/forward.rs` (the hold block). Trigger: the next proxy story, or an Operator report that a full queue went unnoticed.

- source_spec: `spec-23-4-wire-hold-release-reroute-reject.md` (Design Notes: what the proxy can see when a held call ends)
  summary: A held call's end is recorded as `disconnect` for any dropped connection (an orderly close and a reset are not told apart, so `client-timeout` is never written); `process-exit` (the owning process exiting with calls parked) and `crash` (a hard kill, closed at the next open) are not written as hold ends — the crash closure records outcome `crash` with no `hold_end`.
  evidence: `metering/proxy/forward.rs` (`CloseGuard`), `store/calls_sqlite.rs` (the crash closure). Trigger: Handoff Mode (24-2), which reworks the connection seam.

- source_spec: `spec-23-4-wire-hold-release-reroute-reject.md` (Tasks: the FR-7 dispatch)
  summary: A supervised Run whose adapter declares pause `unsupported` still fails fast on `pause`; the wire-hold fallback (qualified, never native) and the matching Breach Action path are not built. `hekma hold` on such a Run works as the explicit wire hold.
  evidence: `domain/supervisor` (unchanged). Trigger: the follow-up FR-7 amendment story.

- source_spec: `spec-23-4-wire-hold-release-reroute-reject.md` (Tasks: the held-byte budget)
  summary: A held call is parked before its body is read, so held calls cost connections, not buffered bytes; the `max_held_bytes` budget is not needed and not built. The per-Run cap bounds held connections.
  evidence: `metering/proxy/forward.rs`. Trigger: none (recorded for the spec's change log).

- source_spec: `spec-23-4-wire-hold-release-reroute-reject.md` (Tasks: drain on a wire Run)
  summary: `drain` on a wire Run rejects and closes at once; it does not hold, wait out a bounded drain, then reject.
  evidence: `crates/hekma-host/src/control/routes.rs` (`act_one`). Trigger: a request for a bounded wire drain.

- source_spec: `spec-23-4-wire-hold-release-reroute-reject.md` (Design Notes: a breach pause)
  summary: A breach latched under `pause` holds a wire Run's calls but does not flip its status to `held` (a verb hold does); 23-2's sweeper may mark such a Run `silent` while its calls are parked.
  evidence: `domain/runs/snapshot.rs` (`Disposition::of_latches`), `domain/runs/lease.rs`. Trigger: an Operator report of a breach-held Run shown silent.

- source_spec: `spec-23-4-wire-hold-release-reroute-reject.md` (Tasks: the disposition event)
  summary: The disposition event is a Run event (`disposition-changed`, the cause naming the reason and actor), not a separate `EngineEvent::Disposition` family; no wake notification from the writer — parked calls re-read the snapshot every 250 ms.
  evidence: `domain/runs/mod.rs` (`RunEventKind::DispositionChanged`), `metering/proxy/hold.rs` (`RECHECK`). Trigger: a consumer needing the held count on the event.


## From spec-21-8 (gateway complement — identity headers and recipes) — build, 2026-11-14

- source_spec: `spec-21-8-gateway-complement.md` (Tasks 7, Ask First O4: the recipes)
  summary: The LiteLLM and Portkey recipes in `docs/gateways.md` are examples: Hekma's half is tested against the OpenAI-compatible fake upstream, but neither gateway runs in CI (no network), and every gateway-side fact (base URL form, port, key header, whether it reads custom headers for attribution) is marked "to verify against the gateway's docs".
  evidence: `docs/gateways.md`, the docs probe in `scripts/test_automation.py`. Trigger: a recorded manual pass against a real gateway (the `docs/agents.md` validation pattern), which promotes a recipe to validated.

- source_spec: `spec-21-8-gateway-complement.md` (Ask First O2: labels all or by allow-list)
  summary: Every label of the Run, bound and Caller, rides `x-hekma-labels`; an Operator allow-list of label keys is not built (the recommended option).
  evidence: `metering/proxy/forward.rs`, `wire::labels_header_value`. Trigger: Islam ruling O2 (b), or an Operator asking to keep a Caller label off the wire while the headers stay on.

- source_spec: `spec-21-8-gateway-complement.md` (Tasks 6: the CLI)
  summary: `hekma binding create` takes no `--identity-headers`; a binding's own setting is set with `binding set` (the create body accepts `identity_headers` on the Control API). `hekma proxy show` learns `forced_by_flag` only from a running host, asked with a bounded call and never started; without one it reports the stored setting.
  evidence: `crates/hekma/src/cli/{binding,proxy}.rs`. Trigger: an Operator asking to create and set in one command.

## From spec-22-5 (the authenticated proxy beyond loopback) — build, 2026-11-14

- source_spec: `spec-22-5-authenticated-proxy-beyond-loopback.md` (Deferrals)
  summary: A `::1` bind of the proxy stays deferred (23-1's entry); the classification lands (a `::1` peer is loopback, `::` and `0.0.0.0` never are). Certificate provisioning and in-process rotation, mutual TLS, and the proxy-access OTLP counter are not built.
  evidence: `metering/proxy/mod.rs` (`peer_is_loopback`), `docs/metering-proxy.md` (What is still planned). Trigger: an Operator asking for rotation or mTLS; 24-5 for the counter.

- source_spec: `spec-22-5-authenticated-proxy-beyond-loopback.md` (Verification: the TLS floor and real remote peers)
  summary: The TLS 1.2 floor comes from rustls's safe defaults and is not tested with a TLS 1.1 client (rustls has none). The remote-peer legs run over 127.0.0.1 through the `peers_as_remote` test seam; the leg with a real routable peer skips on a host that drops connections to its own address (the build machine does) and runs where the runner reaches itself.
  evidence: `crates/hekma-engine/tests/beyond_loopback_proxy.rs`. Trigger: a CI lane with a second network namespace, or a TLS 1.1 client fixture.

- source_spec: `spec-22-5-authenticated-proxy-beyond-loopback.md` (Tasks 5: the body bound, and the no-leak sweep)
  summary: An unauthenticated remote call is answered without reading its body and its connection closes (`connection: close`); the spec's sentinel no-leak sweep across a `kill -9` and restart is covered by the reopen leg (revoked across a reopen) and the strip assertion, not by a byte scan of the state directory.
  evidence: `metering/proxy/forward.rs`, the end-to-end test. Trigger: the independent security review.

## From spec-24-5 (`otlp-metrics v2`) — build, 2026-11-14

- source_spec: `spec-24-5-otlp-metrics-v2.md` (Tasks: the bypass feed)
  summary: `hekma.bypass.detected` is not emitted: bypass detection (22-4) is not built yet (24-5 was built before 24-1 and 22-4). The family, its `hekma.provider.host` attribute and its exemplars join when 22-4 lands.
  evidence: `crates/hekma-host/src/otlp/v2.rs` (module docs). Trigger: 22-4's build.
  **Resolved 2026-11-14 by the 22-4 build:** `hekma.bypass.detected` is emitted (by `hekma.provider.host`, depth and allow-listed labels, the Run as exemplar), counting the `bypass` Anomaly only.
  resolved: story 22-4 (`hekma.bypass.detected` is emitted by `hekma.provider.host`, `crates/hekma-host/src/otlp/v2.rs`) 2026-12-01

- source_spec: `spec-24-5-otlp-metrics-v2.md` (Records: 23-4's counters)
  summary: Held calls and wire dispositions have no OTLP counter; 23-4 excluded them without promising a shape here.
  evidence: `crates/hekma-host/src/otlp/v2.rs`. Trigger: an Operator asking for held-call telemetry.

- source_spec: `spec-24-5-otlp-metrics-v2.md` (Records: the v1 removal)
  summary: `otlp-metrics v1` stays selectable (`--otlp-exposition v1`), deprecated; removal waits for a major release.
  evidence: `docs/telemetry.md` (The deprecated exposition). Trigger: the major release that removes it.

- source_spec: `spec-24-5-otlp-metrics-v2.md` (Design: run-keyed Anomaly tracking)
  summary: `hekma.run.anomalies` counts a flag once when a Run gains it; the exporter keeps each open Run's current flags and forgets a Run when it ends, so memory grows with the number of open Runs it has seen. (Until 2026-12-01 it kept only Runs that carried a flag, so a Run's first event after a restart counted every flag it already had; the exporter now remembers flagless Runs too, so that first event can seed without counting.)
  evidence: `crates/hekma-host/src/otlp/v2.rs` (`run_anomalies`). Trigger: the Run-scale benchmark (24-4) measuring exporter memory.

## From spec-24-1 (one Shim per supervised process) — phase 1 build, 2026-11-14

- source_spec: `spec-24-1-one-shim-per-supervised-process.md` (Phase 2 leftovers)
  summary: Phase 2 wired the Shim in on Unix, opt-in (`ProcHandle`, Shim columns in schema 27, adoption by reconnect). Still to build:
    - record-before-launch;
    - the claim rename;
    - `EngineEvent::Shim`;
    - the Shim's own hardening (subreaper, non-dumpable);
    - a `shim` command in `hekma-host`;
    - turning the Shim on by default once O3 is ruled.
  evidence: `crates/hekma-engine/src/domain/supervisor/proc.rs`. Trigger: Islam's O3 ruling (ledger question 32).

- source_spec: `spec-24-1-one-shim-per-supervised-process.md` (Phase 2: the Windows transport)
  summary: `backends::shim_listen`/`shim_connect` return `Unsupported` on Windows; the named pipe with an owner-only DACL lands with the wiring.
  evidence: `crates/hekma-engine/src/backends/mod.rs`. Trigger: phase 2.

- source_spec: `spec-24-1-one-shim-per-supervised-process.md` (Phase 2: ACP stdio across a restart)
  summary: shim-rpc v1 has `write_stdin` but no `subscribe_stdout` push frames yet, so an ACP session's stdout cannot ride a Shim.
  evidence: `crates/hekma-engine/src/shim/proto.rs`. Trigger: phase 2 (the ACP backend moving onto the Shim).

## From spec-24-4 (scale substrate) — phase 1 build, 2026-11-14

- source_spec: `spec-24-4-scale-substrate-and-the-run-scale-benchmark.md` (Phase 3 leftovers)
  summary: The listing's selector arms still build the match set twice, listing reads still assemble under the registry mutex (no reader pool), and the ladder does not compose the proxy scenario (`run_scale_proxy_p99_le_10ms`). The ladder, the covering count index and the two scale fixes it found landed in phase 3.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`listing_arms`), `crates/hekma-engine/src/domain/registry.rs` (`list_runs`). Trigger: phase 4, with AD-18 Steps 0–4.

- source_spec: `spec-24-4-scale-substrate-and-the-run-scale-benchmark.md` (Phase 4)
  summary: AD-18 Steps 2–4 (named scopes with the debt ratchet, the `StoreGate` splits, `SupervisorShared`/`InstanceState`) and Step 1's full 25-instance adversarial fixture are not built yet. Step 0 landed in phase 4a. Step 1's `TimedMutex` and the tightened 6 s isolation bound landed in phase 4b, where the instrument showed a stuck send holding both engine locks for its whole bound.
  evidence: `crates/hekma-engine/src/engine.rs` (bare `.lock()` sites). Trigger: phase 4 of the story.
  resolved-in-part by story 24-4 (2026-12-01): #451 built Step 2 (named lock scopes and the `check_ad17_debt.py` ratchet, debt paid to zero), the store gate as a closure (`RegistryCell::gate`), the `remove` split off the registry lock, `SupervisorShared`, and the first half of Step 4b (`InstanceState`). Step 3's other single-file splits (`set_config`, `register_with_adapter`, `effective_config`, `resolve_secrets`, the snapshot write) were not taken by the plan's abort rule: they wait on a per-instance lock (Step 5). Remaining: the Step 4b receiver change (`(&SupervisorShared, &RegistryGuard, &mut InstanceState)` instead of `&mut self`), Step 5, and Step 1's full 25-instance adversarial fixture. Trigger: the next AD-18 slice.

- source_spec: `spec-24-4-scale-substrate-and-the-run-scale-benchmark.md` (O2: usage events at compaction)
  summary: Compaction keeps a Run's `usage_events` rows until O2 is ruled; deleting them would also change what the event resync replays for an instance.
  evidence: `crates/hekma-engine/src/store/retention_sqlite.rs` (`compact_one`). Trigger: Islam's O2 ruling.

- source_spec: `spec-24-4-scale-substrate-and-the-run-scale-benchmark.md` (the compacted read over the API)
  summary: `GET /v0/runs/{id}` answers 404 for a compacted Run; only `hekma run show` and `Engine::compacted_run` read the summary.
  evidence: `crates/hekma-host/src/control/routes.rs`. Trigger: a Host asking for compacted Runs over the API.

- source_spec: `spec-24-4-scale-substrate-and-the-run-scale-benchmark.md` (Design: new deferrals)
  summary: Outbox and export retention at Run scale; a calls-file size cap (with names that sort after the day's first file); `ANALYZE`, which the engine never runs.
  evidence: the spec's Design Notes. Trigger: a Host report of outbox growth or of a daily calls file above a stated size; the Run-scale ladder showing a planner miss.

## From spec-19-5 (reconciliation ingestion) — build, 2026-11-14

- source_spec: `spec-19-5-reconciliation-ingestion.md` (Telemetry)
  summary: The OTLP exporter does not yet emit a reconciled figure as a new `estimate_state="reconciled"` point; the `reconciled` Run event it would read from exists.
  evidence: `crates/hekma-host/src/otlp/v2.rs`. Trigger: a Host asking for reconciled figures in its dashboards.

- source_spec: `spec-19-5-reconciliation-ingestion.md` (Authority)
  summary: The Control API cannot tell a Host from the Operator (one bearer class), so API submissions record `operator`.
  evidence: `crates/hekma-host/src/control/routes.rs` (`run_reconcile`). Trigger: a separate Host credential class (AD-20).

## From spec-22-4 (bypass detection in the Shim) — build, 2026-11-14

- source_spec: `spec-22-4-bypass-detection-in-the-shim.md` (T3: Windows)
  summary: No Windows enumerator: Shims run on Unix only (24-1 phase 2), so Windows Runs stay `unreported`. The Job-list plus `GetExtendedTcpTable` enumerator lands with the Windows Shim.
  evidence: `crates/hekma-engine/src/backends/mod.rs` (`tree_remote_addrs`). Trigger: the Windows Shim (24-1's named-pipe phase).

- source_spec: `spec-22-4-bypass-detection-in-the-shim.md` (Verification: the cost gate)
  summary: No `perf-budgets --bypass` scenario: the per-poll cost (≤ 5 ms at ≤ 64 tree processes) is not measured in CI.
  evidence: `crates/hekma-engine/src/backends/unix/bypass.rs`. Trigger: a Host report of Shim CPU use, or the next perf-budgets pass.

- source_spec: `spec-22-4-bypass-detection-in-the-shim.md` (T1: resolution failures)
  summary: A failed provider-host resolution keeps the last good addresses silently; the spec's one rate-limited diagnostic is not emitted. A host never resolved is listed with no addresses and never matches.
  evidence: `crates/hekma-engine/src/domain/bypass.rs` (`HostResolver`). Trigger: an Operator unable to tell why a host is never reported.

- source_spec: `spec-22-4-bypass-detection-in-the-shim.md` (T5: the `no-shim` state)
  summary: A Run launched directly (no Shim) stays `unreported` rather than storing `unavailable (no-shim)`.
  evidence: `crates/hekma-engine/src/domain/supervisor/mod.rs` (`record_bypass_reports`). Trigger: Handoff Mode making the Shim the default, when a direct launch becomes the exception worth naming.

## From spec-24-2 (Handoff Mode and in-place upgrades) — build, 2026-11-14

- source_spec: `spec-24-2-handoff-mode-and-in-place-upgrades.md` (T5: rollback after the offer)
  summary: Once the predecessor has sent its socket and lock, a successor failure is not rolled back. The predecessor exits non-zero, and the next `hekma` command starts a host that reconnects to the Shims. The metering proxy is unserved until then.
  evidence: `crates/hekma-host/src/lib.rs` (`hand_over`). Trigger: a successor failure seen in the field, or the crash-recovery story (24-3).

- source_spec: `spec-24-2-handoff-mode-and-in-place-upgrades.md` (T6: service-manager checks)
  summary: No `KillMode` (systemd) or job breakaway (Windows) check, and no `handoff_check` on `control.json` or a `GET /v0/host`. A manager that kills the whole cgroup takes the Shims down with the host.
  **Partly resolved 2026-11-14 (phase 3):** the systemd `KillMode` check and `GET /v0/host` are built. Still open: Windows job breakaway, launchd, and `control.json` carrying the check.
  evidence: `crates/hekma-host/src/lib.rs`. Trigger: the next 24-2 phase, before the default flip.
  resolved-in-part by story 24-2 (2026-12-01): the systemd `KillMode` check, the launchd `AbandonProcessGroup` check and the container PID 1 check run at start and `GET /v0/host` reads them (`crates/hekma-host/src/service_manager.rs`); Windows job breakaway, supervisord and `control.json` carrying the check remain. Trigger: the Windows Shim or a request for the `control.json` field.

- source_spec: `spec-24-2-handoff-mode-and-in-place-upgrades.md` (T7: the hand-over report and events)
  summary: No `EngineEvent::Handoff` family and no per-Run report of processes lost across the hand-over. The predecessor and successor note the released and reconnected counts instead.
  evidence: `crates/hekma-host/src/lib.rs`. Trigger: the next 24-2 phase.

- source_spec: `spec-24-2-handoff-mode-and-in-place-upgrades.md` (T8, T9, T10, T11)
  summary: Not built yet:
    - a test that a held call retried across the upgrade is held again on the successor;
    - `hekma self-update` triggering the upgrade;
    - direct-held agents released rather than stopped (O7);
    - Windows (`WSADuplicateSocket` and the lock gap);
    - the default flip.
  evidence: the spec's phase logs. Trigger: the next 24-2 phases, in that order.
  resolved-in-part by story 24-2 (2026-12-01): `hekma self-update` triggers the in-place upgrade (`crates/hekma/src/cli/self_update.rs` calls `serve::upgrade`); the held-call retry test, direct-held agents released rather than stopped, Windows and the default flip remain. Trigger: the next Handoff Mode story.

## From spec-24-3 (crash recovery and registry completeness) — build, 2026-11-14

- source_spec: `spec-24-3-crash-recovery-and-registry-completeness.md` (T3: the completeness reconcile)
  summary: Not built yet:
    - ~~the mid-probe-wait `starting`-row arm~~ (built in phase 3);
    - the `Recovery` summary event;
    - the estate-wide R1–R8 invariant check (open calls closed once, holds, Leases, latches and tokens intact, no claim naming a dead engine).

  The existing open-time reconciles still run.
  evidence: `crates/hekma-engine/src/domain/supervisor/reaper.rs`. Trigger: 24-3 phase 2.
  resolved-in-part by story 24-3 (2026-12-01): the `Recovery` summary event is built (`EngineEvent::Recovery`, `Engine::commit_recovery`, read over `GET /v0/host`); the estate-wide R1-R8 invariant check is not built as one check (the drills cover R1 and R2 only). Trigger: the full drill matrix.

- source_spec: `spec-24-3-crash-recovery-and-registry-completeness.md` (T4: Shim death)
  summary: A lost Shim's child is not probed and supervised directly (`supervised-degraded`), and no new Shim is started for its relaunch.
  **Partly resolved 2026-11-14 (phase 2):** the child is probed and re-held directly, never relaunched beside itself, and the degradation is noted. Still open: the `supervised-degraded` Anomaly and a `shim lost` event, and updating the spawn record.
  evidence: `crates/hekma-engine/src/domain/supervisor/proc.rs`. Trigger: 24-3 phase 2.
  resolved-in-part by story 24-3 (2026-12-01): a lost Shim's child is probed and re-held directly, never relaunched beside itself (`domain/supervisor/proc.rs`); the `supervised-degraded` Anomaly, a `shim lost` event and the spawn-record update are not built. Trigger: a request for the Anomaly or event.

- source_spec: `spec-24-3-crash-recovery-and-registry-completeness.md` (T5, T6, T7)
  summary: Not built yet:
    - the full `kill -9` drill matrix (a parked hold, in-flight calls, Leases and `wire`/`announced` Runs, both modes, the Windows `taskkill /F` leg);
    - ~~SM-7's auditor~~ (built in phase 4, asserted in six scenarios; still missing: the socket-activated scenario and an SDK-shaped client harness);
    - ~~the flush-bound measurement and its docs~~ (stated in phase 8: the writer's 250 ms / 512-record batch, pinned by a unit test; a measured kill-during-batch drill is still open).

  Phases 5, 7 and 9 add the drills for committed governance, Leases (held and lapsed while no host runs) and the `recovery` event. Still open: the Windows leg, and CLI `--json` fields derived from the event.

  Phase 1 tests the posture split with a real SIGKILL on Unix only.
  evidence: `crates/hekma/tests/shim_cli.rs`. Trigger: 24-3 phase 2 and 3.
  resolved-in-part by story 24-3 (2026-12-01): SM-7's auditor (`hekma_conformance::sm7`), the flush-bound statement in `docs/hosting.md`, and kill -9 drills for committed governance, parked calls and Leases landed; the in-flight-call and `wire` Run drills, the socket-activated scenario, the SDK-shaped client harness, a measured kill-during-batch drill and the Windows `taskkill /F` leg remain. Trigger: the next 24-3 drill pass.

- source_spec: `spec-24-3-crash-recovery-and-registry-completeness.md` (found while building phase 9)
  summary: Some test runs leave `fake_agent` processes behind, SIGSTOPped (state `T`), so they never reach their `--linger-ms` exit. 19 were found on the build machine, up to three days old, all with `--emit-usage 1 --linger-ms 600000`. A paused agent whose test ends without a stop keeps running stopped forever.
  evidence: `ps -eo pid,etime,stat,command | grep debug/fake_agent`. Trigger: the next test-harness pass; a `TestContext` drop that SIGCONTs and kills its agents, or `fake_agent` exiting when its parent dies.

## From the 2026-11-30 merge cascade (21-8 into 24-4)

- source_spec: `spec-24-4-scale-substrate-and-the-run-scale-benchmark.md` (merge of 21-8's reload fix)
  summary: Two indexes cover `run_identities(run_id)`: 21-8's schema v23 adds `run_identities_by_run` and 24-4's retention schema adds `idx_run_identities_run`. Both are correct; one is redundant write cost. 21-8's own-commit reload skip was dropped in favour of 24-4's equivalent `writer_data_version` check.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`SCHEMA_V23`), `crates/hekma-engine/src/store/retention_sqlite.rs`. Trigger: the next schema step after 24-4 lands (drop one index).

## From the Epic 19, 22, 23 and 24 retrospectives (closeout, 2026-12-01)

- source_spec: `epic-23-retro-2026-12-01.md` (F3)
  summary: The store writer's saturation ceiling is gated by nothing. `perf-budgets --proxy` is now paced at 3,000 calls/s (`17acf650`), below the writer's measured 6-8k recorded calls/s; past that, record permits run dry and calls wait. The original open-loop scenario (about 14k calls/s offered) measured that back-pressure rather than the proxy, which is why it was paced. The figure lives only in `docs/testing.md` and the commit message.
  evidence: `crates/hekma-engine/examples/perf-budgets.rs` (the proxy scenario's pacing), `docs/testing.md` (measured table). Trigger: a Host that sustains more than 3,000 proxied calls/s, or a writer change that moves its throughput.
- source_spec: `epic-23-retro-2026-12-01.md` (F7)
  summary: Seams the 23-2, 23-3 and 23-4 change logs and PR bodies call untested: 23-2, a `kill -9` of the Service Host mid Lease sweep; 23-3, the `503` writer-bound path, 50 concurrent first posts for one Run, the `409` cap through the route, and a `kill -9` between posts; 23-4, reroute with a route's custodied key. 23-3 also had a test that failed once and passed on retry, and its name was lost to the run's output filter (#408 body).
  evidence: `spec-23-2-self-announce-run-identities-and-leases.md`, `spec-23-3-inbound-otlp-and-observed-runs.md`, `spec-23-4-wire-hold-release-reroute-reject.md` change logs; PR bodies #407, #408, #409. Trigger: the AI-55 independent pass over 23-2..23-4 (AI-82), or the next change to announce, inbound OTLP or reroute.
- source_spec: `epic-23-retro-2026-12-01.md` (F8)
  summary: 23-4 departs from the FR text in two places. `reject` answers a new `402 hekma_run_reject`, where FR-56 says "the `block` response"; and a wire `stop` ends the Run (spec O9), where the PRD verb table says the process keeps running. Either the code or the FR/PRD text has to move, as a ruled change.
  evidence: `crates/hekma-engine/src/metering/proxy/forward.rs` and `wire.rs` (`hekma_run_reject`), spec-23-4 O9, PRD FR-56 and the verb × depth table; #409 body. Trigger: the rulings in AI-81, or the 23-4 follow-up story (AI-85).
- source_spec: `epic-24-retro-2026-12-01.md` (F6, F9)
  summary: The proxy added-latency gate is flaky on loaded CI runners: it read 92.7 ms against 0.33 ms on identical code on #487's merge run, and flapped again on #491. The once-retry did not absorb it. Tracked as GitHub issue #489; not in this ledger until now.
  evidence: `perf-budgets` job runs on #487 and #491; issue Ktesio/hekma#489. Trigger: AI-92, or the next red `perf-budgets` run on main.
- source_spec: `epic-24-retro-2026-12-01.md` (F9)
  summary: NFR-4's 1M-Run rung is dated: the only row is a 2026-11-14 laptop run on pre-merge code. CI runs the ladder at 100k. The proxy ≤10 ms p99 scenario is measured at 1,000 Runs only and is not composed with `--run-scale`.
  evidence: `docs/testing.md` (the Run-scale table), `crates/hekma-engine/examples/perf-budgets.rs` (`--run-scale`, `--proxy`). Trigger: AI-92, or a release that quotes NFR-4.
- source_spec: `epic-24-retro-2026-12-01.md` (F6)
  summary: With the `pull_request` trigger dropped (#487), a pull request from a fork gets no `ci.yml` run until a maintainer pushes its branch, and no run tests the merge result of a PR with main. Recorded so far only as Ktesio Build assumption `asm-3yre93`.
  evidence: `.github/workflows/ci.yml` (`on:` block); #487 body. Trigger: the first outside contributor's PR, or AI-89's merge-result check.
- source_spec: `epic-24-retro-2026-12-01.md` (F2)
  summary: `cancel-in-progress` on main's CI cancels a run when the next merge lands: 20 of the last 40 main push runs were cancelled, so main has no per-commit CI signal during a merge burst. That is how #451 plus #484 broke main with no run showing which merge did it.
  evidence: `.github/workflows/ci.yml` (`concurrency:`); `gh run list --branch main`. Trigger: AI-89, or the next red main during a merge burst.

## From the docs-port findings, retention and compaction (item 20) — review, 2026-12-02

- source_spec: docs-port findings item 20 (two-pass review of the engine retention task)
  summary: The retention task keeps the diagnostic sink the engine had at open (`supervisor.diagnostic_fn()` captured when the task is spawned), so an embedder that later swaps the sink with `Engine::with_diagnostics` still gets retention notes on the old one (stderr for a plain `Engine::open`). `with_diagnostics` promises "every later diagnostic". The metering proxy had the same gap; the task now carries it into proxy-off engines.
  evidence: `crates/hekma-engine/src/engine.rs` (the retention spawn), `crates/hekma-engine/src/store/retention_task.rs`. Trigger: the next diagnostics change; route background tasks through a shared, swappable sink.

- source_spec: docs-port findings item 20 (same review; pre-existing)
  summary: The reaper's background task drops its JoinHandle, so a panic ends it for the engine's life with only the default panic-hook line on stderr, not a diagnostic. The retention task now reports its panics; the reaper does not.
  evidence: `crates/hekma-engine/src/domain/supervisor/reaper.rs`. Trigger: the next reaper change; report a panic through the diagnostic sink as `retention_task.rs` does.
  resolved: docs-port findings item 20, on Islam's ruling of 2026-12-02 (`crates/hekma-engine/src/reaper_watch.rs` and `Engine::spawn_reaper`: a panic in the poll, a delayed restart, the provider-host refresh or the reaper task itself reaches the diagnostic sink installed at the time; one that poisoned the engine's locks is said once and ends the reaper, others once per failing stretch with a recovery note; test `a_poisoned_engine_is_reported_once_on_the_sink_installed_after_open_and_the_reaper_stops` and the `reaper_watch` unit tests; AI-55 two-pass review) 2026-12-02

## From the docs-port findings, Shim, Handoff and crash recovery (items 22–24) — review, 2026-12-02

- source_spec: docs-port findings item 24 (two-pass review of the hold-mark fix)
  summary: A call that is released from a hold, then rerouted, and is still in flight when the host is killed closes as `disposition: pass` without `hold_end: rerouted`. The release clears the hold mark, and the reroute is never marked on the open-call row, so the crash close has nothing to record it from. The live close path is right; only the crash close of this sequence loses the reroute.
  evidence: `crates/hekma-engine/src/store/calls_sqlite.rs` (the open-row close), `crates/hekma-engine/src/metering/proxy/forward.rs` (`clear_held` before the reroute); documented in `docs/hosting.md`. Trigger: the next per-call record change; mark the reroute on the open row the way `held_at` is marked.

- source_spec: docs-port findings item 23 (in-place upgrades; decision dec-k7pb8m)
  summary: Not settled by a run: an upgrade where the binary was replaced at the same path (`/proc/self/exe` reading `… (deleted)` on Linux, Homebrew's Cellar path), and an upgrade under systemd `Type=simple` or as a container's PID 1, where the old host's exit may end the unit or the container. Nothing in `begin_upgrade` handles either; the docs list them as untested.
  evidence: `crates/hekma-host/src/lib.rs` (`begin_upgrade`), `docs/hosting.md`. Trigger: an upgrade drill on Linux under systemd and in a container.

## From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03

- **A breach latched under `pause` expired through the sweep.**
  source_spec: docs-port findings item 25 ("a pause-held Run can be swept"); ruling dec-y3pvrs (2026-12-03)
  summary: A wire Run whose budget breached under `pause` keeps status `active` while its calls are parked. If the client gave up, the sweep marked it `silent` after the idle window and ended it (`silent-window`, keys revoked) after the silent window; the identity's next call opened a fresh Run with a fresh per-run budget, so the pause lifted with no one deciding it.
  evidence: `crates/hekma-engine/src/domain/runs/lease.rs` (`sweep` exempted only status `held` through the SQL's `status = 'active'`/`'silent'`); `docs/metering-proxy.md` ("a breach latched under `pause` holds the calls but leaves the Run `active`").
  resolved: the sweep reads `RunRecords::parked_runs` (`PARKED_RUNS_SQL`: hold reasons, `pause` latches on Runs that own no process, paused agents, and every open Run beneath them) and skips those Runs in all three passes, over-fetching the batch by the parked count so they cannot starve it; a re-arm that lifts a `pause` latch restarts the idle window beneath it (`lease::restart_idle_beneath`); tests `a_breach_latched_under_pause_keeps_its_run_and_the_runs_beneath_it_from_the_sweep`, `a_process_owners_own_pause_latch_acts_on_its_process_not_on_the_sweep`, `a_raise_that_lifts_a_wire_pause_restarts_the_idle_window_beneath_it`, `the_parked_runs_read_walks_small_tables_and_partial_indexes` 2026-12-03
- **An Operator hold did not reach the wire Runs already beneath it.**
  source_spec: docs-port findings item 25; ruling dec-y3pvrs (2026-12-03)
  summary: `hekma hold` (or `pause` on a run id) set only its target `held`; existing wire descendants kept `active` (their calls parked, since a hold applies to every Run beneath it) and were silenced and ended by the sweep. Children opened under the hold started `held` but stayed `held` after the release.
  evidence: `crates/hekma-engine/src/domain/runs/dispositions.rs` (`apply` moved only the target); `docs/metering-proxy.md` ("a reason on a Run applies to every Run beneath it").
  resolved: a hold cascades `held` (`parent-paused`) to every open active or silent Run beneath it that owns no process, a release cascades `active` (`parent-resumed`) to every held Run beneath it that nothing else holds, a release under a still-held ancestor leaves the Run held, and freed Runs restart their idle window at the release; tests `an_operator_hold_holds_the_wire_runs_already_beneath_it_and_a_release_frees_them`, `a_release_leaves_held_what_something_else_still_holds`, `the_sweep_reads_an_operator_hold_on_an_ancestor_not_only_the_runs_own_status`, `releasing_a_held_parent_releases_the_children_opened_under_it` (it pinned the child staying `held`) 2026-12-03
- **A silent child of a paused agent was ended while the agent was paused.**
  source_spec: docs-port findings item 25; ruling dec-y3pvrs (2026-12-03)
  summary: The pause cascade moved only `active` children to `held`, so a child already `silent` stayed `silent` and the silent-window pass ended it while its agent was paused. The resume cascade also set `active` a child an Operator held.
  evidence: `crates/hekma-engine/src/domain/runs/ops.rs` (`cascade`).
  resolved: the pause cascade holds `silent` children too, the resume frees only children nothing else holds (`ops::still_held`) and restarts their idle window; test `pausing_an_agent_holds_its_silent_children_so_the_sweep_does_not_end_them` 2026-12-03
- **A flaky writer-job count in an engine test (found while gating, not fixed).**
  source_spec: docs-port findings item 25 (gate run, 2026-12-03)
  summary: `engine::tests::a_policy_change_naming_no_policy_is_refused_before_the_supervisor_lock` counts writer jobs around a refused Policy change and sometimes sees one extra job (`left: 7, right: 6`): run alone on this Mac it failed 3 of 4 times, and it passed in two full workspace runs. The test aborts the retention task and posts a barrier job before counting, but a pass already running on a blocking thread is not stopped by `abort()`, so its job can land after the barrier. It fails on the base commit `51d06bc7` too (2 of 3 runs alone), so it predates the sweep change. That change does add one writer job at engine open (it sets the Lease term on the writer's store), but `Engine::open` waits for that job to finish, so it lands before the test's barrier and its `before` count, here and in `an_active_run_key_on_the_refresh_route_is_unknown_and_costs_no_job`, which counts the same way.
  evidence: `crates/hekma-engine/src/engine.rs` (the test; the retention spawn). Trigger: the next change to the retention task or this test; wait for the retention pass to finish (or start the engine without it) before counting.
  resolved: the retention-stop fix (Ktesio/hekma#517): stopping the retention task now cancels a pass in progress, and the job-counting tests stop the reaper and the retention task before they count 2026-12-04
- **A held Run that ended left the Runs it held stuck `held` (two-pass review of PR #513).**
  source_spec: docs-port findings item 25, review of PR #513 (both passes)
  summary: Hold wire Run A, so its wire child B is cascade-`held`; A ends (closed, or its binding removed). The snapshot chain and the parked read stop at ended A, so B's calls passed while B read `held`; the sweep never reads `held`, so B never ended and its keys stayed live; `hekma release B` was refused because `held_ancestor` walked through ended A and found its hold row. The same end on a pause-latched A left B unswept-from-a-fresh-window.
  evidence: `crates/hekma-engine/src/domain/runs/verbs.rs` (`held_ancestor`), `crates/hekma-engine/src/domain/runs/ops.rs` (`move_to`).
  resolved: `held_ancestor` stops at the first ended ancestor; a Run that owns no process and ends frees the `held` Runs beneath it that nothing else holds (`ops::free_below_ended`, `parent-resumed`) and restarts the idle window of every Run it parked (`lease::parked_below` read before the end, `lease::restart_idle` after); the process cascade's own ends skip it; tests `a_held_run_that_ends_frees_the_runs_it_held_beneath_it`, `a_pause_latched_run_that_ends_frees_the_runs_it_parked`, `a_held_child_left_under_an_ended_hold_releases_for_real` 2026-12-03
- **A Lease that lapsed while its Run was parked silenced the Run at the first tick after the lift (review of PR #513).**
  source_spec: docs-port findings item 25, review of PR #513
  summary: The lift wrote only `last_activity_at`, so the Lease pass marked a Run `silent` at once when its Lease had lapsed while its calls waited.
  evidence: `crates/hekma-engine/src/domain/runs/lease.rs` (the lift).
  resolved: the lift renews a Lease that lapsed before it for one Lease term from the lift (the engine's `lease_secs`, carried on the writer's store, `LeaseTerm`); a live Lease is left as it is; test `a_lease_that_lapsed_while_parked_is_renewed_for_one_term_at_the_lift` 2026-12-03
- **The parked read spared `observed` Runs, whose calls are never parked (review of PR #513).**
  source_spec: docs-port findings item 25, review of PR #513
  summary: `PARKED_RUNS_SQL` returned every active or silent Run under a stand, including Runs with no wire path or depth `observed`.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`PARKED_RUNS_SQL`).
  resolved: the final select keeps only Runs with a wire path and a depth other than `observed` (the walk still goes through them); `an_operator_hold_holds_the_wire_runs_already_beneath_it_and_a_release_frees_them` now pins an observed child being swept under a hold 2026-12-03
- **The refusal to release a child under a running agent's held Run said to resume the agent (review of PR #513).**
  source_spec: docs-port findings item 25, review of PR #513
  summary: Newly reachable through the hold cascade: `held_by_parent` chose "resume the agent" for any process-owning ancestor, which does nothing when the agent runs and its Run is held. The remedy also named `hekma run release`, which is not a command.
  evidence: `crates/hekma-engine/src/domain/runs/verbs.rs` (`held_by_parent`).
  resolved: "resume the agent" only for a paused agent's Run, "release it (`hekma release <run-id>`)" otherwise; `the_held_by_parent_refusal_names_the_verb_asked_and_the_ancestor` extended 2026-12-03
- **A child created under a Run held from further up started `active` (review of PR #513).**
  source_spec: docs-port findings item 25, review of PR #513
  summary: A new announced or wire child started `held` only when its direct parent was `held`, not when a Run above it held it (or its parent was a running agent's Run with a hold of its own).
  evidence: `crates/hekma-engine/src/domain/runs/announce.rs`, `crates/hekma-engine/src/domain/runs/wire.rs`.
  resolved: both start `held` under a held parent, a parent with a hold of its own, or any `held_ancestor`; test `a_child_opened_under_a_running_agent_an_operator_holds_starts_held`; SM-7's audit test pins the cascade's `parent-paused`/`parent-resumed` status events as consequences, not actions 2026-12-03
- **`hekma release KID` under a still-held ancestor says "released" while KID stays `held` (review of PR #513; not fixed).**
  source_spec: docs-port findings item 25, review of PR #513
  summary: The release clears KID's own hold, and KID stays `held` because a Run above still holds it; the CLI answer and the Control API outcome carry only the reasons left, with no note naming the ancestor (AI-18).
  evidence: `crates/hekma-engine/src/domain/runs/dispositions.rs` (`DispositionOutcome`), `crates/hekma/src/cli/hold.rs`. Trigger: the next disposition-surface change; add the holding ancestor to `DispositionOutcome` and print it as a note.
- **A Run already `silent` when a `pause` latch lands keeps `going-silent` and an ENDS time that will not happen (review of PR #513; not fixed).**
  source_spec: docs-port findings item 25, review of PR #513
  summary: The sweep spares it, but `hekma ps`, `hekma run show` and Run documents still show `going-silent` with a past `silent_ends_at`.
  evidence: `crates/hekma-engine/src/domain/runs/lease.rs` (`silent_ends_at`), the listing. Trigger: the next listing change; leave out or annotate ENDS for a parked Run.
- **The parked read scans `run_dispositions` and `run_latches` whole each sweep tick (review of PR #513; not fixed).**
  source_spec: docs-port findings item 25, review of PR #513
  summary: Both tables are small today (open stands, plus latches of ended Runs until retention deletes them), but partial indexes on `run_dispositions(run_id) WHERE reason = 'hold'` and `run_latches(run_id) WHERE action = 'pause'` would bound the read. They need a schema step, and PR #512 takes schema 31.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`PARKED_RUNS_SQL`). Trigger: after #512 lands, or a perf-budgets run that shows the read.
- **A child opened with `hekma run open` under a Run held from further up starts `active` (not fixed).**
  source_spec: docs-port findings item 25, review of PR #513 (the announce.rs nit, extended)
  summary: `ops::open_child` still starts a child `held` only under a `held` direct parent. The sweep spares the child either way (its stand is read from the chain), but its status reads `active` while its calls wait.
  evidence: `crates/hekma-engine/src/domain/runs/ops.rs` (`open_child`). Trigger: the next `open_child` change; use the same rule as `wire.rs` and `announce.rs`, minding children with no wire path.
- **The parked set excluded endpoint-announced Runs whose first call is parked (verification pass on PR #513).**
  source_spec: docs-port findings item 25, verification of 9e9d13dd
  summary: The review's "leave out observed Runs" rule was wrong. An endpoint announce creates an `observed` Run with no wire path, a Lease and a Run Key, which becomes `announced` only when its first call closes. A first call parked by a hold or a `pause` above it let the Lease lapse, and the sweep silenced and ended the Run, revoking the key the waiting call carried. `hold_beneath` also skipped such Runs while `announce.rs` started them `held`.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`PARKED_RUNS_SQL`), `crates/hekma-engine/src/domain/runs/dispositions.rs` (`hold_beneath`).
  resolved: one rule, `REACHES_PROXY_SQL` (a wire path, a Lease, or an active Run Key), ends the parked read and backs `RunRecords::reaches_proxy`, which `hold_beneath` uses; a test keeps the two texts equal; tests `an_endpoint_announced_child_whose_first_call_is_parked_is_not_swept`, `the_parked_runs_read_ends_with_the_reaches_proxy_test_verbatim`, and the observed and unreachable children in `an_operator_hold_holds_the_wire_runs_already_beneath_it_and_a_release_frees_them`; a failed Lease-term write at open now reaches the diagnostic sink; binding delete's ordering is documented and pinned by `deleting_a_binding_ends_its_runs_and_frees_only_the_children_it_leaves_open` 2026-12-04
- **Each end of a Run with open children reads the parked set twice (verification pass on PR #513; not fixed).**
  source_spec: docs-port findings item 25, verification of 9e9d13dd
  summary: `ops::move_to` runs `parked_below` before the end and `restart_idle` after it, each calling `parked_runs()`; the sweep can end up to 500 Runs a tick, though only Runs with open children pay it (one indexed read decides). Passing the sweep's own parked set through `move_to` would touch every end path.
  evidence: `crates/hekma-engine/src/domain/runs/ops.rs` (`move_to_with`), `crates/hekma-engine/src/domain/runs/lease.rs`. Trigger: a perf-budgets run that shows the sweep's end pass, or the partial-index entry above.
- **The schema-20 upgrade silenced busy wire Runs at the first sweep.**
  source_spec: docs-port findings item 25 (decision dec-x24ngk, Islam's ruling 2026-12-03)
  summary: The v20 migration seeded each open Run's `last_activity_at` from `updated_at`. Older builds never moved `updated_at` on a proxied call, so the sweeper's first tick (within 5 s of the first host start) marked every open wire Run not updated in 15 minutes `silent` with the `going-silent` Anomaly, busy ones included, and ended those with no call after the 60-minute silent window. The CHANGELOG said no Run's status changes at upgrade.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`SCHEMA_V20`, `migrate_v20`), `CHANGELOG.md` (the Leases block). Ruled: change the code, not the docs.
  resolved: the v20 migration seeds `last_activity_at` with its own time (`crate::time::now_rfc3339()`, the stored shape the sweep compares as text), so every open Run starts a fresh idle window at upgrade; CHANGELOG, RELEASE_NOTES and architecture say so; test `a_busy_wire_run_open_at_the_v20_upgrade_is_not_silenced_by_the_first_sweep` 2026-12-03
- **Stopping the retention task leaves a pass already running.**
  source_spec: docs-port findings items 25–26 (found while landing the fixes, 2026-12-03)
  summary: `store/retention_task.rs` ran each pass as its own `tokio::spawn` inside the outer task; `Engine::stop_retention` aborted only the outer task, and dropping the inner handle detached the pass, so a pass in flight at shutdown kept submitting writer jobs. The writer-job-counting engine tests aborted the task and then counted, so they flaked (and the crash-detection reaper's poll, stopped only after the count, added a job of its own).
  evidence: `a_policy_change_naming_no_policy_is_refused_before_the_supervisor_lock` failed in CI on macOS 3 of 3 retries and locally about 1 run in 3.
  resolved: `RetentionTask` cancels the pass with the loop (an abort-on-drop guard plus a direct abort); the job-counting tests stop the reaper and the retention task (`quiesce_background`) before counting; test `stopping_the_task_also_stops_a_pass_in_progress` (fails without the fix: the pass ran on to the writer's one-second bound); the policy test passed 25 of 25 runs 2026-12-04
- **A detached agent was said to survive any host exit; a normal host stop ends it.**
  source_spec: docs-port findings item 26 (bug 2; ruling dec-frg4th)
  summary: the `--detach` notice, `start --help`, `docs/commands.md`, the Control API start body and `docs/hosting.md` said a detached agent keeps running even if the host exits. A normal stop (SIGTERM/SIGINT) drains it like any other agent; only a crash or kill, or a Shim with Handoff Mode on, leaves it running.
  evidence: reproduced on main 51d06bc7 (no Shim: stopped; Shim without Handoff: stopped; Shim + Handoff on: released); `Engine::shutdown` drains every live row, detached ones included.
  resolved: notice, help and docs say what really happens (Islam's ruling 2026-12-03: docs, not code); test `start_detach_survives_the_command_exit_and_the_next_command_stops_it` pins the new notice 2026-12-03
- **Doc slips from the item-25 re-run.**
  source_spec: docs-port findings items 25–26 (doc slips)
  summary: control-api.md said every route but a few omits `error.code` (auth, calls, Policy, custody start and sweep add codes); hosting.md said a refused upgrade points at `serve.log` (it prints the host's reason; only the 150 s stall points at the log, which is `serve.log` only for an auto-started host); the CHANGELOG said the started notice "always names" reconnected detached agents (not after an in-place upgrade); run-keys.md omitted the bypass list's re-composition on a binding/upstream/custody change; the held-child remedy named a nonexistent `hekma run release`; the CHANGELOG said every other route on a compacted Run is a `404` (reconciliation is a `409`).
  evidence: checked against the code at 51d06bc7 (findings note in the shared session notes, item-25-26-slips-findings.md).
  resolved: docs, the stall message and the remedy text corrected; tests in `verbs.rs` and `dispositions_tests.rs` pin `hekma release` 2026-12-03
- **`hekma serve --upgrade` renders a transport failure as a refusal.**
  source_spec: docs-port findings items 25–26 (found on the way)
  summary: a timeout or broken connection on `POST /v0/host/upgrade` prints "the host refused the upgrade: <Rust debug text>" (`call_message` in `crates/hekma/src/cli/serve.rs` falls back to `{:?}`), which reads as a refusal.
  evidence: `crates/hekma/src/cli/serve.rs` `call_message`; `CallError` has no `Display`.
- **An in-place upgrade dropped an agent the old host had adopted, and its notice counted it as reconnected.**
  source_spec: docs-port findings item 26 (bug 1)
  summary: the old host's release (`Registry::release_spawn_owner`) cleared the spawn record's owner but not its adoption lease, so the successor (which opens while the old host is alive) skipped an agent the old host had adopted after a restart: it ran on in its Shim with no host watching it, and the next upgrade or stop ended it. The successor's `took over ... N agent(s) reconnected` counted Fleet rows, so it counted the skipped agent too.
  evidence: reproduced on 51d06bc7 (the successor logged "adopted by another live engine" and "1 agent(s) reconnected"); `crates/hekma/tests/shim_cli.rs` `an_upgrade_hands_over_an_agent_the_old_host_adopted` failed before the fix.
  resolved: the release clears owner and lease; `HostRecovery.skipped` names what an open left to another live engine; the notice and the count sent to the old host count only held agents and name skipped ones (tests `an_upgrade_hands_over_an_agent_the_old_host_adopted`, `release_clears_the_owner_and_the_adoption_lease`, `the_takeover_note_counts_only_held_agents_and_names_skipped_ones`) 2026-12-03
- **A Handoff Mode stop or upgrade still stops a Shim-held agent this host never reconnected to.**
  source_spec: docs-port findings item 26 (bug 1 two-pass review, 2026-12-03)
  summary: `release_and_drain` releases only the handles this engine holds; `drain_except` then stops every Running/Paused Fleet row it did not release, re-acquiring the process on demand. An agent the open skipped (its record still named a live engine because that engine's release write failed, or its Shim stayed busy past the grace) is therefore stopped at the next Handoff Mode stop or in-place upgrade, which Handoff Mode promises to keep. The skip itself is now named in the `took over` notice and `HostRecovery.skipped`.
  evidence: `crates/hekma-engine/src/shutdown.rs` (`drain_except` over `drain_plan`), `crates/hekma-engine/src/domain/supervisor/mod.rs` `release_shim_held`. Reachable only after a failed release write or a Shim busy for over 2 seconds; not proven unreachable.
- source_spec: docs-port findings item 25 (Websites & Content re-run at 284afd81; ruling dec-pzyra8)
  summary: A compacted Run forgot whether it was priced. A Run with no cost and no Rate shows `—` while live, but its compacted summary kept only `cost_micros` (non-optional), so `hekma run show` printed `$0.00 (estimated)` and the JSON and the Control API's `410` `compacted_run` body said `cost_micros: 0`: a fabricated zero (AI-18).
  evidence: `crates/hekma-engine/src/domain/runs/retention.rs` (`CompactedRun`), `crates/hekma-engine/src/store/retention_sqlite.rs` (`compact_one`, `compacted_run`), `crates/hekma/src/cli/run.rs` (`render_compacted_text`, `usage_cell`). Trigger: ruled 2026-12-03.
  resolved: schema 31 adds `compacted_runs.priced`, set at compaction by the live view's rule (`RunView::priced`, shared with `usage_cell`); `CompactedRun.cost_micros` is `Option<i64>` (null when unpriced) with `pricing_known`; a pre-31 summary with a cost is priced, a zero one keeps `$0.00` with a may-be-unpriced line (decision dec-1waxdz); tests `compaction_records_whether_the_run_was_priced_by_the_live_rule`, `a_summary_compacted_before_v31_is_priced_by_its_cost_or_says_pricing_is_unknown`, `a_compacted_unpriced_run_keeps_no_cost_and_a_priced_one_keeps_its_cost`, `a_compacted_unpriced_run_shows_a_dash_and_an_older_zero_says_its_pricing_is_unknown` the extended `a_compacted_run_answers_410_with_its_summary_where_the_cli_shows_it`; after review, an unreadable Policy resolution never stops a pass (`an_unreadable_policy_resolution_never_stops_compaction_and_leaves_pricing_unknown`, `an_unreadable_policy_resolution_is_named_and_the_pass_carries_on`) and a priced zero stays `$0.00` end to end (`a_compacted_priced_run_with_no_cost_keeps_a_true_zero`) 2026-12-03
- **The `perf-budgets` proxy-latency gate flaps on pull-request runs.**
  source_spec: docs-port findings items 25–26 (CI while landing the fixes, 2026-12-04)
  summary: on pull-request CI runs the proxy's added p99 latency read 34–108 ms (budget 10 ms) on about half the runs, on PRs that do not touch the proxy (#512, #513, #514, #516), and passed on a rerun of the same commit (0.2–1.3 ms). Every `main` push run passed (p99 0.3–1.8 ms). The p50 on failing runs is about twice main's, so the runners are slower or shared; a 100 ms-scale stall reaches the p99.
  evidence: runs 47240960146, 47240918654, 47257221783, 47272105005 (failed, then passed on rerun). Trigger: the next change to the perf harness or the CI runners; consider retrying the proxy run once, or gating p99 over two runs.
- **`retention_pass::an_engine_with_no_proxy_still_compacts_and_deletes_at_start` can fail under load.**
  source_spec: docs-port findings items 25–26 (a full workspace run on a loaded machine, 2026-12-03)
  summary: it reads the compaction counts right after the compacted Run appears, so on a loaded machine it can read them before the pass records them; it passed 3 of 3 alone.
  evidence: `crates/hekma-engine/tests/retention_pass.rs`. Trigger: the next change to the retention pass's recording; wait for the counts (or the pass's diagnostic) instead of the compacted row.

## From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05

- **A limit change that breaches at once gave the operator no warning first.**
  source_spec: docs-port findings item 27 (ruling dec-svksnr, intent int-9er2nz)
  summary: `hekma budget set` and `hekma policy create|change` apply a ceiling lowered to or below a Run's usage in the same write, so the Breach Action hits the Run's next call at once (`block` refuses it with 402). An operator lowering a running agent's cap below its spend learned it only from the result line, after the fact. The Policy write's dry run counted matched Runs but never said which would breach.
  evidence: `crates/hekma/src/cli/budget.rs` (`set` wrote straight after reading the target), `crates/hekma/src/cli/policy.rs` (`create`/`change`); `crates/hekma/tests/budget_cli.rs` `a_lowering_below_the_usage_is_shown_first_and_a_script_proceeds_unix` failed on main 6dd5d1f0 (stderr empty where the warning belongs).
  resolved: the CLI plans the write first and, when anything would fire, shows each Run, the limit, the usage against the new ceiling and the Breach Action's effect on the next call, then asks `Continue? [y/N]` on a terminal; `--yes` skips the question (new on `policy create|change`); with no terminal the warning goes to stderr and the change proceeds; `--dry-run` and the Control API never ask. `Engine::plan_policy_breaches` plans a Policy write's breaches read-only with the `budget set` dry run's re-arm rule. Tests `a_lowering_below_the_usage_is_shown_first_and_a_script_proceeds_unix`, `a_policy_that_breaches_at_once_is_shown_first_and_a_script_proceeds_unix`, the `breach_confirm` unit tests and the `policy_breach_plan` unit tests 2026-12-05
- **The Policy breach plan follows today's write: Runs with no agent are not planned.**
  source_spec: docs-port findings item 27 (found while landing it, 2026-12-05)
  summary: `Engine::plan_policy_breaches` breach-checks only Runs that belong to an agent, as the Policy write does on main. A change that makes the write breach Runs with no agent of their own must extend the plan the same way, or the CLI will not warn about those Runs.
  evidence: `crates/hekma-engine/src/domain/policy_breach_plan.rs` (`matched_facts` skips Runs with no instance). Trigger: the change that breach-checks Runs with no agent.
  resolved: after the no-agent fix merged, the plan checks a Run with no agent on its own level (no agent inputs, no cumulative scope) and plans it as breaching, as the host serving the metering proxy does; `budget set` plans through the host's own dry run; the parity test `a_run_with_no_agent_breaches_as_planned` runs the plan and then the real write 2026-12-05
- **The Policy breach plan copies three pieces of the write's logic.**
  source_spec: docs-port findings item 27 (review, 2026-12-05)
  summary: `policy_breach_plan.rs` repeats `level_action` (`runs/limits.rs`), the bound-label match of `policy_matched_runs` and the planned Policy set of `planned_policy_set` (`registry_policy.rs`), because those files were held for another change. An edit to one side without the other would let the plan say nothing fires where the write breaches.
  evidence: `crates/hekma-engine/src/domain/policy_breach_plan.rs` (`level_action`, `matched_facts`, the set merge in `plan_policy_breaches`). Trigger: the next change to either file; make those helpers `pub(crate)` and call them from the plan.
  resolved: `level_action`, `planned_policy_set`, `SelectorSet` and `policy_matched_runs` are `pub(crate)` and the plan calls them; `level_rate` prices a child's dollar arm with its agent's Rate in both the Policy plan and the `budget set` plan; the `policy_breach_plan::tests::parity` tests run the plan and then the real Policy write over an owner, children under Policy, Caller and Run actions, a cumulative scope, flat-Rate dollars, a latch under another action, a child priced by its agent's Rate and a Run with no agent, and assert the same breaches 2026-12-05
- **`hekma run retention` hid the Runs a cut-short first pass compacted.**
  source_spec: docs-port findings item 27 (item 3)
  summary: a pass stopped by a shutdown counts each batch (`add_compacted_runs`) but never reaches `note_compaction`, so `last_pass_at` stays NULL while `runs_compacted` is above zero. `render_retention_text` in `crates/hekma/src/cli/run.rs` matched only on `last_pass_at` and printed `no pass yet`, dropping the count. `--json` and `GET /v0/retention` always carried it.
  evidence: test `a_first_pass_cut_short_still_shows_the_runs_it_compacted` (`crates/hekma/tests/retention_cli.rs`) failed before the fix with `compaction        no pass yet (...)`.
  resolved: the text says no pass has finished yet and shows the count; control-api.md and the `CompactionState` doc say a cut-short pass still counts its Runs 2026-12-05
- **Doc slips about holds, agent pauses and parent Runs.**
  source_spec: docs-port findings item 27 (items 1, 2, 4, R2, R3)
  summary: announce.md applied the "cannot reach the proxy" exception to an agent pause (it holds every open Run inside the agent); commands.md and metering-proxy.md said a hold covers "every Run beneath" (it stops at an ended Run, and a Run that cannot reach the proxy is not held and is swept); runs.md's "Parent Runs" paragraph said a verb reaches children only through a Selector; runs.md and announce.md said a child ends when its parent ends (only inside an agent); announce.md said a paused Run's end frees its children (a paused agent's stop ends them); a dispositions.rs comment said a child starts held under any holding ancestor (only under a held parent).
  evidence: `dispositions.rs` `hold_beneath`, `ops.rs` `cascade`/`open`/`close`, `snapshot.rs` `chain`, `runs_sqlite.rs` `OPEN_DESCENDANTS_SQL`/`REACHES_PROXY_SQL`.
  resolved: docs and the comment corrected 2026-12-05
- **"A detached start outlives any host" remained in docs and comments; the paused-detached story described a per-command release.**
  source_spec: docs-port findings item 27 (items 5, 6; ruling dec-frg4th)
  summary: hosting.md, commands.md and comments in hekma-host, engine.rs, recovery.rs, the supervisor and the CLI said a detached start was asked to outlive any host. commands.md and the adopted-paused notice said a paused detached agent is woken and released when its holding session exits; a normal host stop drains it (SIGCONT first only so the stop lands), a Handoff or upgrade release keeps a Shim-held one paused, and the wake-and-release pass runs only for an engine dropped without a shutdown.
  evidence: `shutdown.rs` `drain_plan`/`release_and_drain`, `lifecycle.rs` stop and `release_detached_paused`, `reaper.rs` adopted-paused note.
  resolved: docs, comments and the notice corrected; tests in `supervisor/tests.rs` and `tests/adoption.rs` pin the notice 2026-12-05
- **The getting-started pages described command-scoped supervision.**
  source_spec: docs-port findings item 27 (R4; ruling dec-8papnm)
  summary: troubleshooting.md, get-started.md, agents-in-ci.md and the `start_detached` comment said an agent is supervised only while the `hekma` command that started it runs. On main the local Service Host supervises it after the command exits.
  evidence: docs/commands.md "Agents outlive the terminal".
  resolved: the pages describe main (Islam's ruling 2026-12-05) 2026-12-05

- **A breach latched on a Run with no agent was never lifted by a raise, a clear or a Policy change.**
  source_spec: docs-port findings item 27 (bug)
  summary: the re-arm pass ran only for a Run with an agent (`if let Some(instance)` in `domain/runs/limits.rs` `apply_limits` and the Policy job in `domain/registry_policy.rs`), so a binding's Run latched under `pause` or `block` kept its `run_latches` row after `hekma budget set` raised the ceiling, after `--clear`, and after a Policy raise: new calls stayed parked (timing out) or refused `402` until the Run ended. The code predates the sweep change that now spares paused Runs, which made it stick for the Run's whole life.
  evidence: `registry_limits_tests::a_raise_or_clear_lifts_the_latch_on_a_run_with_no_agent`, `metering_proxy::block_refuses_a_wire_runs_next_call_and_lets_safe_methods_pass` (Policy raise), `metering_proxy::raising_a_bindings_run_ceiling_lifts_its_pause_and_the_next_call_is_served`, each failing before the fix.
  resolved: `re_arm` and `level_totals` take an optional agent (a Run with no agent reads its own rollup; it has no cumulative level); both callers re-arm a Run with no agent; a dry run reports the re-arm; on Islam's ruling (2026-12-05) a lowering on such a Run now breaches at once too (the same pipeline evaluation its next proxied call would run), tests `lowering_a_bindings_run_ceiling_below_its_usage_refuses_the_next_call` and the extended unit test 2026-12-05
- **Closing a Run inside a paused agent freed the Runs beneath it.**
  source_spec: docs-port findings item 27 (ruling dec-8gcj5g, intent int-eyz7kc)
  summary: the hold walk stopped at the first ended Run above a Run (`held_ancestor`, and through `still_held` the lift `free_below_ended`). Pause supervised agent A with child B and grandchild C inside it; when B closed while A was paused, C went back to `active` (`parent-resumed`), so the sweep could silence and end it (keys revoked) and `hekma release C` was accepted. When B ended before the pause, the cascade held C but a release of C was still accepted, and `resume` on a held C with no wire path named the ended B as paused.
  evidence: `crates/hekma-engine/src/domain/runs/verbs.rs` (`held_ancestor`), `crates/hekma-engine/src/domain/runs/ops.rs` (`free_below_ended`, `cascade`), `crates/hekma-engine/src/engine.rs` (`plan_run_verb`, `act_on_run`); the new tests in `lease_stand_tests.rs` failed before the fix.
  resolved: past an ended Run the hold walk counts only a paused agent (an Operator hold or a breach `pause` latch on or above an ended Run still stops there); the resume restarts the idle window of the Runs it held past an ended Run (`lease::parked_under_agent`); `resume` on a held Run names the ancestor that holds it; the sweep's parked read is unchanged (every open Run inside a paused agent is `held`); tests `a_paused_agent_holds_a_grandchild_when_the_run_between_ends`, `pausing_an_agent_holds_a_grandchild_whose_parent_already_ended`, `every_run_inside_a_paused_agent_stays_held_past_an_ended_run`, `an_operator_hold_still_stops_at_a_run_that_ends`, `stopping_a_paused_agent_ends_a_run_held_past_an_ended_run`, `a_resume_of_a_child_held_past_an_ended_parent_names_the_paused_agent` 2026-12-05
- **An agent's pause does not park its Runs' calls at the metering proxy.**
  source_spec: docs-port findings item 27 (found on the way; ruled 2026-12-05, decision dec-xq2yp6: the pause SHOULD park them)
  summary: the proxy parks a call only for an Operator `hold` or a breach latched under `pause` (`Disposition::effective`, read over the open chain by `RunSnapshot::disposition_over`). An agent's pause acts on its process (SIGSTOP of the process group on Unix) and sets its Runs `held`, but puts nothing in the snapshot, so a call made with one of its Runs' keys by a process the pause did not stop, or under a best-effort pause (Windows, where the process is not suspended), is forwarded while the agent is paused. docs/metering-proxy.md (`#agent-pause`) says so until it is built.
  evidence: `crates/hekma-engine/src/domain/runs/snapshot.rs` (`disposition_over`, `Disposition::effective`), `crates/hekma-engine/src/metering/proxy/forward.rs` (the hold). Trigger: the separate PR that follows the agent-pause fix (PR #522).
  resolved: `RunSnapshot::disposition_over` sets `Disposition::agent_paused` when the call's Run carries an agent whose open process-owning Run is `held` (one owner lookup per call, read live, so it covers Runs beneath an ended Run and the resume releases them at the owner's publish), and `Disposition::effective` parks it like a hold (decision dec-fna04v, superseding dec-xq2yp6; intent int-gmt9p5, superseding int-q30kcv); parked calls reuse the `hold` disposition and `hold_end` values; tests `pausing_an_agent_parks_its_runs_calls_and_its_resume_forwards_them` and `stopping_a_paused_agent_answers_its_parked_calls_and_never_forwards_them` (both failing before the fix: the calls were forwarded, `held_calls` stayed 0) and `every_run_inside_a_paused_agent_is_held_even_beneath_an_ended_run` 2026-12-05. Review fixes, ruled 2026-12-07: a drain's pause parks nothing while the drain runs (dec-f0szxp), a `pause` latched on the agent's own Run parks its calls whether or not the process can be paused and the sweep spares them (dec-mrma6j), a cooperative resume lifts the parking before its command and restores it on failure (dec-yhymj0), and a release that leaves calls parked says so (`DispositionOutcome::still_parked`); each new test failed before its fix 2026-12-07. Second round, ruled 2026-12-07: an Operator's resume overrides a budget pause that did pause the agent (dec-7j4gc0, superseding dec-mrma6j; schema 32 `run_latches.pause_outcome`), only one that could not pause it keeps the calls parked, claimed only for agents whose calls reach the proxy and said on every resume path (intent int-n2jn9c) 2026-12-07. Final review fixes: the schema-32 step backfills `resumed` for agents that were not paused; a relaunch re-applies no lifted latch and a later successful pause clears the failed mark; "parked" is claimed when any Run of the agent reaches the proxy; a failed lift never rejects a resume; adoption names a running agent a budget pause parks 2026-12-08. Then: an agent whose only way to the proxy is its launch Run Key is told, conditionally, what would be parked, and a pending latch is said to lift by pause then resume 2026-12-08

## Children end with any parent (int-0m56ax, 2026-12-08)

- **Closing a Run left its child Runs open.**
  source_spec: intent int-0m56ax (rulings dec-ryffsq, dec-b2xk8t, dec-camzqw)
  summary: a child Run ended with its parent only inside a supervised agent. Closing a grouping Run, removing a binding or the sweep's silent window left the Runs beneath open with valid Run Keys.
  evidence: `crates/hekma-engine/src/domain/runs/ops.rs` (`close`, `move_to`); the new tests failed before the fix.
  resolved: any end of a Run ends every open Run beneath it and revokes their credentials; the sweep spares a Run with a busy, held or parked Run beneath it; a Selector stop or drain reports a member its own set ended as done 2026-12-08
- **A call still in flight does not keep its parent from the sweep.**
  source_spec: intent int-0m56ax (found on the way)
  summary: activity is recorded when a call closes, so a child whose one call runs longer than the idle and silent windows together (75 minutes by default), with nothing else beneath, does not keep its parent; the parent's end then ends the child. A Run's own sweep already reads activity this way.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`runs_kept_from_below` reads `last_activity_at` and `lease_expires_at`, not `open_calls`). Trigger: calls that can run longer than an hour.
- **`run close --dry-run` and its confirmation do not list the Runs beneath.**
  source_spec: intent int-0m56ax (assumption asm-d0dd3z)
  summary: close, stop and drain now end the Runs beneath the ones matched, but the dry run, the confirmation, the command output and the Control API answers name only the matched Runs.
  evidence: `crates/hekma/src/cli/lifecycle.rs` (`plan_close`), `crates/hekma-host/src/control/routes.rs` (`set_act`, `runs_close`). docs/commands.md says so. Trigger: an Operator surprised by what a close ended.
- **The handoff lock test flakes in parallel runs.**
  source_spec: intent int-0m56ax (found while verifying; code untouched)
  summary: `frames_and_both_descriptors_cross_and_the_lock_is_the_same_lock` fails now and then in a full run with "released with the last copy" and passes alone; likely another test's spawned child holding an inherited copy of the lock file for a moment (not proven).
  evidence: `crates/hekma-engine/src/backends/unix/handoff.rs`. Trigger: a CI failure on it.
- **The sweep reads every busy Run each tick to find what it must keep.**
  source_spec: intent int-0m56ax (adversarial review)
  summary: `runs_kept_from_below` has no limit and runs on the writer every 5 seconds, and again for `run show` of a `silent` Run and for a listing with one. Measured on synthetic tables (Python's SQLite, so approximate): 0.4-0.9 ms at 10k busy open Runs, 5-9 ms at 100k, 49-102 ms at 1M.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`KEPT_FROM_BELOW_SQL`). An index on open child Runs would need a migration. Trigger: a fleet with hundreds of thousands of busy Runs.
- **One end can cascade any number of Runs in one writer transaction.**
  source_spec: intent int-0m56ax (both review passes)
  summary: a Run's end ends its whole open subtree in the same writer job, and a sweep pass limits the Runs it ends, not the Runs beneath them. Callers are capped at 1,000 open Runs per root; the Operator and a Host are not.
  evidence: `crates/hekma-engine/src/domain/runs/ops.rs` (`move_to_with`), `domain/runs/lease.rs` (`SWEEP_BATCH`). Chunking would need the proxy to keep fencing the Runs not yet ended. Trigger: an Operator-built tree of many thousands of Runs.


## From the docs-port findings, item 28.1 (int-ryzd95, 2026-12-09)

- **`hold`, `release`, `reject` and `reroute` were refused on any Run with no wire path.**
  source_spec: intent int-ryzd95 (Islam's ruling, 2026-12-09: make it work)
  summary: `gate()` in `dispositions.rs` and the CLI planner `plan_one` tested only `wire_path`, while the sweep and `hold_beneath` use the broader reaches-the-proxy test (wire path, Lease or active Run Key). A self-reported agent's own Run, the Runs inside it and an endpoint-announced Run before its first call could not be held or released, though a pause above them parked their calls.
  evidence: `crates/hekma-engine/src/domain/runs/dispositions.rs` (`gate`, `plan`, `qualifier`), `crates/hekma/src/cli/hold.rs` (`plan_one`), `verbs.rs` (the `supervised (no wire)` and `announced-no-wire` cells), `verb-depth.json`; tests in `dispositions_tests.rs`, `metering_proxy.rs`, `verb_depth.rs`, `hold_cli.rs`.
  resolved: `hold`, `reject` and `reroute --via` use the same test over the Run and the Runs beneath it (an `observed` Run counts only with a wire path or an active Run Key: its telemetry Lease is not a way to the proxy; a narrowing of the ruling put to Islam), `release` and `reroute --off` are never refused for reach, and a Run with no wire path is qualified in every answer; the CLI plans through `Engine::plan_disposition`; the table cells and the conformance fixture say it, and the conformance test now probes `announced-no-wire` 2026-12-09
- **`hekma agent pause|resume|stop|drain <run id>` still need a wire path on a Run that owns no process.**
  source_spec: intent int-ryzd95 (found on the way)
  summary: `disposition_for` (`domain/runs/verbs.rs`) maps those lifecycle verbs onto hold, release and reject only for a Run with a wire path, so a Run reached only by its Run Key (a child of a self-reported agent) is refused there while `hekma hold <run id>` now works on it. docs/commands.md says a Run whose calls skip the proxy is refused for these verbs.
  evidence: `crates/hekma-engine/src/domain/runs/verbs.rs` (`disposition_for`, `run_verb_target`). Trigger: an Operator asking why `agent pause <run id>` is refused where `hold` works.
  update (2026-12-11, intent int-q6gcv0): the refusal now says the verb acts on a Run's calls only for a Run with a wire path and names `hekma hold`, `release` or `reject` for a Run reached by its Run Key; the verbs still do not act on such a Run, so the gap stays open.

## From the docs-port findings, item 28 (resume refusal; intent int-j3vt2e superseding int-f2yxaq, 2026-12-09)

- **A refused resume of a running agent said nothing about the budget `pause` that parks its calls, and the docs said every resume does.**
  source_spec: docs-port findings item 28 (item 2, ruling dec-tfgtat)
  summary: an agent a budget `pause` could not pause stays `running`, and a resume is refused at the transition gate (exit 4, HTTP 409) before `parked_after_resume` is read, so the headline case of "the budget could not pause it" never got the note docs/commands.md, docs/metering-proxy.md, docs/control-api.md and the CHANGELOG said every resume gave.
  evidence: `crates/hekma-engine/src/domain/supervisor/lifecycle.rs` (`suspend_or_resume`'s transition gate), `crates/hekma-engine/src/domain/transition.rs`; the new tests failed before the fix (`a_refused_resume_of_a_running_agent_its_budget_could_not_pause_says_what_parks_its_calls` in `crates/hekma/tests/hold_cli.rs`: the refusal had no `stay parked`).
  resolved: `Engine::parked_when_resume_refused` shares `parked_after_resume`'s test (`budget_parking`); the Control API's 409 carries `error.still_parked` and ends `error.message` with it on the instance, Run and Selector routes; the CLI says it beside its exit-4 diagnostic (`CallError::EngineParked`); the docs say a resume that goes through says so 2026-12-09. Review fix (dec-r9yn40, superseding dec-tfgtat): the refusal said a resume cannot lift the latch even for a pending one, which pausing the agent and resuming it does lift; it now says so by latch state (`resume_refusal_why`: could-not-pause, pending, mixed), and reads the hint only while the agent still runs, under the same registry read as its reach (test `a_refused_resume_of_an_agent_with_a_pending_budget_pause_does_not_say_it_could_not_pause` failed before with the "cannot lift" ending) 2026-12-09
- **A `--dry-run` resume of a running agent does not predict the refusal.**
  source_spec: docs-port findings item 28 (found on the way)
  summary: `hekma agent resume --dry-run` reports `would-resume` for a Run whose agent is `running`; the transition gate's refusal (and its parked-calls sentence) surfaces only in the act, as the dry run's own comment says of the instance verb's refusals.
  evidence: `crates/hekma/src/cli/lifecycle.rs` (`plan_one` plans only the Run-level refusals). Trigger: an operator surprised by the refusal after a clean dry run.

## From the docs-port findings, item 28 (Websites & Content, ktesio.dev TODO, checked at 86b9cdd and cc2c7748) — 2026-12-09

- **Docs said an agent's budget `pause` lasts until a resume lifts it.**
  source_spec: docs-port findings item 28 (point 3, intent int-jt96q3)
  summary: a latch recorded `unpaused` (the pause could not pause the agent) is lifted only by a raised or cleared ceiling: `resume_pause_latches` touches only a latch with no outcome stored, and a `running` agent cannot be resumed anyway. hosting.md, metering-proxy.md and announce.md said "until a resume lifts it".
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`PARKED_RUNS_SQL`), `crates/hekma-engine/src/store/run_store_sqlite.rs` (`resume_pause_latches`).
  resolved: the three pages and the two code comments say a resume of the paused agent or, where the budget could not pause it, a raised or cleared ceiling. 2026-12-09
- **hosting.md said a normal stop "left no agent running".**
  source_spec: docs-port findings item 28 (point 4, intent int-jt96q3)
  summary: an agent whose stop failed (`StopResult::Failed`) survives a normal stop: the host prints `NOT stopped … it may still be running` and exits 0, and a detached agent can outlive the host for the next host to adopt.
  evidence: `crates/hekma-engine/src/shutdown.rs` (`stop_one`, the roll-up after two passes), `crates/hekma-host/src/drain.rs`.
  resolved: hosting.md, commands.md and troubleshooting.md say so. 2026-12-09
- **The Policy dry run plans a Run with no agent as breaching without asking whether the host serves the proxy.**
  source_spec: intent int-p4x0zk (checked while fixing the `budget set --dry-run` plan; the findings had not verified it)
  summary: unlike `hekma budget set --dry-run` (which left such a Run's breach out), `hekma policy create|change|delete --dry-run` lists a no-agent Run it would breach whenever its usage reaches the new ceiling, on the read-only engine, whether or not the Service Host's proxy bound. It can therefore over-warn (never omit) when the host's proxy failed to bind; the write then breaches nothing at once. No stderr note says so. `docs/commands.md` (`hekma policy`) says "each Run it would breach at once".
  evidence: `crates/hekma-engine/src/domain/policy_breach_plan.rs` (module doc, third bullet: "What it cannot see it plans as a breach"), `crates/hekma/src/cli/policy.rs` (`open_read_only_engine`). Trigger: a report of a Policy dry run warning where the write fired nothing.

## From the docs-port findings, item 29 (stop and drain end cause; intent int-tmzkm9, 2026-12-10)

- **An Operator's `stop` or `drain` of a Run with no process recorded the end cause `closed`.**
  source_spec: docs-port findings item 29 (point 7, ruling dec-z7th03)
  summary: the act rejects the Run's calls and then closed it through the plain close, so an Operator's stop and a client's own close read the same on `run show`, the `ended` event and the compacted summary.
  evidence: `crates/hekma-host/src/control/routes.rs` (`act_one`), `crates/hekma-engine/src/domain/runs/ops.rs` (`close`); `an_operators_stop_or_drain_of_a_run_with_no_process_names_it_as_the_end_cause` and `the_hold_family_acts_on_a_wire_runs_calls_by_id_and_through_a_selector` failed before the fix (`left: "closed"`, `right: "stopped"`).
  resolved: `Engine::end_run_for_verb` plans, rejects and ends in one writer job and records `stopped` or `drained`; a close keeps `closed`; Runs beneath keep `parent-ended`. 2026-12-10
- **`stop` on a binding's Run or a hint split refuses nothing after the end.**
  source_spec: docs-port findings item 29 (found while verifying point 7)
  summary: the `reject` ends with the Run it was set on, and the next call under the same identity opens a fresh Run, so the client is served again. docs/announce.md says so for the silent window, not for `stop`; the CLI note says `stop rejects its model calls`.
  evidence: `crates/hekma-engine/src/domain/runs/wire.rs` (an ended Run's identity is released). Trigger: an Operator expecting `agent stop <run id>` to keep a binding's client out.

## From the docs-port findings, item 29 (silent cause; intent int-18ddq3, 2026-12-10)

- **The sweep recorded `lease-expired` for a Run that never held a Lease.**
  source_spec: docs-port findings item 29 (point 6, ruling dec-jamv76)
  summary: `runs_going_silent` merges the lapsed-Lease read and the no-Lease idle read, and the sweep marked both with the cause `lease-expired`, so a plain proxy client that went quiet was reported as having lost a Lease.
  evidence: `crates/hekma-engine/src/domain/runs/lease.rs` (`sweep`), `crates/hekma-engine/src/store/runs_sqlite.rs` (`SWEEP_LEASE_SQL`, `SWEEP_INACTIVE_SQL`); `a_silent_mark_says_idle_without_a_lease_and_lease_expired_with_one` failed before the fix (`left: ["lease-expired"]`, `right: ["idle"]`).
  resolved: a Run with no Lease is marked with cause `idle`; a lapsed Lease stays `lease-expired`; runs.md, announce.md and control-api.md name both. 2026-12-10

## From the docs-port findings, item 29 (point 1, intent int-0fwpsp, ruling dec-vny56y) — 2026-12-10

- **A Selector verb over Runs with no process printed `(agent ?: ?)`.**
  source_spec: docs-port findings item 29 (point 1)
  summary: the set rows of a verb that acted on a Run's model calls carry no `instance`, and the CLI filled the gap with `?`: pause, resume, stop and drain, the rows ended by another member, a child of an agent, and an agent whose read-back failed.
  evidence: `crates/hekma/src/cli/lifecycle.rs` (`render`), `crates/hekma-host/src/control/routes.rs` (`act_one`, `settle`); the new tests failed before the fix with `Run run_A stopped (agent ?: ?)`.
  resolved: the host marks the rows `acts_on: "calls"` (and `agent`), and the CLI says what was acted on. 2026-12-10
- **A set `resume` can say a child's calls stay parked behind a Run the same set released.**
  source_spec: docs-port findings item 29 (point 1, found on the way)
  summary: a set's members act at once, so a child's release can be answered before its parent's lands; the child's row then carries `still_parked` ("a Run above it is held"), which is no longer true once the set has finished.
  evidence: `crates/hekma-host/src/control/routes.rs` (`act_set`, `Drive::Concurrent`); seen in `a_selector_verb_over_runs_with_no_process_says_it_acted_on_their_model_calls` (`crates/hekma/tests/hold_cli.rs`). Trigger: an operator told to release a Run that is already released.
- **A child of an already paused agent was told the process keeps running.**
  source_spec: docs-port findings item 29 (point 1, found on the way; review of int-0fwpsp)
  summary: `pause`, `stop` and `drain` on a Run inside an agent someone had already paused said the process keeps running, but a paused process is not running. The single-Run note said the same.
  evidence: `a_run_inside_a_paused_agent_is_never_told_the_process_keeps_running` (`crates/hekma/tests/hold_cli.rs`) failed before the fix with `paused (agent capped; its model calls; the process keeps running)`.
  resolved: the rows and the note say it for a Run inside an agent only while that agent is `running` (dec-vny56y). 2026-12-10
- **The `hold`, `release`, `reroute` and `reject` note says the process keeps running for any Run.**
  source_spec: docs-port findings item 29 (point 1, found on the way)
  summary: the shared note of the four disposition verbs claims the process keeps running without asking about the agent, so on a Run inside a paused agent it is false, as the lifecycle verbs' rows and note were.
  evidence: `crates/hekma/src/cli/hold.rs` (`NOTE`), read from the code, not run. Trigger: an operator holding a Run inside a paused agent.

## From the docs-port findings, item 29 (Websites & Content, ktesio.dev TODO, checked at cc2c7748 and 46b1cb31) — 2026-12-10

- **The pages and one message said the per-root cap counts the Runs Callers created.**
  source_spec: docs-port findings item 29 (point 2)
  summary: `open_descendants` and `open_children` count every open Run whoever opened it; only a Caller's open, announce or hint is refused. Five pages and `RunError`'s message said otherwise.
  evidence: `crates/hekma-engine/src/store/runs_sqlite.rs` (`open_descendants`, `open_children`), `domain/runs/mod.rs`.
  resolved: pages, CHANGELOG, the message and the constant's doc say so. 2026-12-10
- **"Returns to active at the next sweep tick" left out parked Runs and the batch cap.**
  source_spec: docs-port findings item 29 (point 4)
  summary: only kept, `silent`, not parked Runs are revived, at most 500 a pass.
  evidence: `crates/hekma-engine/src/domain/runs/lease.rs` (`SWEEP_BATCH`).
  resolved: announce.md, control-api.md and CHANGELOG say so. 2026-12-10
- **Leftover wording about Runs beneath an ended Run.**
  source_spec: docs-port findings item 29 (point 5)
  summary: the CHANGELOG still said an agent's pause covers a Run beneath an ended one, and a conformance comment said a held Run's end frees the Runs beneath; since ending a Run ends every Run beneath it, neither can happen.
  evidence: `crates/hekma-conformance/src/sm7.rs`.
  resolved: both reworded. 2026-12-10
- **A parked `silent` Run with nothing busy beneath it still shows an end time.**
  source_spec: docs-port findings item 29 (found while checking point 4)
  summary: `silent_ends_at` is hidden only for a Run kept because of a Run beneath; the sweep does not end a parked Run, so the time passes with nothing happening.
  evidence: `crates/hekma-engine/src/domain/runs/listing.rs`, `ops.rs`, `lease.rs`.
- **`stop` on a binding's or split Run does not keep refusing the client.**
  source_spec: docs-port findings item 29 (found while checking point 7)
  summary: the next call under the same identity opens a fresh Run, and the `reject` ends with the old one; announce.md says this for the silent window, not for `stop`.
  evidence: `crates/hekma-engine/src/domain/runs/wire.rs` (releasing an ended Run's identity). Found from code only.

## From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11

- **The pages read as if a raised ceiling frees an agent the budget paused.**
  source_spec: docs-port findings item 30 (point 1)
  summary: a raised or cleared ceiling re-arms the latch but leaves the agent paused, so its calls stay parked until `hekma agent resume`. hosting.md, metering-proxy.md, announce.md, CHANGELOG and RELEASE_NOTES said otherwise.
  evidence: `crates/hekma-engine/src/domain/runs/limits.rs` (`re_arm`); the finding's re-run.
  resolved: all five say so. 2026-12-11
- **Docs and a doc comment kept the old behaviour for observed Runs, refusals and a failed stop.**
  source_spec: docs-port findings item 30 (point 4)
  summary: runs.md said every acting verb fails fast on an `observed` Run; control-api.md and `set_disposition`'s comment said a refusal names the depth; control-api.md and commands.md said a normal host stop stops a detached agent, with no word of a failed stop.
  evidence: `crates/hekma-engine/src/domain/runs/dispositions.rs` (`needs_reach`, `gate`).
  resolved: all say what the code does. 2026-12-11
- **A hold-family set answered the bare verb as each row's outcome.**
  source_spec: docs-port findings item 30 (point 2, intent int-gkew53)
  summary: `set_disposition` in `routes.rs` wrote `hold`/`release`/`reject`/`reroute`, while one Run and every other set answer the past tense.
  evidence: `the_hold_family_routes_act_on_wire_runs_and_refuse_everything_else` failed with `left: "reject" right: "rejected"`.
  resolved: the rows say held, released, rejected, rerouted. 2026-12-11
- **A refused hold of one Run printed no results document under --json.**
  source_spec: docs-port findings item 30 (point 3, intent int-58936x)
  summary: the single-Run act path in `hold.rs` returned the diagnostic without a document, unlike the lifecycle verbs.
  evidence: `a_run_reached_only_by_its_run_key_is_held_released_and_rejected_by_the_cli` failed with `hold json: EOF while parsing a value`.
  resolved: the refusal is a `refused` row of the document, same exit code. 2026-12-11
- **Two refusal messages of the hold family were wrong.**
  source_spec: docs-port findings item 30 (point 5, intent int-epmfjm)
  summary: an observed Run was said to hold no Lease though it holds its telemetry's, and the way out for an agent's own Run said "hold it" for reject and reroute too.
  evidence: `the_way_out_a_refusal_names_fits_the_run` failed on the reject message.
  resolved: the message calls an observed Run's Lease a heartbeat and names the verb typed. 2026-12-11
- **`hekma budget set` does not say a budget-paused agent stays paused after a raise.**
  source_spec: docs-port findings item 30 (review of point 1)
  summary: the answer to a raise or clear says nothing about `hekma agent resume`, so an Operator can expect the parked calls to flow.
  evidence: `crates/hekma/src/cli/budget.rs` (the set rows' rendering). Found from code only.
- **A release's qualifier misdescribed an observed Run and a Run with no key of its own.**
  source_spec: docs-port findings item 31 (point 2, intent int-6cv5ce)
  summary: where nothing reaches the proxy, `release` and `reroute --off` said an observed Run has no Lease, though it holds a heartbeat Lease, and told a Run that never held a Run Key that a parked call was made with a key since revoked.
  evidence: `a_release_where_nothing_reaches_the_proxy_says_what_the_run_holds` failed on the telemetry Run's qualifier.
  resolved: the qualifier calls an observed Run's Lease a heartbeat and, for a Run that never held a key, says a parked call can only be one a Run beneath it made. 2026-12-11
- **Two doc pages listed an observed Run among Runs with no Lease, and an older changelog entry outlived its fact.**
  source_spec: docs-port findings item 31 (points 3 and 4, intent int-jbt3br)
  summary: docs/commands.md and docs/control-api.md said an `observed` Run reaches the proxy by no wire path, no Lease and no active Run Key, though it holds a heartbeat Lease; the Selectors CHANGELOG entry still said a child's calls cannot be held or rejected.
  evidence: read against `gate()` in `crates/hekma-engine/src/domain/runs/dispositions.rs` and the later hold, release, reroute and reject CHANGELOG entry.
  resolved: the pages state the observed exception as docs/metering-proxy.md does, and the entry points at the metering proxy. 2026-12-11
- **A set `resume` or `release` told a Run it stayed parked for a hold the same set lifted.**
  source_spec: docs-port findings item 31 (point 1, intent int-sm5vxj)
  summary: each member's `still_parked` was worded right after its own act, from the state then, while a set acts concurrently (`resume`) or one Run at a time in set order (`release`). A child could answer "a Run above it is held" though the set resumed or released its parent, and `hekma run show` read it `active`. Islam's ruling (2026-12-11, dec-j6cet5): the acts stay as they are and each sentence is written after the whole set has acted.
  evidence: `a_set_resume_does_not_tell_a_run_it_stays_parked_for_a_hold_the_set_lifts` failed with `left: [Some("its calls stay parked: a Run above it is held (until that Run is released)"), None] right: [None, None]`, and `a_set_release_listing_a_child_first_does_not_tell_it_a_parent_the_set_releases_is_held` with the same sentence on the child.
  resolved: `settle` (resume) and `disposition_set` (release) read each acted member's sentence again from the published snapshot (`Engine::parked_now`) once the set is done. 2026-12-11
- **A set resume or release refused, at plan time, a child held only by its parent, even when the same set resumed that parent.**
  source_spec: docs-port findings item 31 (point 1 review, intent int-sm5vxj)
  summary: a child held with no hold of its own under a held ancestor is refused "held by parent … until that ancestor resumes" when the set plans, from the state before any member acts. If the same set resumes or releases that ancestor, the child ends `active` under a `refused` row (exit 4): the same stale answer the `still_parked` fix removed, on a refused row. The ruling kept refusals as they are, so this needs Islam's call.
  evidence: `crates/hekma-engine/src/engine.rs` (`plan_run_verb`, the held-ancestor refusal) and `crates/hekma-engine/src/domain/runs/dispositions.rs` (`apply`, the release arm). Found from code only.
  evidence: `a_set_resume_lifts_a_child_held_only_by_a_run_the_set_resumes` failed with `left: [("run_R2_00", "resumed", None), ("run_01M9KGA61HHD39Z6J83YMP3C55", "refused", Some("verb-unavailable"))] right: [("run_R2_00", "resumed", None), ("run_01M9KGA61HHD39Z6J83YMP3C55", "resumed", None)]`, and `a_set_release_frees_a_child_held_only_by_a_run_the_set_releases` with `left: [("run_L2_0", "released", None), ("run_01M9KGA6451AYW51KS115PY97S", "unchanged", None)] right: […, "released", …]` (the child listed after its parent; listed first it was refused).
  resolved: docs-port findings item 32 (point 1, intent int-2278v7), Islam's ruling dec-qdv10h (extends dec-j6cet5): `act_set` (resume) and `disposition_set` (release) defer a member that is refused alone but passes `Engine::plan_run_verb_in_set` / `plan_disposition_in_set` (every Run above it that holds it is a member the set lifts); it acts after every other member, planned again at its turn, and a Run found freed answers `resumed` or `released`. `--dry-run` uses the same planners. 2026-12-11
- **A resumed agent's own Run that an Operator hold still parked answered `resumed` with no `still_parked`.**
  source_spec: docs-port findings item 31 (point 1 review, intent int-sm5vxj)
  summary: the row of an agent's own Run, resumed as the agent, words only the agent's budget latch (`parked_after_resume`). A hold on that Run through its Run Key, or on a Run above it, still parks its keyed calls, and the row says nothing of it. The single-Run route and the set route answer the same.
  evidence: `act_one` and `parked_after_set` in `crates/hekma-host/src/control/routes.rs` (the agent branches) and `Engine::parked_after_resume` were the code read; then `a_resumed_agent_is_told_an_operator_hold_on_its_run_still_parks_its_keyed_calls` (hekma-engine, `metering_proxy.rs`) failed at `parked_after_resume("held-agent")` with `None` where the hold stood (panic `said`). `a_resumed_agent_is_told_an_operator_hold_on_its_own_run_still_parks_its_keyed_calls` (hekma-host, `routes.rs`) was run against origin/main's `engine.rs` and `snapshot.rs` and failed at the instance-route assertion (`routes.rs:3578`), getting `None`. Review round, on the first fix: `a_resume_does_not_say_calls_are_parked_that_a_reject_or_a_refusing_breach_refuses` failed with `left: Some("calls it makes through the metering proxy, with its Run Key included, stay parked: an Operator hold on its Run `run_...` holds them (until it is released: `hekma release run_...`)") right: None`, and `a_refused_resume_of_a_running_agent_says_an_operator_hold_still_parks_its_calls` with `left: None right: Some("calls it makes through the metering proxy, with its Run Key included, stay parked: an Operator hold on its Run `run_...` holds them ...")`.
  resolved: `Engine::parked_after_resume` and `Engine::parked_when_resume_refused` (one helper, `agent_parking`) word an Operator hold on the agent's own Run beside the budget `pause` sentence (Islam's ruling 2026-12-11, dec-k64v8q); the instance, single-Run and set routes and the CLI all read them. Both say nothing when a reject or a refusing breach refuses the calls (the snapshot's `still_parked` test), the budget sentence included. A refused resume of a running agent now names the hold too, with the budget `pause` or alone. docs/commands.md, docs/control-api.md, docs/metering-proxy.md, CHANGELOG and RELEASE_NOTES say it. 2026-12-11
- **`hekma agent pause|resume|stop|drain <run id>` on a keyed Run with no wire path said none of its calls pass through the proxy.**
  source_spec: docs-port findings item 32 (point 5, intent int-q6gcv0, ruling dec-ahejp5)
  summary: the refusal text of `run_verb_target` read only the Run's row, so for any Run without a wire path it said "none of its model calls pass through Hekma's metering proxy, so there is nothing to hold or refuse", though `hekma hold`, `release` and `reject` act on the calls such a Run makes with its Run Key. docs/commands.md read as if the lifecycle verbs acted on it. Islam's ruling (2026-12-11): the verbs stay refused, the reason becomes true.
  evidence: `a_lifecycle_verb_on_a_keyed_run_with_no_wire_path_names_the_hold_family` failed on `plan stop`: "`stop` on Run `run_01M9KGN620HTA5NNCHWW3GZ3S0` is refused: on an announced Run, stop acts on its model calls (qualified: rejects further calls and ends the Lease), but none of its model calls pass through Hekma's metering proxy, so there is nothing to hold or refuse — stop the agent that hosts it, or end the Run with `hekma run close run_01M9KGN620HTA5NNCHWW3GZ3S0`".
  resolved: `run_verb_target` takes whether the Run reaches the proxy (`dispositions::reaches_proxy_below`, read through `lifecycle_target` by `plan_run_verb`, `act_on_run` and `end_for_verb`); a Run that is `held` and nothing above holds (a `hekma hold` of its own, or one it was opened under that has since been released; its key revoked since or not) is told to `hekma release` it, not that its parent holds it (every caller of `run_verb_target` has ruled out a really-holding ancestor first); a keyed Run's refusal says the verb acts on calls only for a Run with a wire path and names `hekma hold`, `release` or `reject` (and `hekma run close`); the "nothing to hold or refuse" reason stays for an observed Run known only from its telemetry, a revoked key and a Run opened without a key, when no Run beneath them reaches the proxy either (`lifecycle_target` reads the same reach as `hekma hold`, the Run and beneath it). The commands, runs and Control API pages say the same. 2026-12-11
- **With no hosting agent, a lifecycle verb's refusal says "pause/stop the agent that hosts it" with no command.**
  source_spec: docs-port findings item 32 (point 5 review, intent int-q6gcv0)
  summary: `run_verb_target` words its agent way out from the Run's `instance`; a Run with no hosting agent (a keyless root, an observed Run) has none, so the refusal ends "or pause the agent that hosts it, or end the Run with `hekma run close <run>`" and names an agent no command can reach. This predates the fix and was left as it was.
  evidence: `host` in `run_verb_target` (`crates/hekma-engine/src/domain/runs/verbs.rs`), the `None` arm. Found in review.
- **After #556, the docs said only `stop` and `drain` name `hekma run close`, gave the hold-family refusal only for a Run reached through its own Run Key, and said the lifecycle verbs act on any Run that owns no process.**
  source_spec: docs-port findings item 33 (points 1, 2, 3 and 6, docs only; intent int-hczvr7)
  summary: docs/commands.md, docs/runs.md and the CHANGELOG said only `stop` and `drain` name `hekma run close`; docs/control-api.md, the commands run-id row, the runs verb table note and the CHANGELOG and RELEASE_NOTES headings gave the hold-family refusal only for a Run reached through its own Run Key; docs/metering-proxy.md "Seeing it" and three RELEASE_NOTES entries (with their CHANGELOG pairs) said the verbs act on any Run with no process; docs/commands.md, docs/runs.md and RELEASE_NOTES gave "a child Run" unqualified as a Run with a wire path; the RELEASE_NOTES Selectors entry still said a child's calls cannot be acted on yet.
  evidence: read against `run_verb_target` in `crates/hekma-engine/src/domain/runs/verbs.rs` (every branch past the ended-Run check ends naming `hekma run close`, while a `resume` refused under a Run above that holds it gets `held_by_parent`'s refusal, which names that Run; only the keyed branch's "(a reject does not end the Run)" is particular to `stop` and `drain`), `lifecycle_target` and `reaches_proxy_below` in `crates/hekma-engine/src/domain/runs/dispositions.rs`, and `open_child_run` in `crates/hekma-engine/src/domain/runs/ops.rs` (a child takes its parent's `wire_path`), at main `82a992aa`.
  resolved: the pages, the CHANGELOG and RELEASE_NOTES say what the binary does. 2026-12-12
- **The set verbs' `--help` still gives "a child Run" unqualified as a Run with a wire path, and the hold-family refusal only for a Run reached "only through a Run Key".**
  source_spec: docs-port findings item 33 (points 2 and 6, the clap text; intent int-hczvr7)
  summary: `SET_VERB_AFTER_HELP` (`hekma agent stop|pause|resume|drain --help`) lists "(a child Run, a binding's Run, an announced client)" as Runs with a wire path, though a child of a self-reported agent has none, and says a Run "whose calls reach the proxy only through a Run Key is refused", though a keyless Run with a keyed Run beneath it gets the same refusal. The docs pages say both correctly since this round.
  evidence: `crates/hekma/src/lib.rs` (`SET_VERB_AFTER_HELP`). Found from code only; a code change, left out of the docs-only PR.
- **A keyless Run with a keyed Run beneath it is told to act on the calls made "with its Run Key (or the Run Key of a Run beneath it)", though it never held one.**
  source_spec: docs-port findings item 33 (point 2, the message text)
  summary: the keyed branch of `run_verb_target` words its way out for a Run that holds a key; a keyless parent reached only through a child's key reads as if it had one.
  evidence: `run_verb_target` in `crates/hekma-engine/src/domain/runs/verbs.rs` (the `reaches_proxy` branch). Re-run by the docs port on the CLI and the Control API.
- **The `drain` refusal's way out says "stop the agent that hosts it (`hekma agent drain <agent>`)".**
  source_spec: docs-port findings item 33 (point 4)
  summary: the word comes from `own_verb` ("stop" for `stop` and `drain`) and the command from `verb.as_str()`, so a `drain` refusal pairs the word "stop" with a `drain` command, on the wire-path, keyed and nothing-reaches branches alike. Older than #556.
  evidence: `run_verb_target` in `crates/hekma-engine/src/domain/runs/verbs.rs` (`own_verb` and `host`). Re-run by the docs port on a keyed, a grouping and a keyless Run, and over the Control API.
- **Three slips in what Hekma says: the new-Run-Key sentence of a release's qualifier, `reroute --off`'s words and two doc comments.**
  source_spec: docs-port findings item 32 (points 3, 4 and 6, intent int-jf9y6t)
  summary: on a Run whose own Run Key was revoked, `release` and `reroute --off` said calls made later with a new Run Key "are not held" while a hold still stood on the Run (a `reroute --off` leaves it) or on a Run above it (a `release` leaves it), which parks every call of the Run. `hekma reroute <run> --off` said "was already rerouted; nothing changed" with no reroute stored, and "rerouted" when it cleared one (`words.past`), and "had no reroute" was also false when a Run above reroutes the Run (the proxy uses the nearest reroute up the chain). The module header and `gate()`'s comment in `dispositions.rs` listed an `observed` Run among Runs with no Lease.
  evidence: `a_revoked_key_run_is_told_its_new_run_key_calls_are_held_while_a_hold_stands` failed with `this Run reaches the metering proxy by no wire path, Lease or active Run Key now, nor does any Run beneath it: the reroute clears what is stored. … calls made later with a new Run Key are not held` for a held Run; `reroute_off_says_the_reroute_was_cleared_or_that_there_was_none` failed with `Run run_… was already rerouted; nothing changed`. The doc comments are rustdoc and have no test.
  resolved: the qualifier names every hold or pause that stands after the verb on the Run, above it, or on the agent hosting it, each with its lift (`hekma release <run>`, `hekma agent resume <agent>`), and otherwise says no Operator hold or agent pause parks those calls (a budget `pause` stays with `still_parked`); `--dry-run` words what stands after the verb, and a set `release` or `reroute --off` words each row once the whole set has acted, through `Engine::disposition_qualifier`, which skips the planner's refusals so a Run still held from above is worded from what holds it now. `reroute --off` says `cleared its own reroute`, `had no reroute of its own; nothing changed` and `would clear its own reroute, if one is stored`, alone and in a set, names a Run above that still reroutes the Run, and the `--json` tokens stay. The module header and `gate()` state the observed Lease exception. 2026-12-11
- **A set `release --dry-run` words each Run's qualifier from the state before the set, so a Run is told a hold on another member stands.**
  source_spec: docs-port findings item 32 (point 3 review, intent int-jf9y6t)
  summary: the set `--dry-run` plans each member on the read-only engine from the state before any member acts, so a Run listed first is told "held too, by the hold on Run `<parent>`" though the same set releases that parent. The act re-words each row once the set has acted; the dry run does not. Left alone because the set planners are being reworked in another change.
  evidence: `plan_one` in `crates/hekma/src/cli/hold.rs` and `plan` in `crates/hekma-engine/src/domain/runs/dispositions.rs`. Found from code only.
- **A hold on a Run inside the agent (not its own Run) is not mentioned when the agent resumes.**
  source_spec: docs-port findings item 32 (point 2 review, intent int-fm79jv)
  summary: a resume of an agent words what parks its own Run only. An Operator hold on a Run inside the agent (a child opened under it) still parks that Run's calls, and the answer says nothing of it. Left as is: the ruling covers the agent's own Run, and `hekma run show` on the inner Run says it is held.
  evidence: `Engine::agent_parking` in `crates/hekma-engine/src/engine.rs` reads the agent's own Run only. Found from code only.
