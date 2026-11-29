+++
id = "int-k7tmz5"
kind = "intent"
title = "ACP 100%: real-agent verification for OpenCode + Hermes under the acp kind"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-15-1-acp-real-agent-verification-opencode-hermes.md#c979fb5c"
+++

Problem: The builtin acp kind (epic-14) is proven against the contract twin (fake_acp_agent) and one real agent (hermes-acp, run here: the existing smoke passes), but opencode — which ships a native ACP server since v2 (opencode acp, verified live: initialize → session/new → full prompt turn in ~4s against a free model) — has NO real-agent proof and is still documented as "paper-validated, manifest-adapter only". "ACP works 100% and fully supports OpenCode & Hermes" is therefore not yet an evidenced claim.

Acceptance checks:
ac1: Given opencode v2.0.28 on PATH, when running cargo test -p hekma-engine --test acp_lifecycle real_, then the opencode and hermes smokes pass and gemini's failure (if logged out) is its documented env-shaped verdict.
ac2: Given HEKMA_TEST_REAL_AGENT_TURNS=1, when both turn smokes run, then each completes a full prompt turn through the engine with the reply retained in the log and a clean stop, within the bounded window.
ac3: Given the turn env unset, when the suite runs, then the turn smokes visibly skip and no model call is made.
ac4: Given the full local battery (fmt/clippy/test workspace, check_docs) with HEKMA_TEST_REAL_AGENT_SMOKES=0, then everything is green (CI-equivalent posture).
ac5: Docs: every validation claim in docs/agents.md names its pin and evidence; no claim without a run behind it.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-15-1-acp-real-agent-verification-opencode-hermes.md
