+++
id = "dec-9p82kq"
kind = "decision"
title = "Retention task: stops at shutdown, reports every failure, panic-safe"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/store/retention_task.rs", "crates/hekma-engine/src/engine.rs"]
tags = ["docs-port-findings"]
+++

Review follow-ups on the retention task (coordinator's rulings). Shutdown, handoff shutdown and upgrade shutdown abort the retention task before the proxy stops, so no pass runs beside the drain. Every failure of the pass reaches the diagnostic sink with a one-line remedy: unreadable windows, an unknown current calls file, an unlistable calls directory (drop_expired_segments now returns a Result), a failed deletion join, an unrecordable compaction total, and a panic (the pass runs as its own task and its JoinError is reported; the loop survives). "Once a day" is documented as about once a day while the host is awake, since the timer is monotonic. ended_run_cutoff takes u64 days to match ENDED_RUN_RETENTION_DAYS. "A changed window waits for the next pass" is pinned by a deterministic unit test over a real writer, not a sleep. Left as follow-ups: the diagnostic sink captured at open (`with_diagnostics`) and the pre-existing reaper panic gap.
