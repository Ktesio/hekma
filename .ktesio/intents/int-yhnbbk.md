+++
id = "int-yhnbbk"
kind = "intent"
title = "OTLP telemetry export (AD-21) + restore the 95% coverage gate"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-20-1-otlp-telemetry-export.md#1c1a93ca"
+++

Problem: FR-46/AD-21: operators cannot feed Hekma's governance metrics into the Grafana/Datadog stacks they already run — the host has no telemetry export. Separately binding: main's workspace coverage sits at 94.0183% (12810/13625) below the enforced 95% gate (Islam's 2026-10-25 directive: coming PRs take care of coverage), and the gate is workspace-wide, so this PR must restore it or ship red.

Acceptance checks:
ac1: Given no --otlp-endpoint, when the host serves normally, then nothing dials out and no exporter task exists (test-proven).
ac2: Given events and a configured sink, the POSTed payload matches otlp-metrics v1 verbatim (in-test sink decodes and asserts); dollars always carry estimate_state; no content/secrets anywhere (sink asserts absence of known secret material).
ac3: Given a refused/flaky collector, supervision and the Control API continue unaffected; drops are visible (diagnostic + counter); bounded retries only for the retryable classes.
ac4: Given the PR tree, the merged workspace coverage is ≥95% (local proof: the added tests + a documented count of the targeted uncovered lines; CI's tarpaulin lane is authoritative) — record the before/after numbers in the PR body.
ac5: Given python3 scripts/check_docs.py, cargo fmt --all --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace --all-targets --no-fail-fast — all green.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-20-1-otlp-telemetry-export.md
