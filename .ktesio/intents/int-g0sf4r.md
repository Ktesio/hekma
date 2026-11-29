+++
id = "int-g0sf4r"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — Success measures and counter-measures"
created = "2026-11-29"
supersedes = ["int-ab5deq"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: **SM-1 (north-star, ratified): Cross-agent operability** — 100% of core controls (lifecycle, config, memory, token limit, cost cap, interaction) behave identically across ≥2 structurally different Agents. Validates FR-5–FR-30. *Measurement basis ruled by Islam 2026-07-02: at v1, Hermes + the conformance kit's mock Adapter; fully measured at v1.x when the opencode Adapter ships.* `[FIXED]` (line 774)
ac2: **SM-2: Cost-cap efficacy** — 100% of runaway scenarios in the enforcement test suite trigger the configured Breach Action (a loud signal under `warn`, the action otherwise) within the latency bound. Validates FR-18–FR-23. (line 775)
ac3: **SM-3: Time-to-operate** — a competent Operator goes from install to a governed, running Hermes Agent (UJ-1) in ≤15 minutes using only Ktesio docs. Validates FR-1–FR-5, FR-20–FR-21, FR-28. `[ASSUMPTION: placeholder target.]` (line 778)
ac4: **SM-4: Embeddability proof** — binary: `kt` consumes only the public Embedding Interface, enforced in CI. Validates FR-31–FR-32. (line 779)
ac5: **SM-5: Adapter effort** — a developer produces a working Adapter for a new Agent within ≤1 person-day against contract docs + conformance kit. Validates FR-27, FR-30. `[ASSUMPTION: placeholder target.]` (line 780)
ac6: **SM-6: Time to attach** — an engineer turns an existing framework flow into a governed `wire` Run, with budgets and OTLP metrics, in ≤15 minutes using only Hekma docs. Validates FR-49–FR-52. `[ASSUMPTION: placeholder target.]` (line 783)
ac7: **SM-7: No Hekma-caused stops** — in the Service Host restart, upgrade and crash test suite, 0 Runs at any Control Depth are stopped, paused or blocked by anything NFR-9 does not list, 0 Metering Proxy connections are refused during an in-place upgrade or a socket-activated restart, and every call a restart or crash fails is a recorded retryable error (measured client-side for `wire` and `announced` Runs). Validates FR-55, NFR-9. (line 784)
ac8: **SM-8: Run-scale reads** — `hekma ps` and its Control API equivalent return their first page in <1s at 1M Runs (NFR-4). Validates FR-50, NFR-4. (line 785)
ac9: **SM-C1: Adapter catalog breadth.** More Adapters is *not* v1 success; uniformity of controls is. Counterbalances SM-1/SM-5 — resist shipping shallow Adapters to inflate the count. (line 788)
ac10: **SM-C2: Per-agent feature depth.** Surfacing every native capability of every Agent is explicitly not the goal (§8); counterbalances SM-3 pressure to "just expose the native thing." (line 789)
ac11: **SM-C4: Control Depth vanity.** The share of Runs at `supervised` is not a goal; low-friction attach at `wire` is worth more than forcing processes under Hekma. Counterbalances SM-6. (line 790)
ac12: **SM-C3: Estimate precision theater.** Do not chase cost-estimate precision into presenting estimates as actuals or blocking UX on reconciliation; honesty labels (FR-23) outrank precision. Counterbalances SM-2. (line 791)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
