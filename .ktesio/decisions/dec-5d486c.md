+++
id = "dec-5d486c"
kind = "decision"
title = "The retention pass runs wherever the engine runs, proxy or not"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/store/retention_task.rs", "crates/hekma-engine/src/engine.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 20, bullet 4. The retention pass ran only in the metering proxy's sweeper, so an engine with the proxy off, or whose proxy failed to bind, never compacted Runs or deleted calls files, while the docs say the Service Host does it at start and daily.

Ruling (default direction, unattended): the pass belongs to the engine. `store::retention_task::spawn` is started by `Engine::open_with_options` on the engine runtime whenever the engine owns the writer (not for a read-only engine), runs once at start and then every 86,400 seconds, and is aborted on engine drop. The proxy sweeper no longer carries it, so there is exactly one pass loop, and `ProxyDeps` lost its `calls_dir`. The pass function itself is moved unchanged (and its tests with it). The change is small, so the code was fixed rather than the docs. A changed window waits for the next pass (the next start, or within a day); the listing reads the stored window on every call so it follows at once. Docs say both.

Done: integration tests `an_engine_with_no_proxy_still_compacts_and_deletes_at_start` and `a_changed_window_waits_for_the_next_pass`; docs/architecture.md, runs.md, hosting.md, commands.md, control-api.md.
