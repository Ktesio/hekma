+++
id = "int-qvdp0t"
kind = "intent"
title = "Deferred: disposition_for (domain/runs/verbs.rs) maps those lifecycle verbs onto hold, release and reject o..."
created = "2026-12-12"
supersedes = ["int-86s13e"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hekma agent pause|resume|stop|drain <run ... d0f3dc53#d8503efb"
+++

hekma agent pause|resume|stop|drain <run id> still need a wire path on a Run that owns no process. source_spec: intent int-ryzd95 (found on the way) summary: disposition_for (domain/runs/verbs.rs) maps those lifecycle verbs onto hold, release and reject only for a Run with a wire path, so a Run reached only by its Run Key (a child of a self-reported agent) is refused there while hekma hold <run id> now works on it. docs/commands.md says a Run whose calls skip the proxy is refused for these verbs. evidence: crates/hekma-engine/src/domain/runs/verbs.rs (disposition_for, run_verb_target). Trigger: an Operator asking why agent pause <run id> is refused where hold works. update (2026-12-11, intent int-q6gcv0): the refusal now says the verb acts on a Run's calls only for a Run with a wire path and names hekma hold, release or reject for a Run reached by its Run Key; the verbs still do not act on such a Run, so the gap stays open.

Deferred from: From the docs-port findings, item 28.1 (int-ryzd95, 2026-12-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
