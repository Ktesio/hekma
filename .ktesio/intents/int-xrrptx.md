+++
id = "int-xrrptx"
kind = "intent"
title = "2.3: Inspect the effective config with per-value provenance"
created = "2026-12-02"
supersedes = ["int-9b6aha"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/2-3-inspect-the-effective-config-with-per-value-provenance.md#64cbc0d3"
+++

As an Operator, I want to see exactly what will apply on next start and where each value came from, so that config debugging is never guesswork. (FR-13)

Acceptance checks:
ac1: AC-A (per-value provenance rendering + persisted snapshot at start). Given values set across multiple layers when I inspect the instance's effective config then every rendered value names its source layer (default / kind / instance / override), AND a persisted EffectiveConfig snapshot with the same provenance is written to the Agent Home at start (AD-9). The provenance is rendered in BOTH kt agent config get <name> (human table) and kt agent config get <name> --json (machine-readable), sourced from the [SourceLayer](crates/ktesio-engine/src/domain/config.rs) 2-1 already records per leaf (no new resolver logic). The snapshot is a file in the Agent Home (AD-6: "effective-config snapshots are files inside the Agent Home — never blobs in the DB"), written at the SAME start seam 2-2 applies the mapping, carrying every resolved leaf's value + its source-layer tag.
ac2: AC-B (secrets masking seam — binds only from 2-4). And no secret-classified keys exist at this point in the epic; the masking requirement for effective-config output binds from the moment the secrets capability exists (FR-14 — story 2-4). 2-3 therefore renders + persists values UN-masked (there is no secret to leak — KNOWN_KEYS = ["model"], and a secret: value is an ordinary opaque string per 2-1/2-2). 2-3's obligation is to leave the rendering + snapshot so 2-4 hooks masking in cleanly: EVERY value's display goes through ONE render path (2-1's [ResolvedValue::display]) and the snapshot serialization goes through ONE encode path, so 2-4 makes exactly those two secret-aware. 2-3 MUST NOT fabricate a masking marker, resolve a secret: value, or build any secret machinery.

Status: done
Full text: _bmad-output/implementation-artifacts/2-3-inspect-the-effective-config-with-per-value-provenance.md
