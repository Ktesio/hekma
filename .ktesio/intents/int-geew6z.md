+++
id = "int-geew6z"
kind = "intent"
title = "Deferred: Multi-engine edges the final review rated low, left for a follow-up"
created = "2026-12-02"
supersedes = ["int-kcqhgb"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Multi-engine edges the final review rated... 471604c3#f8294427"
+++

source_spec: spec-21-3-policies.md (independent review round 4 — READY with follow-ups) summary: Multi-engine edges the final review rated low, left for a follow-up. (1) A supervising engine that drains usage in the same tick just after another engine's raise evaluates against its stale cached ceiling and latches again; its reload re-check never releases latches, so that key stays latched for the Run (mostly under warn). (2) A policy-change job stamps its own fingerprint, which also covers another engine's change committed just before it, so that change's reload re-check is skipped (a raised block fence stays up, fail-closed; a lowering fires one call late). (3) The relaunch re-apply reads latches with unwrap_or_default(), so a read error skips re-applying a latched pause with no diagnostic. (4) The reload re-check lifts the fence before evaluating (a tiny window) and skips silently on a read error. (5) The fingerprint has one-second resolution, and its : and | separators could be ambiguous (practically unreachable). (6) A child priced at a stored Policy Rate keeps it after an instance cost.rate.* write. (7) With a degraded cache, block on an instance with no wire listener acts as warn. Tests: the L1 fingerprint test can pass across a second boundary even with its fix reverted, the N6 facade test does not pin its "nothing claimed, no event" branch, and the new supervisor tests leave a 10-minute fake_agent running when an assertion fails. evidence: domain/supervisor/usage.rs (relaunch re-apply, reload re-check), domain/registry_policy.rs (change job stamp, fingerprint). Trigger: the first multi-engine deployment (embedder plus host), story 21.6 (which reworks the re-arm), or any report of a latch that never re-fires.

Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
