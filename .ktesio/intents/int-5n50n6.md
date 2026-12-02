+++
id = "int-5n50n6"
kind = "intent"
title = "2.4: Keep secrets out of everything"
created = "2026-12-02"
supersedes = ["int-rj8fqd"]
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/2-4-keep-secrets-out-of-everything.md#c3652e85"
+++

As an Operator, I want secret values referenced indirectly and never logged, echoed, or serialized unmasked, so that my API keys are safe by construction. (FR-14, NFR-6)

Acceptance checks:
ac1: AC-A (verbatim — secret:NAME resolves to a masked-everywhere SecretString that still reaches the adapter). Given config referencing secret:NAME with the env and 0600-file resolvers (AD-10) when the instance starts then the resolved value reaches the adapter, lives only in a SecretString newtype whose Display/Debug redact, and is masked in effective-config output. The classification is: a resolved leaf VALUE whose string form has the secret: prefix is secret-classified (the reference syntax is secret:NAME, where NAME is the lookup key handed to the resolver). At start, in supervisor::start_inner, the secret:NAME reference is RESOLVED (env first, then the 0600 secrets file — record the order as Decision) to a SecretString holding the real cleartext, which apply_config_mapping places into the adapter's native mechanism (env/flag/file) AS THE REAL VALUE (the agent gets a usable key); but every DISPLAY of that leaf (the human table, config get --json, and the persisted effective-config.json snapshot) shows a MASK, not the cleartext, because all three route through the single 2-3 [ResolvedValue::display()](crates/ktesio-engine/src/domain/config.rs) choke point which 2-4 makes secret-aware.
ac2: AC-B (verbatim — a test proves secrets never appear anywhere they must not). And a test proves secrets never appear in engine/CLI logs, event payloads, or --json output. This is the NO-LEAK TEST MATRIX (the security heart, NFR-6 "safe by construction"): with an instance configured with a secret:NAME value resolving to a known sentinel cleartext (e.g. s3cr3t-sentinel), assert the sentinel appears in NONE of — (a) the engine's own log + the per-instance instance.log transition-event lines; (b) any TransitionEvent / TransitionCause payload (AD-14) — including launch-error/crash detail strings; (c) kt agent config get <name> --json and the human table; (d) the persisted effective-config.json snapshot. The masked/redacted form appears instead. The sentinel DOES reach the adapter's native mechanism (proving the value is usable) — asserted separately from the no-leak surfaces.
ac3: AC-C (verbatim — machine-readable cleartext only under explicit --reveal). And machine-readable output includes a secret value only under an explicit --reveal acknowledgment (AD-12). kt agent config get <name> [<key>] --json (and, if it also reveals, the human read) masks secret-classified values by default; passing --reveal (an explicit operator acknowledgment) is the ONLY path that emits the unmasked cleartext in machine-readable output. Record precisely: --reveal affects ONLY the on-demand config get read surface — it NEVER un-masks the persisted snapshot, the logs, or the event payloads (those are always masked, no flag un-masks them). Without --reveal, --json carries the masked form; with it, the real resolved value (resolving secret:NAME for the read, or echoing the stored reference — record which per Decision).

Status: review
Full text: _bmad-output/implementation-artifacts/2-4-keep-secrets-out-of-everything.md
