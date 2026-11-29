+++
id = "int-vd9rnc"
kind = "intent"
title = "Deferred: The real-agent smokes' visible skip NOTES (both the HEKMA_TEST_REAL_AGENT_SMOKES=0 opt-out and th..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-15-1-acp-real-agent...#c580ec81"
+++

source_spec: spec-15-1-acp-real-agent-verification-opencode-hermes summary: The real-agent smokes' visible skip NOTES (both the HEKMA_TEST_REAL_AGENT_SMOKES=0 opt-out and the HEKMA_TEST_REAL_AGENT_TURNS unset skip) are eprintln'd but INVISIBLE under a plain cargo test run — libtest captures stderr of passing tests, so the surfaced-not-silent posture only shows under the documented --nocapture commands; testing.md now says so. evidence: Verification-gap reviewer (review round 1): turn_smokes_enabled/real_smokes_opted_out notes emit via eprintln; a plain harness run shows ... ok with no not...

Deferred from: Deferred from: three-layer review of spec-15-1 (2026-10-16)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
