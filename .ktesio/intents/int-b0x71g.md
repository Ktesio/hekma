+++
id = "int-b0x71g"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-51: Discovered Runs"
created = "2026-12-02"
supersedes = ["int-0s6bz4"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-51: Discovered Runs/#f4f486c6"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac179: FR-51: Discovered Runs — A client Hekma did not start becomes a Run without code changes: at depth wire when its model traffic passes through the Metering Proxy, at depth observed when it only sends Hekma its telemetry.
ac180: FR-51: Pointing the client's model base URL at the Metering Proxy is the only integration needed for a wire Run to be metered, listed and governed under Scent-Check Mode off or shadow; under enforce the client must also present a Run Key (FR-53) or announce (FR-52). (line 583)
ac181: FR-51: The Operator can bind labels to a Metering Proxy endpoint path or a Run Key (FR-53), so base-URL-only clients carry labels with no code change; their traffic forms one Run per bound identity until a per-run identity (a per-call identity header or an announcement, FR-52) splits it. An endpoint-path binding identifies the Run for listing and Policies but is not a Scent-Check identity. (line 584)
ac182: FR-51: Hekma accepts inbound OTLP from clients; telemetry carrying a run identity creates or updates an observed Run. (line 585)
ac183: FR-51: A discovered Run appears after its first call or telemetry batch, under the identity it presented. Under Scent-Check off or shadow, traffic with no identity is listed as unattributed rather than dropped; under enforce it is refused and counted as an Anomaly. (line 586)
ac184: FR-51: A Metering Proxy endpoint reachable beyond loopback requires authentication (Run Key, or a proxy-access credential for base-URL-only clients); unauthenticated non-loopback serving is refused at start. (line 587)
ac185: FR-51: Identity headers (run id and labels, never content) are added to forwarded calls so a gateway in front of the provider (e.g. LiteLLM, Portkey) can attribute them; the Operator can turn them off. (line 588)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 580)
