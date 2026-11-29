+++
id = "int-d1ertx"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-53: Run identity and key custody"
created = "2026-11-29"
supersedes = ["int-g2g09k"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Announcing a Run through the Metering Proxy or the Control API (FR-52), or starting it as a supervised Agent Instance, issues a Run Key valid for the Run's life and revocable; only the announcing process (for a supervised Run, the process the Engine launched, including a relaunch under the Restart Policy) holds the refresh credential that rotates it, and a refresh from any other process fails. (line 605)
ac2: The Run Key is the provider API key the agent holds: Hekma places it in the agent's API-key slot, and the Metering Proxy identifies the Run from it and swaps in the real provider key. Key custody is the default for a supervised Run whose provider key is configured through Hekma; the real provider key never appears in the agent's environment, arguments or Agent Home. An agent that brings its own provider key, which Hekma does not hold, cannot be attributed on the wire: a `self-reported` adapter shows as `supervised (no wire)` (FR-49), and an `engine-observed` adapter has no viable Metering Source and is refused at start with a remediation (FR-19). Run Keys never travel in a URL. (line 606)
ac3: Scent-Check Mode is set per Policy: `off` checks nothing, `shadow` serves a call with no valid identity and records it as an unscented Anomaly, `enforce` refuses it with a typed response. The mode never changes how Breach Actions behave. (line 607)
ac4: A Caller cannot lower the Scent-Check Mode, raise a ceiling, or loosen any other limit a Policy sets; it may only tighten them, and its labels never select a Policy (FR-60). (line 608)
ac5: Run Keys and refresh credentials are secrets under FR-14. (line 609)
ac6: The docs state the threat model: key custody keeps the provider key away from the agent process and its files; it does not contain a compromised agent, and a process that reaches a provider with other credentials is caught only by FR-54, best-effort. (line 610)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
