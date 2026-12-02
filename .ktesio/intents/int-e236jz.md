+++
id = "int-e236jz"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-42: Service-grade lifecycle"
created = "2026-12-02"
supersedes = ["int-x25sem"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-42: Service-grade lifecycle/#3d7fb915"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac122: FR-42: Service-grade lifecycle — An Adapter can declare how its Agent proves it is ready, how it proves it is alive, which exit codes are not failures, and how it pauses cooperatively; the Operator or Host can drain an Agent Instance before stopping it.
ac123: FR-42: starting → running happens only when the declared readiness probe passes within its timeout; otherwise the instance lands in failed with the probe's reason. (line 433)
ac124: FR-42: A declared liveness failure (e.g. a stale heartbeat) moves a running instance to failed with cause unresponsive, and the Restart Policy applies. (line 435)
ac125: FR-42: A declared restart-requested exit relaunches without counting toward the crash loop, and a declared clean exit is not a crash. The crash-loop counter resets after a stable window. (line 437)
ac126: FR-42: A declared pause command drives pause and resume, surfaced as best-effort when it only stops new work. (line 439)
ac127: FR-42: Drain stops new work, waits for in-flight work up to a bounded window, then stops, recording whether it completed or timed out. (line 441)
ac128: FR-42: These declarations are an additive Adapter Contract minor (v1.1.0), so a gateway-style service agent is expressible as a manifest adapter. (line 443)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 428)
