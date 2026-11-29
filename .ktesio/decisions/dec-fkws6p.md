+++
id = "dec-fkws6p"
kind = "decision"
title = "Architecture: AD-26 — One shared Metering Proxy per data-path owner, off-lock, with a versioned wire cont..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-26 — One shared Metering Proxy pe...#9ab5bf3b"
+++

- **Binds:** FR-19, FR-21, FR-43, FR-51, FR-53, FR-54, FR-56, NFR-4, NFR-9; AD-7, AD-17, AD-18, AD-20, AD-22, AD-25, AD-27.
- **Prevents:** per-instance listeners that attribute calls by socket; two engines binding one port; hold/reject logic scattered across call sites; the request path taking engine locks; header names and error bodies drifting between proxy, helpers and docs.
- **Rule:** exactly **one** Metering Proxy listener per data-path owner (AD-20) on a fixed port, loopback by default, TLS plus a credential required beyond loopback. It replaces the per-instance `ObservedListener`. Per call, in `forward()` after the request head and before the outbound request: identify the Run — a Run Key in the API-key slot or the `X-Hekma-Run-Key` header; an identity header (`X-Hekma-Run`, external id and labels) is only a **hint** that names or splits a Run beneath the identity the call already authenticated as (its Run Key or its endpoint binding), never an existing Run on its own, and its labels are Caller labels; an endpoint binding's labels apply only to calls with no Run Key. A call without a Run Key on a labelled binding goes to that binding's Run (PRD FR-51 "one Run per bound identity"); a call matching no labelled binding goes to the proxy's single **unattributed** Run. Both are refused under `enforce`. Each binding row holds {path prefix, upstream origin, bound labels, optional custodied key}: a call goes to its binding's upstream (a supervised Run's comes from its instance config) or to its reroute route; a path matching no binding gets the typed no-route error. Then strip identity and credential headers (the enumerated set in the wire contract), apply the snapshot's **disposition** — pass, hold (queued per Run in arrival order; no Hekma time bound — only ...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
