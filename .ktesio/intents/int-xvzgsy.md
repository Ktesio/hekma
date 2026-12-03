+++
id = "int-xvzgsy"
kind = "intent"
title = "Deferred: Scent-Check behavior (off/shadow/enforce) does not exist"
created = "2026-12-03"
supersedes = ["int-qkpd53"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Scent-Check behavior (off/shadow/enforce)... 65f90f3e#03cd5b89"
+++

source_spec: spec-21-3-policies.md (Design Notes: Scent-Check in 21-3) summary: Scent-Check behavior (off/shadow/enforce) does not exist; 21-3 stores the field on every Policy row, resolves it through the tie order and refuses shadow/enforce at create/change with scent-unavailable. The modes take effect — and Q9's per-environment default is decided — with story 22.3, which never overwrites an Operator-edited default Policy. evidence: domain/runs/policy.rs (ScentCheckMode, the resolver's scent arm), registry_policy.rs (ScentUnavailable refusal); PRD §13 Q9 interim. Trigger: story 22.3. resolved: story 22-3 (the scent-unavailable refusal is gone and the modes act per call at the proxy: metering/proxy/forward.rs Scent-Check arm, WireError::UnscentedCall; Q9 decided as off, the default Policy seed untouched) 2026-12-01

Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
