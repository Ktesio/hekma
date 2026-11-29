+++
id = "int-p3tvgh"
kind = "intent"
title = "2.1: Set configuration once — with deterministic layers"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/2-1-set-configuration-once-with-deterministic-layers.md#a062a27b"
+++

As an Operator, I want config layered as engine defaults < agent-kind defaults < instance config < invocation overrides, so that the same key always resolves predictably. (FR-11)

Acceptance checks:
ac1: AC-A (deterministic precedence). Given the same key set at kind level and instance level when the effective config resolves then the instance value wins, every time, per the documented precedence (AD-9): engine defaults < agent-kind defa... (line 24)
ac2: AC-B (write-time validation + nearest-key suggestion). Given a config write with an unknown key OUTSIDE the pass-through namespace when validation runs at WRITE time then the write is rejected (nothing persisted) and the nearest valid ke... (line 26)
ac3: AC-C (TOML + path authority). And all four layers are TOML and stored/read ONLY through engine APIs (path authority) — no caller reads or writes a config file directly; the engine owns every path (AD-9, consistent with AD-6's path-auth... (line 28)
ac4: Precedence resolution is a PURE, exhaustively-tested function (AC-A). The core deliverable is a pure resolve(layers) -> EffectiveConfig function (no I/O): given the four ordered layers as parsed TOML maps, it folds them last-wins into a ... (line 32)
ac5: The resolver makes provenance TRACTABLE without rendering it (seam for 2-3). So that 2-3 (FR-13) can render "each value's source layer" and persist the EffectiveConfig snapshot WITHOUT re-architecting the resolver, resolve tracks, per re... (line 34)
ac6: Write-time validation rejects unknown keys with a nearest-valid-key suggestion (AC-B). Validation runs when a value is WRITTEN (e.g. kt agent config set <key> <value>), BEFORE anything is persisted — a rejected write leaves the instanc... (line 36)
ac7: The agent.* pass-through namespace is a first-class boundary (seam for 2-2). Keys under the reserved agent.* prefix are the escape hatch for agent-native extras (FR-12): they BYPASS unknown-key validation (delivered verbatim) and are NOT... (line 38)
ac8: The four layers are TOML, each with a defined source under path authority (AC-C, AD-9). The engine owns where every layer lives and is the ONLY reader/writer: (1) engine defaults — a static, engine-owned TOML (embedded constant or engi... (line 40)
ac9: Config lives as TOML files under path authority — NOT in SQLite (AC-C). SQLite remains the lifecycle/registry/Usage-Ledger store (AD-6); config does NOT move into it. This preserves AD-9's "TOML at every layer" literally and keeps the ... (line 42)
ac10: CLI surface: kt agent config set / get (FR-11, AD-12). kt agent config set <name> <key> <value> writes the key to the instance layer (validated per AC-B; rejected writes touch nothing and print the suggestion to stderr). kt agent config ... (line 44)
ac11: Output discipline + honest scoping notes (AD-12). Where 2-1 surfaces a value that a later story will enrich, it says so honestly on stderr, never fabricates: get output does NOT show source layers (a one-line stderr note may point to 2-3... (line 46)

Status: done
Full text: _bmad-output/implementation-artifacts/2-1-set-configuration-once-with-deterministic-layers.md
