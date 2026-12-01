+++
id = "int-q1ap5f"
kind = "intent"
title = "Bypass detection in the Shim"
created = "2026-12-01"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-22-4-bypass-detection-in-the-shim.md#050971c1"
+++

Problem: A supervised agent is asked to send its model calls through the Metering Proxy, but nothing checks. An agent that ignores its injected base URL — or that holds *another* credential entirely (a stored login under HOME, an inherited variable a pre-custody spawn let through, a second provider key pasted into its config) — calls the provider directly, and today that traffic is invisible: unmetered, unfenced, and indistinguishable in hekma ps from a Run that is behaving. The PRD's own docs lines ("the fence is as cooperative as the meter"; "an agent that bypasses the listener bypass...

Acceptance checks:
ac1: Given a Shim-backed supervised Run with a wire path (key custody on) whose process tree holds an established TCP connection to an address of a host on the resolved provider-host list, then within one poll interval (5 s) the Run carries t... (line 49)
ac2: Given the same connection on a supervised (no wire) Run, then no Anomaly is raised: the listing carries an informational note naming the host and saying direct calls are expected until key custody is turned on for it, the event carries i... (line 50)
ac3: Given the same connection on a Run whose custody is off (custody_state = off, opted out), then the surface reports the Run as custody-off — an informational note, not a bypass (the security review's §9 rule) — and given that Run's n... (line 51)
ac4: Given the per-OS enumerator on each CI leg (Linux, macOS, Windows), then a fixture agent that dials a loopback fake listed through a binding's upstream (http://127.0.0.1:<port> — an Operator-configured local gateway is on the provider-... (line 52)
ac5: Given an arm with no implementation (the other-Unix compile arm) and a runtime enumeration failure (a Linux seam with /proc unreadable), then the Run's detection state is unavailable with a reason, rendered in ps, run show and --json, an... (line 53)
ac6: Given the polling loop, then a poll costs ≤ 5 ms at ≤ 64 processes in the tree (the CI-seed gate through perf-budgets --bypass, recorded in docs/testing.md), the interval (5 s) and the per-OS signal source are named in the docs (the ... (line 54)
ac7: Given the engine-side resolution, then a provider host whose addresses change reaches every live Shim within the TTL (60 s) plus one push, a resolution failure keeps the last good set with one rate-limited diagnostic (never unavailable, ... (line 55)
ac8: Given a kill -9 of the engine with a finding already buffered in the Shim, then on reconnect the report is delivered through status and the verdict applies exactly as if the engine had been connected; a Shim that exits with undelivered f... (line 56)
ac9: Given a pre-v22 direct record still running after the upgrade, then its detection state is unavailable (no-shim) with the reason named, and its next launch is Shim-backed and reports; given an observed, wire or announced Run, then no byp... (line 57)
ac10: Given the new event family, then the OTLP v1 exporter ignores it (no new counter before otlp-metrics v2), and the counter — hekma.bypass.detected, attribute host, allow-listed labels, the Run via exemplar — is recorded in deferred-wo... (line 58)
ac11: Given the whole scenario (detection → informational → reconnect → upgrade), then no event, log, diagnostic, listing or --json document carries a remote address, a credential, a token or any request content — host names and states... (line 59)
ac12: Given an upgrade from a v22 state directory, then user_version is 23, both columns default honestly (unreported, no hosts), an older binary refuses the dir, and every existing listing, --json schema and event schema is additive-only (no ... (line 60)
ac13: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass on all three OS legs; the OS-cfg gate holds (all new OS code under backends/); changed-line coverage ≥ 95%; the two-pas... (line 61)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-4-bypass-detection-in-the-shim.md
