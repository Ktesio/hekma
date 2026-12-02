+++
id = "int-c9nt6n"
kind = "intent"
title = "Deferred: Skip-arm-on-read-error in enforce_budget"
created = "2026-12-02"
supersedes = ["int-2pkk23"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Skip-arm-on-read-error in enforce_budget 3e6fe692#cf612d82"
+++

source_spec: spec-19-1-governance-conformance-vectors.md (review round 1, 2026-10-23) summary: Skip-arm-on-read-error in enforce_budget — a failed totals/cost read degrades to 0 and the decision runs on the fabricated total (a zero ceiling fires a breach on a fabricated 0 total). Pre-existing 3-2/3-3 degrade-to-zero semantics; story 19-1 review round 1 added the surfaced-not-silent diagnostic (the supervisor's enforcement breadcrumb names the instance + the degraded scope, decisions unchanged). Changing the DECISION (skipping the arm / failing closed on a degraded read) is a money-path behavior change deferred to its own story. evidence: crates/hekma-engine/src/domain/supervisor/usage.rs — the four surfaced_read sites in enforce_budget (the zero substitute flows into governance::GovernanceInput); the behavior pinned by a_failed_totals_read_surfaces_the_degradation_and_decides_on_the_zero (supervisor tests, via the cfg(test) totals_read_fault_names seam): breach fires exactly once with limit 0 / observed 0 on degraded reads, diagnostic surfaced. Trigger: a Host reports a misfire (a breach attributed to a read failure rather than real usage).

Deferred from: review round 1 of spec-19-1 (2026-10-23)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
