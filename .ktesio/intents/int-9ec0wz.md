+++
id = "int-9ec0wz"
kind = "intent"
title = "2.1: Set configuration once — with deterministic layers"
created = "2026-12-02"
supersedes = ["int-ew6g5y"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/2-1-set-configuration-once-with-deterministic-layers.md#f5d57b69"
+++

As an Operator, I want config layered as engine defaults < agent-kind defaults < instance config < invocation overrides, so that the same key always resolves predictably. (FR-11)

Acceptance checks:
ac1: AC-A (deterministic precedence). Given the same key set at kind level and instance level when the effective config resolves then the instance value wins, every time, per the documented precedence (AD-9): engine defaults < agent-kind defaults < Agent Home instance config < invocation overrides (later layers override earlier).
ac2: AC-B (write-time validation + nearest-key suggestion). Given a config write with an unknown key OUTSIDE the pass-through namespace when validation runs at WRITE time then the write is rejected (nothing persisted) and the nearest valid key is suggested.
ac3: AC-C (TOML + path authority). And all four layers are TOML and stored/read ONLY through engine APIs (path authority) — no caller reads or writes a config file directly; the engine owns every path (AD-9, consistent with AD-6's path-authority stance).

Status: done
Full text: _bmad-output/implementation-artifacts/2-1-set-configuration-once-with-deterministic-layers.md
