+++
id = "int-hs3tkm"
kind = "intent"
title = "3.4: Observe usage when the agent can't report it"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-4-observe-usage-when-the-agent-cant-report-it.md#430968af"
+++

As an Operator, I want engine-observed metering for agents with no usage accounting, so that governance never depends on the agent's cooperation. (FR-19 engine-observed half)

Acceptance checks:
ac1: AC-A (verbatim — a loopback forward listener + base_url injection; observed usage lands within the flush bound). Given an adapter declaring engine-observed when the instance starts then the engine runs a loopback-only HTTP forward list... (line 26)
ac2: AC-B (verbatim — the listener binds loopback only and refuses external interfaces). And the listener binds loopback only and refuses external interfaces. This is the SECURITY invariant of this story (and why it is safe to intercept the... (line 30)
ac3: AC-C (verbatim — a manifest adapter with neither source viable remains rejected at registration). And a manifest adapter with neither source viable remains rejected at registration (regression guard on FR-19's hard line). This is a REG... (line 34)
ac4: The second UsageSource impl feeds the SAME ingest_usage choke point — greenfield is only the listener + the OpenAI parse (AC-A — AD-7, AD-1; the story's efficiency crux). The 3-1 [UsageSource](crate::ports::UsageSource) port was DELI... (line 40)
ac5: The loopback forward listener is the greenfield core (AC-A, AC-B — AD-7 v1 definition). The one genuinely new subsystem: an engine-owned per-instance HTTP forward proxy. Record its shape precisely (the load-bearing mechanism): (a) BIND... (line 42)
ac6: base_url injection rides the existing adapter config-mapping (AC-A — AD-9, story 2-2; FR-12). The engine does not modify the agent; the ADAPTER points the agent at the listener. Record the injection path: the engine computes the loopba... (line 44)
ac7: A metering_source-driven branch selects the ingestion source at spawn (AC-A — AD-7, AD-15). The supervisor already resolves + carries metering_source on Supervised (supervisor.rs:197, resolved at :325/:1112 via registry.metering_source... (line 46)
ac8: Observed usage is honestly labeled an ESTIMATE, tagged engine-observed (AC-A — AD-8, FR-23, FR-19; the honesty posture). The metering_source on every observed UsageEvent is engine-observed (stamped by ingest_usage, surfaced in Fleet de... (line 48)
ac9: The listener HTTP dependency + the tokio net feature (AC-A, AC-B — AD-13, NFR-8; CROSS-OS, NOT backends/). The forward listener needs async HTTP networking. Record the dependency Decision precisely (NFR-8 "lean deps; new deps architect... (line 50)
ac10: CONTRACT_VERSION is UNCHANGED at 0.3.0 — no bump (AC-C — AD-2, AD-3, FR-30; the contract finding). Determine + FLAG: does adding the engine-observed source touch the published Adapter Contract surface in ktesio-adapter-api? Finding: ... (line 52)
ac11: Output discipline + honest scoping notes (AC-A, AC-B — AD-12, NFR-5, NFR-7 — the forward-reference hygiene). The observed usage totals + the engine-observed Metering Source ride STDOUT (Fleet detail, --json) exactly as 3-1's self-rep... (line 54)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-4-observe-usage-when-the-agent-cant-report-it.md
