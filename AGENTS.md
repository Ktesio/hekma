# Agent Notes

Ktesio runs third-party AI agents like services — personal agents such as
Hermes Agent or OpenClaw, and coding agents such as OpenCode or GitHub Copilot
CLI — with runtime controls, config, memory wiring, token limits, and cost caps.
It was repositioned from a skills package manager; the legacy skill-manager
command surface was removed in v0.6.0. Planning runs through Ktesio Build
(moved from the BMAD Method on 2026-11-29): its records under `.ktesio/`
(intents with their acceptance checks, decisions) are **tracked in git** and
are the repo's open workflow record. The BMAD documents under `_bmad-output/`
(the PRD, `epics.md`, specs, retrospectives) stay tracked as the sources those
records link to. Treat both as real, versioned project files — keep them
current in the same changes that make them stale.

## Project mirror: Fibery

The project's tracking mirror is **Fibery** (Ktesio workspace → Product
Development → the **Hekma** Product): epics are Features, stories are Tasks,
and open deferred work lives under the "Hardening & Housekeeping Backlog"
feature. Names keep the BMAD numbering (`Epic N`, `Story N.M`). The
GitHub-issue mirror (`_bmad-output/implementation-artifacts/github_sync.py`)
was retired 2026-09-20 and the script refuses to run. From now on, every
epic, story, retrospective, and deferred item is mirrored to Fibery in the
same change that lands it in the repo. The Ktesio Build records are the
oracle (`ktb status`, `ktb recall`); Fibery reflects them.

When working here:

- Prefer the public docs in `README.md` and `docs/` for current, shipping
  behavior (the `kt agent` runner). Runner features land story by story;
  document each one in the same change that ships it.
