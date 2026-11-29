+++
id = "int-vnenxz"
kind = "intent"
title = "Story 22.1: Run Keys — minting, hashing, refresh and revocation (FR-53, AD-22)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 22: Run Identity and Key Custody.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: `hk_run_` / `hk_ref_` / `hk_ann_` tokens: 256 bits from the OS CSPRNG, shown once, stored as SHA-256 hashes (the engine's std-only implementation) with 12-hex token ids. (line 1531)
ac2: Issued at supervised start and on announce; valid for the Run's life; revocation applies on the next call via the snapshot; optional rotation through the refresh credential bound to the announcing or launched process. (line 1533)
ac3: Tokens only through `Env` mappings, never in a URL, argv or file; the no-leak matrix extends to tokens. (line 1536)
ac4: Snapshot carries the hash → Run index; the authority matrix gains the Run Key, refresh and announce-scoped classes. (line 1538)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1530)
