+++
id = "int-9mj5qc"
kind = "intent"
title = "The Run Key in the API-key slot — key custody by default: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-22-2-key-custody.md@Tasks & Acceptance (2)/#0e02abc9"
+++

Part of: The Run Key in the API-key slot — key custody by default

Acceptance checks:
ac18: Given the docs, then docs/run-keys.md carries §10's threat-model text (adapted for final names only), custody is labeled preview — not yet supported, and no doc, release note or help text says or implies custody contains an agent, protects against same-user processes, or makes Hekma a sandbox (R2.16 + §11's gate: not "supported" until Islam's P1/P4/P7 rulings are in the spine and both stories' criteria pass in CI).
ac19: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed on the review's §7.3–§7.5 and this spec) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-2-key-custody.md (line 66)
