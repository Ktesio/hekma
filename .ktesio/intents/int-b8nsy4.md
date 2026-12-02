+++
id = "int-b8nsy4"
kind = "intent"
title = "The Run Key in the API-key slot — key custody by default"
created = "2026-12-02"
links = ["depends_on:int-ydaprp", "depends_on:int-9mj5qc"]
supersedes = ["int-97v1nx"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-22-2-key-custody.md#4895edfd"
+++

Problem: Today the agent holds the real provider key. apply_config_mapping resolves every secret:NAME leaf and places the cleartext into the agent's environment, onto its argv (a Flag target — warn-only since AI-39) or into a rendered file inside its Agent Home (a File target); agent.* pass-through leaves go to the environment verbatim. Everything an agent prints, writes, uploads, commits or is tricked into revealing draws from what it was given. The child-environment allowlist that would fence this (17-2) is off by default, and its OS floor keeps HOME anyway — so a custodied agent woul...

Split into 2 parts with 19 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-2-key-custody.md
