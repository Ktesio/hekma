+++
id = "int-pme2bf"
kind = "intent"
title = "Deferred: The engine notes a write raised ride back in the x-hekma-engine-notes header by TIME WINDOW, not ..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-4-one-data-path-...~3#8de5717a"
+++

source_spec: spec-21-4-one-data-path-owner.md (Design Notes: engine notes) summary: The engine notes a write raised ride back in the x-hekma-engine-notes header by TIME WINDOW, not by causation: a note another concurrent request (or the host's reaper) raised while a write ran is printed on that write's stderr too. The old in-process engine printed the same bytes (its own reaper ran during the command), so nothing is lost, but two concurrent commands can each see the other's note. evidence: crates/hekma-host/src/control/notes.rs (NoteTap captures every open request); the engine's diagnostic ...

Deferred from: Deferred from: implementation of spec-21-4-one-data-path-owner (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
