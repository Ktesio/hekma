+++
id = "int-818mak"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-51: Discovered Runs"
created = "2026-11-29"
supersedes = ["int-vxqdj8"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Pointing the client's model base URL at the Metering Proxy is the only integration needed for a `wire` Run to be metered, listed and governed under Scent-Check Mode `off` or `shadow`; under `enforce` the client must also present a Run Key (FR-53) or announce (FR-52). (line 583)
ac2: The Operator can bind labels to a Metering Proxy endpoint path or a Run Key (FR-53), so base-URL-only clients carry labels with no code change; their traffic forms one Run per bound identity until a per-run identity (a per-call identity header or an announcement, FR-52) splits it. An endpoint-path binding identifies the Run for listing and Policies but is not a Scent-Check identity. (line 584)
ac3: Hekma accepts inbound OTLP from clients; telemetry carrying a run identity creates or updates an `observed` Run. (line 585)
ac4: A discovered Run appears after its first call or telemetry batch, under the identity it presented. Under Scent-Check `off` or `shadow`, traffic with no identity is listed as unattributed rather than dropped; under `enforce` it is refused and counted as an Anomaly. (line 586)
ac5: A Metering Proxy endpoint reachable beyond loopback requires authentication (Run Key, or a proxy-access credential for base-URL-only clients); unauthenticated non-loopback serving is refused at start. (line 587)
ac6: Identity headers (run id and labels, never content) are added to forwarded calls so a gateway in front of the provider (e.g. LiteLLM, Portkey) can attribute them; the Operator can turn them off. (line 588)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
