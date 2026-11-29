+++
id = "dec-fp3zya"
kind = "decision"
title = "Change proposal: Hardening & Consolidation (next sprint)"
created = "2026-11-29"
tags = ["bmad", "change-proposal"]
source = "_bmad-output/planning-artifacts/sprint-change-proposal-2026-09-10.md#0d829cb6"
+++

## 1. Issue Summary
The sprint that carried Ktesio from the pivot through contract v1, the embedding surface, and the
v0.7.0 publication is complete: 35/35 stories, 9/9 epics, zero backlog. The queue of deferred items
accumulated across epics 6–7 (recorded in `deferred-work.md` and the retro issues) now constitutes
the natural next sprint — but it has never been organized into an epic. Left unorganized, these
items share the fate AI-66 documented: unowned deferrals never land.

Evidence: #164 (fixture census grew to 5+ builders + 2 drains across the epic-7 suites alone), the
two allowlisted AD-12 stderr diagnostics (7-3's unclosed findings, also missing from
deferred-work.md until the epic review added them), the event-bus crash-window at-most-once
limitation with its deferred resync helper (7-2), and the subscriber-active overhead measured but
never budgeted (7-5).

## 3. Recommended Approach
**Option 1 — Direct Adjustment:** add Epic 10 (three stories) to the existing plan. Effort:
Medium. Risk: Low (all additive, no behavior change to shipped surfaces, full battery after each
story). Rollback: not applicable (nothing to revert). MVP review: not applicable (MVP shipped and
published).

Source: _bmad-output/planning-artifacts/sprint-change-proposal-2026-09-10.md
