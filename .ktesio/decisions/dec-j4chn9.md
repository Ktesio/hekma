+++
id = "dec-j4chn9"
kind = "decision"
title = "Retire the four hand-written docs-port deferred intents for the imported ones"
created = "2026-12-03"
supersedes = ["int-63ehne", "int-343zj4", "int-y6an0n", "int-z8zf76"]
tags = ["history", "bmad"]
+++

The four deferred-work intents the docs-port reconcile session wrote by hand are retired in favour of the ones `ktb import --from bmad` made from the same entries in `_bmad-output/implementation-artifacts/deferred-work.md` (ktb 0.0.22). The imported ones hold each entry whole (summary, evidence, trigger, resolved line) and track the document for drift; the hand ones held a one-line summary.

Retired, with the imported record that replaces each:
- int-63ehne (retention task keeps its open-time diagnostic sink) -> int-q9hgb1
- int-343zj4 (reaper panic; resolved 2026-12-02, restating int-ay2mvs) -> int-haafny. The entry's `resolved:` line carries the fix: a panic in the poll, a delayed restart, the provider-host refresh or the reaper task reaches the diagnostic sink; a poisoned engine is said once and the reaper stops.
- int-y6an0n (released-then-rerouted call in flight at a kill closes as pass without hold_end rerouted) -> int-jk6cws
- int-z8zf76 (upgrade with a replaced binary, under systemd Type=simple or as container PID 1, untested) -> int-hbdsnq

Chosen by Islam on 2026-12-03 (import all, retire the hand copies), the same call as for the PRD requirement intents.
