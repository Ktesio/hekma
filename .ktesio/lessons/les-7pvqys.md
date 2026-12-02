+++
id = "les-7pvqys"
kind = "lesson"
title = "Per-call hot-path work ships with its measured cost; a perf gate's load stays below capacity"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/store/**", "crates/hekma-engine/src/metering/proxy/**", "crates/hekma-engine/examples/perf-budgets.rs"]
tags = ["perf", "hot-path"]
source = "_bmad-output/implementation-artifacts/epic-23-retro-2026-12-01.md"
+++

What went wrong: 23-2 added 80-165 us of uncached work to the store writer's close job for every proxied call. Nobody measured it; two weeks later proxy p99 read 75-86 ms against the 10 ms gate, and the once-retry failed too. Separately, the open-loop --proxy scenario offered about 14k calls/s against a writer that records 6-8k/s, so the gate measured back-pressure and spiked on loaded runners.
Do instead: time the added per-call work (unit test or bench) and write the microseconds and budget into the spec. Pace a latency gate below the measured capacity and gate saturation separately.
Example: note_call_activity 82 -> 2.9 us after a8e8edbf; the proxy scenario paced at 3,000 calls/s in 17acf650.
