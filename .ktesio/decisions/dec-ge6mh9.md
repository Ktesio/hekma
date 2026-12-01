+++
id = "dec-ge6mh9"
kind = "decision"
title = "A released call closes as pass, a parked one stays held across the midnight roll"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/store/calls_sqlite.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Item 24 (metering, two-pass reviewed). A call released from a hold but in flight at a kill closed as `hold`/`crash` because `held_at` was never cleared; one parked across UTC midnight closed as `pass` because the daily roll (and the dead-owner absorption) copied open-call rows without `held_at`. Chosen: clear `held_at` when the call leaves its hold (a queued writer job after the release, in order behind the mark), so it closes as the in-flight call it is (`crash`, disposition `pass`, no hold_end); and carry `held_at` through the roll and absorption (older segments without the column read it as none). Rejected: a new column to remember "released" (a schema bump for a record whose normal-close twin carries `hold_end: released`, which a crash cannot know anyway). Tests: calls_sqlite.rs (released closes as pass; parked survives the roll; legacy segment absorbs).
