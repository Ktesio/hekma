+++
id = "int-re46cp"
kind = "intent"
title = "Pin the estimate view's cumulative dollar cap and the bench resolution replay"
created = "2026-11-30"
paths = ["crates/hekma-engine/src/domain/runs/listing.rs"]
tags = ["coverage"]
+++

Problem: the estimate view's cumulative dollar block and the bench seed's resolution replay had no test that owned them with its own assert. The sibling headroom tests run against a policy that sets no cumulative dollar cap, so their absent-field asserts passed with or without the gate: swapping the caps, pricing the remaining figure against the Run's own subtree, going negative on a spent scope, letting the block through to a child row, or filing a default policy for a bare bench row all stayed green.

Acceptance checks:
ac1: `cargo test -p hekma-engine --lib headroom_prices_the_cumulative_dollar_cap_on_a_process_owning_row` passes — a process-owning row under a cap-setting resolution carries the cumulative dollar cap (not the per-run one), prices the remaining figure against the instance cumulative, saturates at zero on a spent scope, and a child row from the same resolution leaves both cumulative dollar fields absent while its own per-run dollars stay priced.
ac2: `cargo test -p hekma-engine --lib a_bench_row_with_a_resolution_replays_it_as_the_stored_run_policy` passes — a bench row's stored resolution is replayed as the Run's own policy row, and a row without a resolution writes no policy row (absent, never a default).

Scope: tests only, `crates/hekma-engine/src/domain/runs/listing.rs`. No production change.
