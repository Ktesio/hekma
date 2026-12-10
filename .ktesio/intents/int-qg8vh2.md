+++
id = "int-qg8vh2"
kind = "intent"
title = "Deferred: gate() in dispositions.rs and the CLI planner plan_one tested only wire_path, while the sweep and..."
created = "2026-12-10"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hold, release, reject and reroute were re... 39ba9108#2d1dbd9f"
+++

hold, release, reject and reroute were refused on any Run with no wire path. source_spec: intent int-ryzd95 (Islam's ruling, 2026-12-09: make it work) summary: gate() in dispositions.rs and the CLI planner plan_one tested only wire_path, while the sweep and hold_beneath use the broader reaches-the-proxy test (wire path, Lease or active Run Key). A self-reported agent's own Run, the Runs inside it and an endpoint-announced Run before its first call could not be held or released, though a pause above them parked their calls. evidence: crates/hekma-engine/src/domain/runs/dispositions.rs (gate, plan, qualifier), crates/hekma/src/cli/hold.rs (plan_one), verbs.rs (the supervised (no wire) and announced-no-wire cells), verb-depth.json; tests in dispositions_tests.rs, metering_proxy.rs, verb_depth.rs, hold_cli.rs. resolved: hold, reject and reroute --via use the same test over the Run and the Runs beneath it (an observed Run counts only with a wire path or an active Run Key: its telemetry Lease is not a way to the proxy; a narrowing of the ruling put to Islam), release and reroute --off are never refused for reach, and a Run with no wire path is qualified in every answer; the CLI plans through Engine::plan_disposition; the table cells and the conformance fixture say it, and the conformance test now probes announced-no-wire 2026-12-09

Deferred from: From the docs-port findings, item 28.1 (int-ryzd95, 2026-12-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 46b1cb314225
