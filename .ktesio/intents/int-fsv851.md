+++
id = "int-fsv851"
kind = "intent"
title = "9: Retire the Legacy Skill-Manager CLI"
created = "2026-11-29"
links = ["depends_on:int-ahcnrw", "depends_on:int-71f8g8", "depends_on:int-1ymd6f"]
supersedes = ["int-bygcng"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: *Added 2026-07-13 via the correct-course workflow (`sprint-change-proposal-2026-07-13.md`). Islam-approved course correction to finish the pivot in the shipped binary. Independent of Epics 4–7; run before the first pivoted release. Supersedes Epic 8 Story 8-4 and re-scopes Story 8-1 / AD-16.* Complete the agent-runner pivot in the shipped `kt` binary so `kt --help` and behavior match the already-live repositioned README and `docs/`. Verified against `crates/kt/src/main.rs`: the skill-manager cluster (nine command handlers over `skills_sh/discovery/install_target/manifest/lockfile/git/skill`) is self-contained and unreachable from `cli/agent.rs` (imports only `error::Agent*` + `ui`) and `cli/self_update.rs` — a clean excision. `kt self-update` and its modules are kept (binary maintenance, FR-39; grandfathered in Story 1.1's AC).

Its stories are child intents this one depends on, with their acceptance checks held verbatim (4 checks across 3 stories).

Stories:
- int-ahcnrw: Story 9.1: Remove the legacy skill-manager command surface, modules, and tests
- int-71f8g8: Story 9.2: Reposition the top-level `kt` identity to the agent runner
- int-1ymd6f: Story 9.3: Reconcile the stale architecture and skill-manager docs (architect-owned)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 880)
