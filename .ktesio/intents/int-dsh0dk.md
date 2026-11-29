+++
id = "int-dsh0dk"
kind = "intent"
title = "2.3: Inspect the effective config with per-value provenance"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/2-3-inspect-the-effective-config-with-per-value-provenance.md#3a124b16"
+++

As an Operator, I want to see exactly what will apply on next start and where each value came from, so that config debugging is never guesswork. (FR-13)

Acceptance checks:
ac1: AC-A (per-value provenance rendering + persisted snapshot at start). Given values set across multiple layers when I inspect the instance's effective config then every rendered value names its source layer (default / kind / instance / ove... (line 24)
ac2: AC-B (secrets masking seam — binds only from 2-4). And no secret-classified keys exist at this point in the epic; the masking requirement for effective-config output binds from the moment the secrets capability exists (FR-14 — story ... (line 26)
ac3: The source layer is rendered per value in the human table (AC-A — the FR-13 heart). kt agent config get <name> (2-1's full-map read, 2-2's table) gains a "Source" column showing each leaf's winning layer as its stable label (engine-def... (line 30)
ac4: The source layer is rendered in --json output (AC-A + AD-12 machine-readable). kt agent config get <name> --json writes a single JSON document to STDOUT and nothing else there: each leaf as { key, value, source } (source = the kebab-case... (line 32)
ac5: A persisted EffectiveConfig snapshot is written to the Agent Home at start (AC-A — AD-9 + AD-6). At start the engine ALREADY resolves the four layers into an [EffectiveConfig] (2-1) and applies the mapping (2-2) at supervisor::start_in... (line 34)
ac6: The snapshot is written at the SAME start seam the mapping is applied, and a write failure is honest (AC-A, AD-6). The snapshot write lands in supervisor::start_inner right after adapter::apply_config_mapping (~line 217) — the resolved... (line 36)
ac7: Snapshot lifecycle: overwritten every start (AC-A — the "what will apply on NEXT start" promise). Because the snapshot answers "what will actually apply on next start" (FR-13), it is REWRITTEN (overwritten in place) on EVERY successful... (line 38)
ac8: The 2-4 masking seam is left clean — ONE display path + ONE encode path (AC-B). Provenance rendering and the snapshot both route every value through a SINGLE display/serialize path so story 2-4 can make masking a surgical change: the h... (line 40)
ac9: Output discipline + honest scoping notes (AD-12). The "Source" column rides kt agent config get's STDOUT (part of the result table); --json is pure JSON on STDOUT. Any residual note stays on STDERR. The stale 2-1/2-2 "provenance arrives ... (line 42)

Status: done
Full text: _bmad-output/implementation-artifacts/2-3-inspect-the-effective-config-with-per-value-provenance.md
