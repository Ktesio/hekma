+++
id = "dec-ac9eww"
kind = "decision"
title = "Architecture: AD-17 — Coarse global locking is a recorded decision, with a bounded-work rule"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-17 — Coarse global locking is a r...#e9cc5250"
+++

- **Binds:** every engine operation; NFR-1, NFR-4; AI-63
- **Prevents:** the Epic-4 bug class recurring — an operation with no upper bound on its duration performed while every instance's every operation is serialized behind the same locks. Two independent CRITICALs (4-1's unbounded stdin write, 4-2's unbounded post-SIGKILL wait) walked into it separately *because the lock model was an implementation fact rather than a recorded decision*, so nothing told either story it was standing on a shared chokepoint.
- **Rule:** v1 serializes engine state behind **two** coarse mutexes in `EngineInner` — `Mutex<Registry>` (which owns the single rusqlite connection) and `Mutex<Supervisor>` — acquired registry-first and held for the whole synchronous operation, for ALL instances. That is ADOPTED for v1 (it makes the state machine and the ledger trivially race-free) with one binding constraint: **no operation whose duration scales with external state — filesystem tree size, file size, process behavior, network — may be added under these locks without an explicit bound.** New work either carries a bound (a deadline or byte cap, as `STDIN_WRITE_TIMEOUT` and `KILL_CONFIRM_TIMEOUT` do), or runs off-lock (as the attributed output-log tailer thread does), or is refused. Bounded single-entry metadata work (`create_dir_all` of one directory, a stat, a rusqlite read/write) is acceptable; recursive tree walks, whole-file reads of monotonically growing files, and waits on a process are not. The ~17 unbounded sites inventoried by AI-63(a) are recorded **debt, not licence** — no new story may cite them as precedent. The replacement model (per-instance locks vs an actor/dedicated-writer task per supervised process, with the global locks reduced to bookkeeping) is AI-63(b) and MUST be...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
