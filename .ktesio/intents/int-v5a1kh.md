+++
id = "int-v5a1kh"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-42: Service-grade lifecycle"
created = "2026-11-29"
supersedes = ["int-7gjctt"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: `starting → running` happens only when the declared readiness probe passes within its timeout; otherwise the instance lands in `failed` with the probe's reason. (line 433)
ac2: A declared liveness failure (e.g. a stale heartbeat) moves a `running` instance to `failed` with cause `unresponsive`, and the Restart Policy applies. (line 435)
ac3: A declared restart-requested exit relaunches without counting toward the crash loop, and a declared clean exit is not a crash. The crash-loop counter resets after a stable window. (line 437)
ac4: A declared pause command drives pause and resume, surfaced as best-effort when it only stops new work. (line 439)
ac5: Drain stops new work, waits for in-flight work up to a bounded window, then stops, recording whether it completed or timed out. (line 441)
ac6: These declarations are an additive Adapter Contract minor (v1.1.0), so a gateway-style service agent is expressible as a manifest adapter. (line 443)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
