+++
id = "int-9g54rr"
kind = "intent"
title = "2.2: Map unified config to each agent's native mechanism"
created = "2026-12-02"
supersedes = ["int-jk1sx2"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/2-2-map-unified-config-to-each-agents-native-mechanism.md#517a7b1a"
+++

As an Operator, I want documented unified keys delivered into the agent's native config (files, env, flags) by its adapter, with agent-native extras under an explicit agent.* pass-through, so that I configure agents without learning per-agent formats. (FR-12)

Acceptance checks:
ac1: AC-A (documented unified key → native mechanism, both adapter kinds). Given a documented unified key (e.g. model selection) when the instance starts on the mock adapter AND on a manifest adapter in tests then the key lands in the agent's native mechanism per the adapter's mapping. The mapping mechanism is DECLARED by the adapter (the manifest adapter declares it in adapter.toml; the native/mock adapter declares it in code), and APPLIED at start (as the launch spec is built), so the SAME unified key resolves into whatever native shape each adapter declares — a config file entry, an environment variable, or a command-line flag — WITHOUT the operator learning the per-agent format.
ac2: AC-B (agent.* verbatim + unvalidated marking). Given keys under agent.* when the instance starts then they are delivered verbatim (the exact key-tail + value, no rewriting, no known-key validation — the 2-1 bypass) into the agent's native mechanism, and rendered as unvalidated in effective-config output. 2-2 delivers the verbatim placement AND the minimal unvalidated MARKER on agent.* leaves in kt agent config get; the full per-value source-layer rendering + the persisted snapshot remain 2-3.

Status: done
Full text: _bmad-output/implementation-artifacts/2-2-map-unified-config-to-each-agents-native-mechanism.md
