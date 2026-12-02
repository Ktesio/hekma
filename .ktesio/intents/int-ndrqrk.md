+++
id = "int-ndrqrk"
kind = "intent"
title = "otlp-metrics v2: no run id on metrics, depth/policy/allow-listed labels, exemplars, https collectors"
created = "2026-12-02"
supersedes = ["int-d4ns6q"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-24-5-otlp-metrics-v2.md#98c6999d"
+++

Problem: otlp-metrics v1 keys its series by hekma.run_id: at a million Runs the exposition is unbounded (v1 papers over it with a 64-runs-per-instance window that silently narrows dashboards), a wire Run or an observed Run exports nothing at all (the AD-21 interim: instance-less usage and breaches are skipped), and an Operator cannot group telemetry by the things they actually steer — Control Depth and the Policy that supplied a limit. FR-59 (AD-21's 2026-10-30 amendment) rules the fix: hekma.run_id leaves metric attributes; metrics carry hekma.control_depth, hekma.policy and only Operato...

Acceptance checks:
ac1: Given any v2 payload decoded at the sink, then NO data point in any family carries a hekma.run_id attribute, and no attribute key outside the v2 vocabulary exists (gen_ai.token.type, hekma.instance, hekma.control_depth, hekma.policy, hekma.label.<allow-listed key>, hekma.estimate_state, hekma.budget.*, hekma.state, hekma.anomaly, outcome, hekma.provider.host).
ac2: Given --otlp-exposition v1 with an otherwise identical configuration, then the emitted families, attributes (including hekma.run_id) and series shapes equal v1's byte for byte — an existing v1 dashboard keeps working on the switch — and --otlp-label-keys with v1 is refused at parse (exit 2) naming that v1 carries no label attributes.
ac3: Given usage and breaches on a wire Run (no Agent Instance) and on an observed Run, then their v2 series exist under hekma.control_depth = wire / observed (the 23-1/23-3 skip is lifted), carrying the depth from the event payload, not an exporter-side guess.
ac4: Given a breach, then its point carries hekma.policy = the name of the Policy that supplied the breached limit, default when the default Policy's fallback filled it, or the closed value explicit when an explicit Run or instance limit supplied the ceiling (never a fabricated Policy attribution — see Ask First 8); families not tied to a limit (token usage, anomalies, unscented, telemetry-received) carry NO hekma.policy attribute.
ac5: Given no --otlp-label-keys, then no hekma.label.* attribute appears anywhere (the default is empty — proven, not documented); given --otlp-label-keys team,env, then exactly hekma.label.team and hekma.label.env appear, carrying both bound and Caller values of those keys.
ac6: Given an allow-listed key whose distinct values exceed the cap (default 200; --otlp-label-cardinality 3 in the test), then the first distinct values keep their series, every further value folds into ONE __hekma_overflow__ series for that key, a [hekma]  diagnostic names the key once per flush cycle, and hekma.otlp.folded counts the folded observations (always emitted, like hekma.otlp.dropped); the distinct-value set resets at restart (documented restart-reset).
ac7: Given a host that has observed more than 256 instances, then only the 256 most-recently-observed instances' series remain in the payload, the once-per-flush note names the eviction count, and hekma.otlp.dropped never grows from window eviction (a window, not a drop).
ac8: Given token-usage observations from 20 distinct Runs on one series, then that data point carries at most 8 exemplars, the 8 most-recently-observed distinct Runs, each with filteredAttributes exactly [{key: "hekma.run_id", …}], a decimal-string timeUnixNano, asInt as a decimal string (tokens) and no traceId/spanId; a sentinel token id and sentinel label value scanned across the whole payload appear in no exemplar (R1.15/T6.3).
ac9: Given an https:// collector endpoint served behind a self-signed certificate and --otlp-ca-file pointing at its PEM root, then the POST delivers and the sink asserts the TLS connection; given the same endpoint without the CA root, then the attempt is terminal with a surfaced diagnostic and the retry/re-dial rules are unchanged; given an unreadable or non-PEM CA file, then startup refuses typed, naming the file (exit 2); given http://, then behavior is unchanged from v1.
ac10: Given 10,000 unscented calls whose headers carry 10,000 distinct random strings, then hekma.calls.unscented exports exactly two series (outcome = served/refused from the sampled proxy counters) and no client-supplied string became an attribute value anywhere (R3.5).
ac11: Given an inbound telemetry post with accepted and skipped points, then hekma.telemetry.received counts both under outcome = accepted/skipped (23-3's trigger honoured); given a Run that gains an Anomaly flag, then hekma.run.anomalies counts +1 under its kind × depth (the Glossary's "counted in OTLP" holds).
ac12: Given a v2 flush, then every exported dollar point still carries hekma.estimate_state (estimated|reconciled; reconciled a new series, never a replacement), hekma.otlp.dropped is still always emitted, and the restart-reset and observation-window semantics are unchanged from v1.
ac13: Given hekma serve --otlp-exposition x, --otlp-label-keys without --otlp-endpoint, --otlp-label-keys with v1, --otlp-label-cardinality 1 (or 10001), or --otlp-ca-file /nonexistent, then the real binary exits 2 with a message naming the flag and the remediation (the CLI parse-pin pattern).
ac14: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; and the AI-55 two-pass review (own pass + one independent adversarial pass over the exposition diff, docs/telemetry.md, the migration note and the CHANGELOG/RELEASE_NOTES wording) is done — the story's own mandate for a release-surface change.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-5-otlp-metrics-v2.md
