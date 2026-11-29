+++
id = "int-tf93j9"
kind = "intent"
title = "record_transition-after-commit: compensate the starting state on event-append failure"
created = "2026-11-29"
tags = ["bmad", "type-bugfix", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-16-3-transition-append-compensation.md#182ad182"
+++

Problem: record_transition (crates/hekma-engine/src/domain/supervisor/mod.rs:1163) appends the durable event AFTER the store transaction has committed the new lifecycle state (start/stop/transition commit → append_event). If the append fails, the caller surfaces EngineError::Log — but the registry row now shows the NEW state (e.g. running) with NO transition event recording how it got there: the audit log and the state disagree (spec-15-6 edge-review's deferred finding; the window pre-dates 15-6, which froze the transaction-order semantics).

Acceptance checks:
ac1: Given a committed transition whose event append fails, then the registry row reads prior and the surfaced error is the Log failure.
ac2: Given both the append and the compensation failing, then the error names both, and the row's stuck-new state is the documented honest outcome.
ac3: Given a successful append, then behavior is byte-identical to today (no new events, no timing changes observable in tests).
ac4: Gates: fmt / clippy / workspace tests / check_docs green.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-16-3-transition-append-compensation.md
