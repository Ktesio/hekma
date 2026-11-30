+++
id = "int-fd6h04"
kind = "intent"
title = "Deferred: The secret_revealed event is recorded by hekma agent config get --reveal (through Engine::note_se..."
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-2-key-custody.md...~4#e25749f4"
+++

source_spec: spec-22-2-key-custody.md (Ask First O10) summary: The secret_revealed event is recorded by hekma agent config get --reveal (through Engine::note_secret_revealed); an embedding application that calls reveal_secrets directly records nothing unless it calls note_secret_revealed first. evidence: engine.rs reveal_secrets is a read-only path (it runs on a read-only engine, which cannot write the event); the embedding docs name the call. Trigger: a Host that reveals keys through the facade.

Deferred from: From spec-22-2 (key custody, a preview) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
