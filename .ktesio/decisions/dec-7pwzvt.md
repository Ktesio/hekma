+++
id = "dec-7pwzvt"
kind = "decision"
title = "Architecture: AD-15 — Lifecycle state machine is data"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-15 — Lifecycle state machine is data#75878bff"
+++

- **Binds:** FR-5..9; PRD Glossary states (ratified: `registered starting running paused stopping stopped failed`)
- **Prevents:** transition logic duplicating across commands and drifting per adapter.
- **Rule:** one transition table (state × command → state | error) in engine core, exhaustively unit-tested; every transition emits the AD-14 event with prior state, new state, cause, timestamp. Restart Policy executor: exponential backoff 1s base, ×2, 60s cap; crash-loop stop after 5 consecutive failures — all per-instance configurable.
- **Amended 2026-09-30:** see *Amendments (2026-09-30)* after AD-20.

```mermaid
stateDiagram-v2
    [*] --> registered: register
    registered --> starting: start
    starting --> running: adapter ready
    starting --> failed: launch error
    running --> paused: pause / breach(pause)
    paused --> running: resume
    running --> stopping: stop / breach(stop)
    paused --> stopping: stop
    stopping --> stopped: exited
    stopping --> failed: force-kill timeout
    running --> failed: crash detected
    failed --> starting: restart policy / start
    stopped --> starting: start
    stopped --> [*]: unregister
    failed --> [*]: unregister
```

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
