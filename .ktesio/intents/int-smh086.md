+++
id = "int-smh086"
kind = "intent"
title = "Deferred: The Run snapshot is published copy-on-write, so a publish costs O(open Runs) pointer copies, and ..."
created = "2026-12-02"
supersedes = ["int-d8m3mh"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Run snapshot is published copy-on-wri... bde2a12f#84e179d4"
+++

source_spec: spec-21-2-runs-as-first-class-entities.md (Design Notes: the snapshot) summary: The Run snapshot is published copy-on-write, so a publish costs O(open Runs) pointer copies, and each engine process publishes its own (a child opened by a CLI engine reaches hekma serve's snapshot only when that host next reloads it, which nothing does yet). evidence: domain/runs/snapshot.rs (RunSnapshot::with), Registry::open (the one initial load). Trigger: story 21.4 (one data-path owner: the CLI routes writes through the host, so one writer publishes) and story 24.4 (O(changed entries) publish at scale).

Deferred from: implementation of spec-21-2-runs-as-first-class-entities (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
