+++
id = "int-46z28x"
kind = "intent"
title = "Deferred: The release clears KID's own hold, and KID stays held because a Run above still holds it"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hekma release KID under a still-held ance... e1d18166#a9ec6ec1"
+++

hekma release KID under a still-held ancestor says "released" while KID stays held (review of PR #513; not fixed). source_spec: docs-port findings item 25, review of PR #513 summary: The release clears KID's own hold, and KID stays held because a Run above still holds it; the CLI answer and the Control API outcome carry only the reasons left, with no note naming the ancestor (AI-18). evidence: crates/hekma-engine/src/domain/runs/dispositions.rs (DispositionOutcome), crates/hekma/src/cli/hold.rs. Trigger: the next disposition-surface change; add the holding ancestor to DispositionOutcome and print it as a note.

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
