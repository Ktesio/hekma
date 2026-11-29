+++
id = "int-kcqhgb"
kind = "intent"
title = "Deferred: Multi-engine edges the final review rated low, left for a follow-up"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-3-policies.md (i...#5e6ba9d6"
+++

source_spec: spec-21-3-policies.md (independent review round 4 — READY with follow-ups) summary: Multi-engine edges the final review rated low, left for a follow-up. (1) A supervising engine that drains usage in the same tick just after another engine's raise evaluates against its stale cached ceiling and latches again; its reload re-check never releases latches, so that key stays latched for the Run (mostly under warn). (2) A policy-change job stamps its own fingerprint, which also covers another engine's change committed just before it, so that change's reload re-check is skipped (a rai...

Deferred from: Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
