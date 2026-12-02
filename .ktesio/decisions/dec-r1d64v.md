+++
id = "dec-r1d64v"
kind = "decision"
title = "Announcing calls under enforce: every announcing call is served and counted served; goes beyond the spec's..."
created = "2026-12-01"
supersedes = ["dec-ky97a2"]
paths = ["crates/hekma-engine/src/metering/proxy/forward.rs", "docs/run-keys.md"]
tags = ["docs-port-findings", "unattended"]
+++

...first-call wording, pending the owner's ruling

Supersedes dec-ky97a2. Pending the owner's ruling (Islam); the code is unchanged and no enforcement path is touched.

Current behaviour, exactly (crates/hekma-engine/src/metering/proxy/forward.rs, the `ScentCheckMode::Enforce if announcing` arm, and the post-hold re-check, which exempts `announcing` too):
- Every call that no valid Run Key identified and that carries a valid `x-hekma-announce` header is SERVED under `enforce`. That is every such call, on a binding route or a Run route, whether it creates the Run or re-announces an open identity. Nothing in the arm looks at whether this is the identity's first call.
- Past the 1,000-Run cap, or when the claim cannot be made (a Caller label on a bound key, a gone parent), the call falls back to the binding's or the parent Run and is still served; nothing is issued.
- Under `enforce` such a call raises no `unscented` Anomaly (`guard.get().unscented` is not set on that arm) and is counted only as `served` on `hekma.calls.unscented`, never `refused`. Under `shadow` it is marked and counted like any unscented call.
- A malformed announce header is ignored and the call is an ordinary unscented one (refused under `enforce`).

This goes beyond the spec's wording. Spec 23-2's acceptance criterion says "an announcing FIRST call under Scent-Check `enforce` is served" and its I/O matrix row reads "Announcing call under `enforce` | served (announce = identity)". The code serves every announcing call, re-announces included, on every route. The spec's rationale (announcing is how a caller obtains the identity the mode demands; refusing it would be self-defeating) covers the first call; for a re-announce the caller already holds a Run Key and can present it, so the exemption buys nothing there and widens what an unkeyed local process can do under `enforce` (it can keep announcing, and so keep renewing a Lease and being served, without ever presenting a key). Scent-Check is attribution, not access control, which the docs already state.

Docs now say exactly the above (docs/run-keys.md, docs/announce.md, the `hekma.calls.unscented` row in docs/telemetry.md, docs/metering-proxy.md).

Question for Islam: keep serving every announcing call under `enforce`, or serve only the announcement that creates the Run (and refuse a re-announce that presents no key)? Narrowing is a change in the enforcement path (forward.rs, two sites) and needs its own tests and two-pass review; it was not made here. The counter assertions in `a_refused_claim_stays_on_the_binding_and_enforce_serves_an_announce` pin today's behaviour.
