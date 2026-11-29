+++
id = "int-33w2y6"
kind = "intent"
title = "Deferred: Adoption resolves liveness and exit codes via TWO INDEPENDENT reads of the same manifest file"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-3-exit-code-clas...~2#16e24e24"
+++

source_spec: spec-18-3-exit-code-classes.md (review round 1, 2026-10-24 — item D1) summary: Adoption resolves liveness and exit codes via TWO INDEPENDENT reads of the same manifest file — adapter_launch_facts is called twice in the adoption path (once for the liveness resolution, once for the classes), so a manifest rewritten between the two reads yields MIXED-GENERATION supervision (liveness from generation A, exit codes from B) for the adopted instance's lifetime. The fix is a read-once resolver variant that resolves every declared section from ONE parsed document — it touches the t...

Deferred from: Deferred from: review round 1 of spec-18-3 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
