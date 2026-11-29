+++
id = "dec-rrg5ye"
kind = "decision"
title = "Change proposal: Technical Debt & Process Cleanup (Epic 11)"
created = "2026-11-29"
tags = ["bmad", "change-proposal"]
source = "_bmad-output/planning-artifacts/sprint-change-proposal-2026-09-10-cleanup.md#73211898"
+++

## 1. Issue Summary
The sprint's retrospectives produced 65 open action items across 7 epics. Most are diagnostic polish, test-gate additions, or documentation fixes — individually small but collectively a maintainability tax. The epic-6 retro proved that unowned deferrals have a zero completion rate across three+ epics. This proposal organizes them into 6 thematic stories within one cleanup epic, each sized for a single focused session.

## Story 11-6: Supervision & operations decisions (5 items, needs Islam)
| Item | Decision needed |
|---|---|
| AI-20 | PRODUCT DECISION: daemon/detach for durable cross-CLI supervision — build it or document the per-invocation model as intentional |
| AI-46 | (overlaps 11-3) engine-observed adoption stranding: clear stale base_url on adoption |
| AI-47 | HTTPS upstream support for engine-observed metering (v1 is HTTP-only) |
| AI-48 | Latent tracing exposure: confirmed safe (no subscriber in tree); document as a dependency-audit checkpoint |
| AI-36 | Dependabot vulnerabilities on main: review/triage |

**Owner:** Islam (product decisions) + dev (implementation where commissioned).

## 5. Recommended Approach
**Direct Adjustment** — add Epic 11 with 7 stories to the existing plan. Each story is a themed batch sized for one focused session; the fix-per-item is documented in the tables above. Execution order: 11-1 (engine) → 11-3 (memory) → 11-2 (config) → 11-5 (CI/docs) → 11-4 (docs) → 11-7 (process) → 11-6 (decisions).

Source: _bmad-output/planning-artifacts/sprint-change-proposal-2026-09-10-cleanup.md
