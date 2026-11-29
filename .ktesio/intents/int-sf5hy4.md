+++
id = "int-sf5hy4"
kind = "intent"
title = "Story 2.1: Set configuration once, with deterministic layers"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want config layered as engine defaults < agent-kind defaults < instance config < invocation overrides, So that the same key always resolves predictably. (FR-11)

Part of Epic 2: Configure Any Agent One Way.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the same key set at kind level and instance level **When** the effective config resolves **Then** the instance value wins, every time, per the documented precedence (AD-9) (line 421)
ac2: **Given** a config write with an unknown key outside the pass-through namespace **When** validation runs at write time **Then** the write is rejected and the nearest valid key is suggested **And** all four layers are TOML and stored/read only through engine APIs (path authority) (line 424)

Status: done
Story file: _bmad-output/implementation-artifacts/2-1-set-configuration-once-with-deterministic-layers.md
Full text: _bmad-output/planning-artifacts/epics.md (line 413)
