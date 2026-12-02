+++
id = "int-88s68r"
kind = "intent"
title = "Deferred: No public surface submits usage to a child Run"
created = "2026-12-02"
supersedes = ["int-evhqwp"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@No public surface submits usage to a chil... dfbc7297#9ac04934"
+++

source_spec: spec-21-2-runs-as-first-class-entities.md (Design Notes: child usage before 23.1) summary: No public surface submits usage to a child Run; the pipeline evaluates any Run's ancestor chain, but only engine tests attribute usage to a child (Supervisor::commit_run_usage, cfg(test)). A Host's child Runs therefore carry ceilings and cascade, but meter nothing until attributed calls exist. evidence: domain/supervisor/runs.rs (commit_run_usage); the readiness ruling scoped 21.2 to registry, rollup and cascade bookkeeping. Trigger: story 23.1 (the shared proxy attributes calls by run identity) — route attributed usage through the same pipeline job.

Deferred from: implementation of spec-21-2-runs-as-first-class-entities (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
