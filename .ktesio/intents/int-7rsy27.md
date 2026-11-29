+++
id = "int-7rsy27"
kind = "intent"
title = "Deferred: Integration test helpers (fake-manifest writer, dump polling, tree snapshotting in tests/memory.r..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: 5-1-attach-a-managed-fil...~4#7f359430"
+++

source_spec: 5-1-attach-a-managed-filesystem-memory-backing summary: Integration test helpers (fake-manifest writer, dump polling, tree snapshotting in tests/memory.rs) duplicate shapes already living in sibling integration files rather than a shared test-support utility. evidence: Same pattern grew per-file across registration/lifecycle/pause/interaction/logs/metering; each story copied the smallest shape it needed. Cost compounds across Epics 6–7 when manifest fixtures evolve (e.g. contract_version bumps touch N copies). Candidate: a tests/support/ module (or ktesio-conformance test-fix...

Deferred from: From Story 5-1 (managed filesystem Memory Backing) — three-layer review, 2026-08-23
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
