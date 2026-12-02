+++
id = "int-crrpcy"
kind = "intent"
title = "Governance conformance vectors — the portable, versioned decision artifact (FOUNDATION)"
created = "2026-12-01"
supersedes = ["int-kemcts"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-19-1-governance-conformance-vectors.md#b6618795"
+++

Problem: The first production Host enforces money at its own external choke point (D4's premise) and wants Hekma's budget/cost decision rules there, provably (FR-44, D5). Today those semantics live only in Rust code and Rust tests: a non-Rust Host cannot pin them, cannot prove its guard matches the engine, and cannot see a semantic change coming.

Acceptance checks:
ac1: Given the committed artifact, the verifier regenerates it from the engine's own evaluators and they are byte-identical; the .sha256 matches; sha256sum -c passes in CI.
ac2: Given any committed case, re-running the real evaluators reproduces the expected output exactly — decision order and latch-after state included.
ac3: Given a semantic change to an evaluator without regenerating the artifact, the byte-compare fails (mutation-drill: mutate locally, watch the test go red, revert).
ac4: Given the enforce_budget refactor, every pre-existing budget/cost/breach supervisor test passes UNCHANGED.
ac5: Given kt agent governance-vectors --json, stdout is byte-for-byte the canonical document and its SHA-256 equals the committed checksum.
ac6: Given handoff: the four house gates pass; coverage ≥ 95%; each of D5's seven rules is covered by ≥1 tagged case (asserted by test).

Status: done
Full text: _bmad-output/implementation-artifacts/spec-19-1-governance-conformance-vectors.md
