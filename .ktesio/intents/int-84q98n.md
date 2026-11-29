+++
id = "int-84q98n"
kind = "intent"
title = "6.2: Run the real Hermes Agent under Ktesio lifecycle"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/6-2-run-the-real-hermes-agent-under-ktesio-lifecycle.md#131d2c97"
+++

As an Operator, I want to register, start, stop, and (per its declaration) pause the real NousResearch Hermes Agent, So that the flagship agent is governed like any other. (FR-28 lifecycle half)

Acceptance checks:
ac1: Given the ktesio-adapters-hermes native adapter with a per-OS Capability Declaration When I register and start a Hermes instance Then Hermes launches through its gateway model with unified config mapped to its native mechanism, transitio... (line 34)
ac2: DC-1 (native launch resolution — the ONE engine behavior change). A native kind may now carry a launchable StartLaunch. builtin::native_launch(kind) -> Option<StartLaunch> returns the code-declared launch; adapter/mod.rs threads it: re... (line 42)
ac3: DC-2 (HermesAdapter declared shape — CP-a ratified). In ktesio-adapters-hermes/src/lib.rs: kind() == "hermes"; capabilities Pause BestEffort on {Linux, Macos, Windows} (never signal-pause — Hermes has no freeze mechanism; the engine'... (line 43)
ac4: DC-3 (wiring + dependency edge, AD-2-clean). Root [workspace.dependencies] gains ktesio-adapters-hermes = { path = "crates/ktesio-adapters-hermes", version = "0.1.0" } (first internal normal edge beyond engine/adapter-api); crates/ktesio... (line 44)
ac5: DC-4 (model key: silent no-op, Decision 6). Hermes model switching is the hermes model CLI (env support unverified) → NO mapping for model. An operator-set model on a hermes instance is delivered nowhere (documented no-op); proven by a... (line 45)
ac6: DC-5 (agent.* pass-through stays free.) No new reserved keys, no manifest-schema change, CONTRACT_VERSION stays "0.4.0" (code-declared native surface; no schema delta).
ac7: DC-6 (Epic-1 lifecycle AC pass matrix — the AC's "every Epic 1 AC" clause, made concrete). Against --kind hermes end-to-end: FR-4 register+start→running (standard transitions registered→starting→running, events recorded); FR-5 st... (line 47)
ac8: DC-7 (sandboxed, network-free — the AC's isolation clause). No network anywhere: the "real Hermes" binary in tests is a PATH shim — the fake_agent binary COPIED to <tmp>/hermes<EXE_SUFFIX> (fs::copy preserves perms) — because fake_... (line 48)
ac9: DC-8 (HERMES_HOME delivery honesty). Filesystem-backed hermes instance receives env HERMES_HOME=<managed dir> (dump-proven, argv-proven); an UNBACKED hermes instance receives NO HERMES_HOME (Hermes falls back to its own default chain —... (line 49)
ac10: DC-9 (docs currency, same change). docs/architecture.md :21 final sentence (reserved-skeleton phrasing → hermes is the first launchable native adapter); docs/commands.md :29 (mock scoping sentence gains hermes-as-launchable-native); re... (line 50)

Status: done (implementation PR #144 / 58d5a70; BMAD review pass complete 2026-08-30 — all gates green, findings triaged clean)
Full text: _bmad-output/implementation-artifacts/6-2-run-the-real-hermes-agent-under-ktesio-lifecycle.md
