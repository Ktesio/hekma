+++
id = "int-b4ymj6"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-60: Policies"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-60: Policies/#caf77959"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac227: FR-60: Policies — The Operator or Host can set standing limits for every Run a Selector matches, now and later.
ac228: FR-60: Policies are created, listed, changed and deleted through the CLI and the Control API; every change is an event. (line 669)
ac229: FR-60: A limit set explicitly on an Agent Instance (any FR-11 layer, including the FR-21 upgrade write) or on a Run through hekma budget outranks every Policy; matching Policies, then the default Policy, fill only what is unset. A limit ... (line 670)
ac230: FR-60: A Policy applies to current and future Runs its Selector matches. When several match one Run, each limit is resolved on its own: the most specific Selector wins, where Selector A is more specific than B when A's terms are a strict... (line 671)
ac231: FR-60: The default Policy sets no ceiling, Breach Action warn, and the environment's default Scent-Check Mode (§13 Q9; seeded off until Q9 is decided); the Operator can change it. (line 672)
ac232: FR-60: A Policy change takes effect for every matched current Run at once: a ceiling lowered below a Run's usage breaches immediately, and a raised ceiling re-arms the Run's breach latch (§13 Q11 interim). (line 673)
ac233: FR-60: When a matched Policy's Breach Action is not available at a Run's current Control Depth, that Run executes warn for that ceiling and carries an Anomaly naming the depth and the Policy; the action takes effect if the Run's depth la... (line 674)
ac234: FR-60: Policy Selectors match only labels the Operator or Host bound (through configuration, a Run Key, a Metering Proxy endpoint, or the Operator-only label verb and its Control API call, FR-49), never labels a Caller set, so a Caller c... (line 675)
ac235: FR-60: Versioned policy-as-data, canary rollout and audit are later work (theme D). (line 676)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 666)
