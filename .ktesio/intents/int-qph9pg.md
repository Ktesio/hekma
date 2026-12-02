+++
id = "int-qph9pg"
kind = "intent"
title = "Deferred: The TLS 1.2 floor comes from rustls's safe defaults and is not tested with a TLS 1.1 client (rust..."
created = "2026-12-02"
supersedes = ["int-sw83dg"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The TLS 1.2 floor comes from rustls's saf... afb6b931#53bd6332"
+++

source_spec: spec-22-5-authenticated-proxy-beyond-loopback.md (Verification: the TLS floor and real remote peers) summary: The TLS 1.2 floor comes from rustls's safe defaults and is not tested with a TLS 1.1 client (rustls has none). The remote-peer legs run over 127.0.0.1 through the peers_as_remote test seam; the leg with a real routable peer skips on a host that drops connections to its own address (the build machine does) and runs where the runner reaches itself. evidence: crates/hekma-engine/tests/beyond_loopback_proxy.rs. Trigger: a CI lane with a second network namespace, or a TLS 1.1 client fixture.

Deferred from: From spec-22-5 (the authenticated proxy beyond loopback) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
