+++
id = "int-x811vq"
kind = "intent"
title = "Deferred: A routed lifecycle verb prints the state from the host's post-commit Fleet read-back, not the ins..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-4-one-data-path-...~4#c5ad7f76"
+++

source_spec: spec-21-4-one-data-path-owner.md (independent review, finding 6) summary: A routed lifecycle verb prints the state from the host's post-commit Fleet read-back, not the instance the engine call returned. If that read-back fails after the change committed (a concurrent remove, a store error), the command exits non-zero although the start/stop applied; an agent that dies within the read-back window prints failed where the in-process CLI printed running. evidence: crates/hekma-host/src/control/routes.rs (read_back_show after start/stop/pause/resume); crates/hekma/src/cli/agent.rs (...

Deferred from: Deferred from: implementation of spec-21-4-one-data-path-owner (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
