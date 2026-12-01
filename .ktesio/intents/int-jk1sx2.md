+++
id = "int-jk1sx2"
kind = "intent"
title = "2.2: Map unified config to each agent's native mechanism"
created = "2026-12-01"
supersedes = ["int-4qtstn"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/2-2-map-unified-config-to-each-agents-native-mechanism.md#fcda077a"
+++

As an Operator, I want documented unified keys delivered into the agent's native config (files, env, flags) by its adapter, with agent-native extras under an explicit agent.* pass-through, so that I configure agents without learning per-agent formats. (FR-12)

Acceptance checks:
ac1: AC-A (documented unified key → native mechanism, both adapter kinds). Given a documented unified key (e.g. model selection) when the instance starts on the mock adapter AND on a manifest adapter in tests then the key lands in the agent... (line 24)
ac2: AC-B (agent.* verbatim + unvalidated marking). Given keys under agent.* when the instance starts then they are delivered verbatim (the exact key-tail + value, no rewriting, no known-key validation — the 2-1 bypass) into the agent's nat... (line 26)

Status: done
Full text: _bmad-output/implementation-artifacts/2-2-map-unified-config-to-each-agents-native-mechanism.md
