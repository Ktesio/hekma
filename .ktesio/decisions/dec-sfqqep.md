+++
id = "dec-sfqqep"
kind = "decision"
title = "drift.cost_micros appears whenever the submission carries a cost"
created = "2026-12-01"
paths = ["docs/control-api.md"]
tags = ["docs-port-findings", "unattended"]
+++

Ruling (docs): `drift.cost_micros` appears whenever the newest submission carries a cost; `cached_tokens` drift only when both figures know them.

Finding: control-api.md said cost drift appears only when both figures know them. The code computes it whenever the submission has a cost, against the estimated cost (always known, possibly 0). That is the right product behaviour: an operator who submitted a confirmed cost wants the drift even when Hekma estimated nothing, which is exactly when the drift is largest. Hiding it would suppress the most useful case. No cost submitted means no dollar drift: Hekma never derives a reconciled dollar figure from its own Rate.

Decision: fix the docs. Pinned by `the_cost_drift_appears_whenever_the_submission_carries_a_cost`.
