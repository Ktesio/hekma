+++
id = "int-4qtstn"
kind = "intent"
title = "2.2: Map unified config to each agent's native mechanism"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/2-2-map-unified-config-to-each-agents-native-mechanism.md#3c1bb8b9"
+++

As an Operator, I want documented unified keys delivered into the agent's native config (files, env, flags) by its adapter, with agent-native extras under an explicit agent.* pass-through, so that I configure agents without learning per-agent formats. (FR-12)

Acceptance checks:
ac1: AC-A (documented unified key → native mechanism, both adapter kinds). Given a documented unified key (e.g. model selection) when the instance starts on the mock adapter AND on a manifest adapter in tests then the key lands in the agent... (line 24)
ac2: AC-B (agent.* verbatim + unvalidated marking). Given keys under agent.* when the instance starts then they are delivered verbatim (the exact key-tail + value, no rewriting, no known-key validation — the 2-1 bypass) into the agent's nat... (line 26)
ac3: The mapping is a first-class, adapter-DECLARED contract (AD-9 + Adapter Contract). A unified key does not map itself — the ADAPTER declares how each documented unified key becomes native. For a manifest adapter this is a NEW declarativ... (line 30)
ac4: Three native delivery targets: config FILE, ENV vars, CLI FLAGS (FR-12 verbatim mechanisms). The mapping resolves each unified key to exactly one of three native mechanisms: (a) a config FILE — the engine renders a native config artifa... (line 32)
ac5: The mapping is APPLIED at start, from the resolved effective config, at ONE seam (AD-9 "start resolves…"). At start the engine ALREADY resolves the four layers into an [EffectiveConfig] (2-1) — 2-2 threads that resolved config into l... (line 34)
ac6: agent.* pass-through is delivered verbatim through the SAME mapping seam, but bypasses known-key mapping (AC-B, 2-2 consumes 2-1's seam). A resolved leaf under agent.* (2-1's [PASS_THROUGH_PREFIX]) is delivered to the native mechanism VE... (line 36)
ac7: agent.* leaves are rendered as "unvalidated" in effective-config output — the MINIMAL 2-3 seam (AC-B). kt agent config get (2-1's read) marks each agent.* leaf as unvalidated (a per-row marker / annotation), so the operator sees which ... (line 38)
ac8: Both adapter kinds prove the mapping in tests (AC-A — the non-negotiable coverage). The mapping is proven end-to-end on BOTH kinds, mirroring FR-12's "reference Adapter and a mock second Adapter": (1) the MOCK/native adapter — the en... (line 40)
ac9: Output discipline + honest scoping notes (AD-12). The agent.*-unvalidated marker rides kt agent config get's STDOUT (part of the result table); any note pointing to 2-3 for full provenance stays on STDERR (2-1's existing CONFIG_PROVENANC... (line 42)

Status: done
Full text: _bmad-output/implementation-artifacts/2-2-map-unified-config-to-each-agents-native-mechanism.md
