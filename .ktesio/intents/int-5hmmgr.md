+++
id = "int-5hmmgr"
kind = "intent"
title = "Deferred: on pull-request CI runs the proxy's added p99 latency read 34–108 ms (budget 10 ms) on about ha..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The perf-budgets proxy-latency gate flaps... 705b3262#cc913cf0"
+++

The perf-budgets proxy-latency gate flaps on pull-request runs. source_spec: docs-port findings items 25–26 (CI while landing the fixes, 2026-12-04) summary: on pull-request CI runs the proxy's added p99 latency read 34–108 ms (budget 10 ms) on about half the runs, on PRs that do not touch the proxy (#512, #513, #514, #516), and passed on a rerun of the same commit (0.2–1.3 ms). Every main push run passed (p99 0.3–1.8 ms). The p50 on failing runs is about twice main's, so the runners are slower or shared; a 100 ms-scale stall reaches the p99. evidence: runs 47240960146, 47240918654, 47257221783, 47272105005 (failed, then passed on rerun). Trigger: the next change to the perf harness or the CI runners; consider retrying the proxy run once, or gating p99 over two runs.

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
