+++
id = "dec-k0978p"
kind = "decision"
title = "A wildcard proxy bind that 127.0.0.1 does not reach fails like a taken port; only a specific address exits 2"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/metering/proxy/mod.rs", "docs/metering-proxy.md"]
tags = ["docs-port-findings", "unattended"]
+++

Decision: a wildcard proxy bind whose 127.0.0.1 does not reach the proxy fails engine-side, like a taken port: the host keeps running and serving the Control API, the started/open note and GET /v0/proxy `error` say why, and engine-observed starts are refused until it is fixed. Only a specific interface address (known statically, before anything binds) exits 2 as InvalidOptions.

Why: the check needs a bound socket (a connection of its own, accepted on the proxy's listener and compared to the probe's local address), so it cannot run before the host lock without binding twice; and the existing posture for runtime bind failures (taken port, AddrNotAvailable) is "surfaced, never a silent hop, host keeps serving". Cases: [::] on an IPv6-only stack (Ipv6OnlyWildcard), another process on 127.0.0.1:P that would receive agents' calls and keys (LoopbackHeldElsewhere, the macOS wildcard-beside-specific bind and any stack). Applies to 0.0.0.0 and [::] alike; skipped for an inherited hand-over socket; the probe connection is accepted and dropped before the accept loop exists, so it is never a proxied call. CHANGELOG, RELEASE_NOTES, metering-proxy.md and commands.md say exactly this.
