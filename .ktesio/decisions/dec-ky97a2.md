+++
id = "dec-ky97a2"
kind = "decision"
title = "An announcing call under enforce is served and counted served on hekma.calls.unscented (intended; docs fixed)"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/metering/proxy/forward.rs", "docs/telemetry.md"]
tags = ["docs-port-findings"]
+++

Finding: an announcing call under Scent-Check `enforce` is served and counted `served` on `hekma.calls.unscented` (`metering/proxy/forward.rs`), while docs/telemetry.md put every `enforce` call under `refused`. Is serving it intended, or a bug?

Ruling (intended, docs fixed): intended. Spec 23-2 (Ask First O5, and its design note "Custody and scent interplay") rules it: announcing is how a caller obtains the identity the mode demands, so refusing uncredentialed announces under `enforce` would make the mode self-defeating (no client could ever earn a Run Key). The code says so at the arm (`ScentCheckMode::Enforce if announcing`), docs/announce.md ("An announcing call is served under every Scent-Check Mode") and docs/run-keys.md ("Announcing is served under every mode") already say so, and the spec's I/O matrix row reads "Announcing call under `enforce` | served (announce = identity)". Scent-Check is attribution, not access control: on this machine any process can announce itself, which the docs state. The only stale statements were the metric table row and the proxy page's one-line `enforce` summary.

Counter: the announcing call carries no credential Hekma issued, so it is an unscented call that was served; it is counted `served` (not `refused`, which it was not, and not dropped, which would hide a served unscented call). It does not raise the `unscented` Anomaly under `enforce` (the Run it creates is about to be scented through its minted key); under `shadow` it does, as any unscented call. Its later calls that present the Run Key are scented and counted in neither series. Pinned by extending `a_refused_claim_stays_on_the_binding_and_enforce_serves_an_announce` with the counter values before and after (the refused plain call is `refused`, the announcing call `served`, the keyed call neither).

No code change in the enforcement path. For the two-pass review of this commit: it changes only docs and a test; the arm in forward.rs, the second check after a hold release (`!announcing`), and the counters are untouched.
