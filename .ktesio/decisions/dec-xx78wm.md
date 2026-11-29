+++
id = "dec-xx78wm"
kind = "decision"
title = "Architecture: AD-20 — The Service Host is a shim over the public engine API"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-20 — The Service Host is a shim o...#5b548341"
+++

- **Binds:** FR-41, FR-50, FR-52, FR-55, FR-57, FR-60; AD-2, AD-13, AD-14, AD-17/AD-18, AD-22, AD-23; PRD §8 (a self-hosted control plane, never a hosted service), §6 Privacy, §7 item 4, NFR-6, NFR-8, NFR-9.
- **Prevents:** supervision gaps between commands for Hosts that cannot link Rust; a second
  business-logic implementation growing inside a transport layer; a network surface that leaks
  secrets or content.
- **Rule:** a new host crate depends only on `hekma-engine`'s public API — one AD-2 boundary-gate
  entry — and serves a local HTTP/JSON Control API. The `hekma` CLI stays synchronous; the engine
  library stays transport-agnostic (the engine also owns the Metering Proxy listener, AD-26, the handoff channel and Shim connections, AD-23). Around that:
  - **Ownership:** one Service Host owns a state directory, enforced by a lock.
  - **Binding and auth:** the bind address is explicit, loopback by default. A non-loopback bind
    requires TLS (`tokio-rustls`, already in-tree) and is refused at start without it *(amended
    2026-10-30)*. Auth goes through one credential resolver with classes — operator/Host bearer,
    announce-scoped credential, Run Key, refresh credential, Node credential (AD-24) — each looked
    up by hash (AD-22); the single constant-time bearer compare becomes one class of it.
  - **What it never returns:** no secret reveal and no raw agent output unless explicitly enabled.
  - **Events:** live over SSE, and by pull on a global cursor (AD-14 amendment).
  - **Shutdown:** SIGTERM drains, then stops within a bound — unless the host runs in **Handoff
    Mode** (AD-23): then it releases every Shim without stopping it, hands the Metering Proxy's
    listening socket to its successor on a graceful restart (AD-26), and exits; dropp...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
