+++
id = "int-beqt2d"
kind = "intent"
title = "Story 2.4: Keep secrets out of everything"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want secret values referenced indirectly and never logged, echoed, or serialized unmasked, So that my API keys are safe by construction. (FR-14, NFR-6)

Part of Epic 2: Configure Any Agent One Way.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** config referencing `secret:NAME` with the env and 0600-file resolvers (AD-10) **When** the instance starts **Then** the resolved value reaches the adapter, lives only in a SecretString newtype whose Display/Debug redact, and is masked in effective-config output **And** a test proves secrets never appear in engine/CLI logs, event payloads, or `--json` output **And** machine-readable output includes a secret value only under an explicit `--reveal` acknowledgment (line 465)

Status: done
Story file: _bmad-output/implementation-artifacts/2-4-keep-secrets-out-of-everything.md
Full text: _bmad-output/planning-artifacts/epics.md (line 457)
