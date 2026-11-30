+++
id = "int-j9kbn2"
kind = "intent"
title = "Deferred: An engine-observed agent whose provider key Hekma does not hold is refused at start (AD-22, FR-19)"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-2-key-custody.md...~5#2a01e2fd"
+++

source_spec: spec-22-2-key-custody.md (Design Notes: the engine-observed refusal) summary: An engine-observed agent whose provider key Hekma does not hold is refused at start (AD-22, FR-19); one whose upstream is a local http gateway must opt out of custody (provider.custody = "off"), because a custodied key goes only over https. evidence: domain/supervisor/spawn.rs custody_start; 40 existing tests now hold a key with custody off. Trigger: Islam's answer to ledger item 29 (keep, narrow, or a grace release).

Deferred from: From spec-22-2 (key custody, a preview) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
