+++
id = "int-kx7xzq"
kind = "intent"
title = "Deferred: A Policy change's re-arm covers the POLICY trigger only"
created = "2026-12-02"
supersedes = ["int-nsj0gf"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A Policy change's re-arm covers the POLIC... 379cb047#e799bb1c"
+++

source_spec: spec-21-3-policies.md (Design Notes: the policy change job) summary: A Policy change's re-arm covers the POLICY trigger only; hekma budget and plain config-write raises re-arm with story 21.6 (which generalizes the same rule and clears matching fence reasons), and Selector set tokens on the Control API are 21.6's too — the CLI resolves a Selector locally today. evidence: registry_policy.rs::re_arm (the policy-change job); FR-60's budget-trigger sibling lands with 21.6. Trigger: story 21.6. resolved: story 21-6 (re_arm promoted to domain/runs/limits.rs, its rule the pure governance::re_armed_keys; the budget job and the config-write path call it; Selector set tokens on the Control API) 2026-11-12

Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
