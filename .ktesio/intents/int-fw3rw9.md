+++
id = "int-fw3rw9"
kind = "intent"
title = "Policies, the default Policy and the warn default"
created = "2026-12-08"
links = ["depends_on:int-jf30z1"]
supersedes = ["int-3rxyk1", "int-44fk27"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-3-policies.md#41394bff.9887157d"
+++

Problem: Budgets are per-instance config keys and nothing more. An Operator cannot set one ceiling for every Run a label names, cannot give wire Runs a Rate source, and the implicit Breach Action default — pause since story 3-2 — freezes a looping agent mid-task the Operator never opted into stopping (NFR-9's spirit; the 2026-10-30 FR-21 amendment). The default lives in code (BreachAction::default() via .unwrap_or_default() in resolve_token_budget/resolve_cost), so no surface can show or change it, and 21-9's labels_changed hook is a no-op with nothing to re-resolve.

Split into 1 parts with 15 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-3-policies.md at 7c0a48bf3af5
