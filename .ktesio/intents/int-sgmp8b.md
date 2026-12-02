+++
id = "int-sgmp8b"
kind = "intent"
title = "Handoff Mode and in-place upgrades"
created = "2026-12-02"
links = ["depends_on:int-m5twjf", "depends_on:int-6hyfnh"]
supersedes = ["int-nwr0ja"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-24-2-handoff-mode-and-in-place-upgrades.md#550b5605"
+++

Problem: The Shims exist (24-1), holds belong to their Runs (23-4), and the shared Metering Proxy listens on a sticky port (23-1) — but every restart of the Service Host still stops the world: SIGTERM drains and stops every Agent Instance (FR-41's only mode), a hekma self-update leaves the Operator to stop and restart the host by hand (every wire client sees refused connections, every held call's connection breaks without its typed answer), and nobody checks whether the service manager would kill the Shims with the host anyway. Handoff Mode — FR-55's rule that Runs survive the Service H...

Split into 2 parts with 15 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-2-handoff-mode-and-in-place-upgrades.md
