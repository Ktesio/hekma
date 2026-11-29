+++
id = "int-2e1ams"
kind = "intent"
title = "Deferred: Attach/detach vs start TOCTOU"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: 5-1-attach-a-managed-fil...#31d43478"
+++

source_spec: 5-1-attach-a-managed-filesystem-memory-backing summary: Attach/detach vs start TOCTOU — the backing row read/write and the supervisor's start-path snapshot are not mutually atomic (attach landing between a start's backing read and spawn; detach clearing the row after the read but before launch), and the terminal-state guard's check is separate from the row write. evidence: Real windows under AD-17's ADOPTED coarse two-mutex model (registry-lock-only attach was the ratified Task 4.4 design); consequences are bounded (a started agent with an injected dir whose row then vanishes...

Deferred from: From Story 5-1 (managed filesystem Memory Backing) — three-layer review, 2026-08-23
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
