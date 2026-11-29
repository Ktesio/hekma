+++
id = "int-eykrdm"
kind = "intent"
title = "Skip-note visibility: uncaptured stderr notes for the real-agent smokes (fd-2 direct write)"
created = "2026-11-29"
tags = ["bmad", "type-bugfix", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-16-1-skip-note-visibility.md#a5026965"
+++

Problem: The real-agent smoke tests' skip NOTES (the HEKMA_TEST_REAL_AGENT_SMOKES=0 opt-out note, the HEKMA_TEST_REAL_AGENT_TURNS unset note, and the binary-absent turn-skip notes in crates/hekma-engine/tests/acp_lifecycle.rs) are eprintln!'d — but libtest CAPTURES the stderr of passing tests, so under a plain cargo test run the notes are invisible: the surfaced-not-silent posture (AI-18) only shows under the documented --nocapture invocations (the 15-1 review's deferred finding; testing.md currently discloses the limitation).

Acceptance checks:
ac1: Given a plain cargo test -p hekma-engine --test acp_lifecycle real_ with a real binary present but the turn env unset, when the run completes, then the turn-skip note is VISIBLE on the terminal while the test reports ok.
ac2: Given --nocapture, then the output is byte-identical to today's.
ac3: Given a closed stderr pipe, then the helper's write fails without panicking (the pinned arm).
ac4: Gates: fmt / clippy / workspace tests / check_docs green; no test outcome changes anywhere.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-16-1-skip-note-visibility.md
