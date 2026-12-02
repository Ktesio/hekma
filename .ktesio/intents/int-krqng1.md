+++
id = "int-krqng1"
kind = "intent"
title = 'Deferred: The capture-read refusals (Off refuses every capture read naming "log capture is off"'
created = "2026-12-02"
supersedes = ["int-76bgnv"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The capture-read refusals (Off refuses ev... 2793bffa#5d357384"
+++

source_spec: spec-17-4-export-for-ephemeral-hosts-outbox-and-log-capture-modes.md (cross-lifetime capture-mode read honesty) summary: The capture-read refusals (Off refuses every capture read naming "log capture is off"; Metadata refuses the attributed read naming --log-capture metadata) consult the ENGINE INSTANCE's own mode (Supervisor::log_capture_mode), so they hold same-lifetime (the serve host's engine, any embedder passing EngineOptions::log_capture). A SECOND engine on the same state root — the ordinary kt agent logs <name> CLI process — opens with the DEFAULT mode (full), so an off-hosted state root's log read answers SUCCESS + EMPTY instead of the refusal: honest absence fails cross-lifetime because the mode under which the spawn ran was never persisted (the off-mode spawn deliberately wrote no files, so there is nothing to derive the fact from — the outbox-seq rederive pattern has no analog here). evidence: crates/hekma-engine/src/engine.rs capture_read_refusal + the four guarded read methods (mode from inner.supervisor); crates/hekma-engine/tests/outbox_export.rs pins the refusal same-lifetime only. Closing it means persisting the engine-wide capture posture at host open (a new small state-root record written by EVERY serve open — including full, so a mode switch un-stales it — and read by the guard when the opening engine's own mode is the default) — a durable state-schema addition and a host-vs-CLI open distinction: an architecture decision (draft-then-ratify per AI-58), not a review patch. Trigger: a Host (or the retrospective) treats the cross-process empty-read as a defect against AI-18's "surfaced, not silent".

Deferred from: implementation of spec-17-4 (2026-10-19)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
