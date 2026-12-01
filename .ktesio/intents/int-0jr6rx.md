+++
id = "int-0jr6rx"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-53: Run identity and key custody"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-53: Run identity and key custody/#00e5d178"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac192: FR-53: Run identity and key custody — Hekma can issue a Run Key to each Run, hold the real provider keys itself, and check calls for a valid identity under a per-Policy Scent-Check Mode.
ac193: FR-53: Announcing a Run through the Metering Proxy or the Control API (FR-52), or starting it as a supervised Agent Instance, issues a Run Key valid for the Run's life and revocable; only the announcing process (for a supervised Run, the... (line 605)
ac194: FR-53: The Run Key is the provider API key the agent holds: Hekma places it in the agent's API-key slot, and the Metering Proxy identifies the Run from it and swaps in the real provider key. Key custody is the default for a supervised Ru... (line 606)
ac195: FR-53: Scent-Check Mode is set per Policy: off checks nothing, shadow serves a call with no valid identity and records it as an unscented Anomaly, enforce refuses it with a typed response. The mode never changes how Breach Actions behave. (line 607)
ac196: FR-53: A Caller cannot lower the Scent-Check Mode, raise a ceiling, or loosen any other limit a Policy sets; it may only tighten them, and its labels never select a Policy (FR-60). (line 608)
ac197: FR-53: Run Keys and refresh credentials are secrets under FR-14. (line 609)
ac198: FR-53: The docs state the threat model: key custody keeps the provider key away from the agent process and its files; it does not contain a compromised agent, and a process that reaches a provider with other credentials is caught only by... (line 610)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 602)