- Before handing off code changes, run:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace --all-targets`
  - `python3 scripts/check_docs.py`
- At epic close, run the retrospective (`ktb-learn`, then `ktb-digest`) in
  the same closeout as the merge checklist — the retro is part of closing, not a later
  sweep (the 10/13/14 gap ran to a 2026-09-22 catch-up batch, and epic-13's
  missing retro broke epic-14's follow-through chain).
- A bare `cargo` uses the repo's MSRV pin (`rust-toolchain.toml` → Rust 1.96.1)
  while CI's latest-stable jobs run `cargo +stable` — and a version manager
  (mise/asdf) can override the pin via `RUSTUP_TOOLCHAIN`; see the Toolchain
  section of `docs/testing.md`.

## Durable engineering gates

Carried over from the retired project constitution; these hold across the
pivot and are re-ratified as the PRD and architecture records land:

- **CLI-first** — every feature is reachable via the `kt` CLI; output goes to
  stdout, diagnostics to stderr; all commands support `--help`/`--version`.
- **Test coverage MUST stay ≥ 95%** — enforced in CI by the `coverage` job:
  `cargo-llvm-cov` with nextest, workspace line coverage ≥ 95% (see the
  Coverage section of `docs/testing.md`). New code ships with tests.
- **Documentation currency** — update `docs/` and `README.md` in the same
  change as the code they describe; stale docs are treated as a bug.
- **Cross-platform** — Linux, macOS, and Windows; use path-agnostic std APIs.
- **Graceful degradation** — partial failures report a clear reason and a
  remediation, and do not abort the whole operation.

## Engineering patterns

Patterns the code and reviews are held to — new code follows them, and review
enforces them. Surfaced here from the retro record (Epic-11, items AI-18/19/21;
the authoritative wording lives in
`_bmad-output/implementation-artifacts/sprint-status.yaml`).

- **Surfaced, not silent (AI-18).** When an operation degrades, is skipped, or
  only partially applies, that fact must be VISIBLE on the surface the operator
  actually watches — a stderr note, a diagnostic, an honest `—` cell — never a
  silent `Ok`/`None` with the caveat recorded only in a comment. A diagnostic
  that only lives in a comment is a lie waiting to happen. Current exemplars (paths current as of 2026-09; if they move, follow the symbol names):
  the best-effort pause/resume qualifier note `pause`/`resume` emit to stderr
  (`note_if_best_effort` in `crates/hekma/src/cli/agent.rs`); orphan-adoption
  honesty in the engine (`hekma-engine` supervisor + ports record the
  exit-code-unavailable fact instead of pretending a clean read); and the
  Fleet cells' honest `—` absence token (`FleetEntry::METERING_SEED_CELL`)
  where a fabricated `0`/`$0.00` would lie.
- **Deferred-as-unreachable must be proven (AI-19).** A review claim that a
  defect is unreachable — and may therefore ship deferred — must be PROVEN
  across every shipped surface (CLI + library + cross-lifetime) at the same
  evidence bar as a test. Lesson: 1-5 Decision #4 (guaranteed pause with no
  in-memory handle = silent no-op) was reachable through ordinary CLI usage and
  only surfaced in story 1-6.
- **Away-mode / interruption recovery drill (AI-21).** When a session is cut
  off mid-work (subagent session limit, API stall): (1) VERIFY true state from
  disk via the local gates (`cargo fmt/clippy/test`, `check_docs` — they cost
  no model budget), not from memory of what was "about to happen"; (2) resume
  with that recovered context loaded; (3) author large files incrementally in
  small writes, so a cut-off loses minutes, not the artifact.
- **Two-pass review covers the release surface (AI-55).** The two-pass default
  (primary + independent adversarial pass) that Epic 3 scoped to
  money/ledger/enforcement/network code extends to PUBLIC RELEASE-SURFACE
  changes: version bumps, `RELEASE_NOTES.md`/changelog entries, and crates.io
  package metadata (description/keywords). A wrong ledger figure and a wrong
  one-line install command fail the same way — publicly, and hard to retract
  once `cargo publish` has run (the story 9-2 lesson: one proportionate pass
  nearly shipped a mis-described binary).
- **Resume interrupted subagents — never restart them (AI-57).** When a
  subagent run is cut off (usage limit, API error) after it may have written
  artifacts: (1) re-derive true state from the durable record (task tracker,
  ticked spec checkboxes, `git status`/diff, CI status) — never from the
  agent's claimed report; (2) resume the NAMED agent with an explicit
  "here is exactly where you stopped" briefing; (3) restarting from zero is
  the last resort, not the default. (The subagent-level sibling of the
  away-mode drill above: that one recovers the SESSION, this one recovers the
  AGENT's work.) Proven: story 3-2's rate-limit cutoff and story 9-2's review
  pass surviving a ~10-hour session interruption with zero rework.
- **Architecture corrections are draft-then-ratify (AI-58).** An
  architecture-decision correction follows three steps: (1) the architect
  drafts a COMPLETE proposal (all options concrete, trade-offs stated)
  touching ZERO real planning artifacts; (2) the human picks from the bounded
  options; (3) the agent applies the ratified choice verbatim to the real
  artifacts. Never edit the spine first and ask forgiveness after. Provenance:
  the AD-16 / Epic-8 re-scope (story 9-3 Part B, ratified 2026-07-14;
  `epics.md` + issue #95).

<!-- ktesio-build:begin (managed by `ktb init`) -->
## Ktesio Build

This repo runs on Ktesio Build. Use its skills and tools for all work here:

- Code changes (features, fixes, refactors): the `ktb-build` skill. Edit outside it only when the user asks for a one-off edit.
- Context: start from the ktesio `status` (its `next` says what to do) and `pack` tools, not broad repo reads (no MCP: `ktb <tool> --json`).
- Decisions: `recall` before deciding again, `record` what you decide.
- `ktb-shape` for a new product, big feature or broad goal (a release), `ktb-sync` after a pull or branch switch, `ktb-help` when unsure.
- Don't run other workflow frameworks (BMAD, SpecKit) here; `ktb-migrate` imports them.
<!-- ktesio-build:end -->
