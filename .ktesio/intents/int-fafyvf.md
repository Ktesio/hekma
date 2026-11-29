+++
id = "int-fafyvf"
kind = "intent"
title = "Subscribe to engine events with stable schemas"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-7-2-subscribe-to-engine-events-with-stable-schemas.md#c3ce2c87"
+++

Problem: A Host (UJ-3) can drive the engine but cannot OBSERVE it: state transitions, usage updates, breaches, and crash/restarts are only readable by polling committed logs. FR-33/AD-14 require a subscription surface with ordered, schema-stable payloads.

Acceptance checks:
ac1: Given a subscriber, when the UJ-3 mini-flow runs, then every transition, the breach, and usage updates arrive in publish order, per-instance FIFO, each payload deserializing into its versioned struct.
ac2: Given a subscriber that stops receiving, when more than the channel capacity of events publishes, then supervision continues unaffected (the instance reaches its expected state) and the receiver observes Lagged then resyncs.
ac3: Given two subscribers, when events publish, then both independently receive the full sequence (fan-out).
ac4: Given the workspace battery (fmt, clippy, tests, tarpaulin ≥95%, check_docs, test_automation, boundary gate), then everything passes.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-7-2-subscribe-to-engine-events-with-stable-schemas.md
