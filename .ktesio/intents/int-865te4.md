+++
id = "int-865te4"
kind = "intent"
title = "2.4: Keep secrets out of everything"
created = "2026-11-29"
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/2-4-keep-secrets-out-of-everything.md#db7dd44c"
+++

As an Operator, I want secret values referenced indirectly and never logged, echoed, or serialized unmasked, so that my API keys are safe by construction. (FR-14, NFR-6)

Acceptance checks:
ac1: AC-A (verbatim — secret:NAME resolves to a masked-everywhere SecretString that still reaches the adapter). Given config referencing secret:NAME with the env and 0600-file resolvers (AD-10) when the instance starts then the resolved val... (line 24)
ac2: AC-B (verbatim — a test proves secrets never appear anywhere they must not). And a test proves secrets never appear in engine/CLI logs, event payloads, or --json output. This is the NO-LEAK TEST MATRIX (the security heart, NFR-6 "safe ... (line 26)
ac3: AC-C (verbatim — machine-readable cleartext only under explicit --reveal). And machine-readable output includes a secret value only under an explicit --reveal acknowledgment (AD-12). kt agent config get <name> [<key>] --json (and, if i... (line 28)
ac4: secret:NAME classification is a single, tested predicate (AC-A — the reference syntax). A leaf is secret-classified iff its resolved string value begins with the secret: prefix followed by a non-empty NAME (mirror 2-1's is_pass_through... (line 32)
ac5: The SecretResolver port with two v1 impls: env + 0600 secrets file (AC-A — AD-10). Introduce a SecretResolver port (the AD-10 seam ports/mod.rs reserves) with v1 resolvers: (a) process env — secret:OPENAI_KEY resolves to std::env::va... (line 34)
ac6: The 0600-file resolver enforces a 0600 permission check, cross-OS (AC-A, NFR-6 — the filesystem-permission concern). The secrets file is expected at mode 0600 (owner read/write only). On unix, the resolver CHECKS the file's permission ... (line 36)
ac7: The SecretString newtype redacts Display/Debug and resists accidental serialization/logging (AC-A, AC-B — the "safe by construction" core, NFR-6/AD-10). A SecretString(String) newtype (record its home — RECOMMENDED the engine domain,... (line 38)
ac8: Masking hooks the ONE 2-3 display choke point so all three surfaces mask at once (AC-A, AC-C — the surgical change 2-3 set up). [ResolvedValue::display()](crates/ktesio-engine/src/domain/config.rs) (the single path the human table, con... (line 40)
ac9: The adapter still receives the REAL resolved secret value at start (AC-A — display and delivery diverge). 2-2's apply_config_mapping places each leaf's value into the adapter's native mechanism (env/flag/file) at start_inner. For a sec... (line 42)
ac10: No secret reaches an event payload or a log line (AC-B — AD-14 + AD-12 "never log secrets"). Audit every TransitionCause detail producer (launch-error, crash, forced-stop, pause/resume best-effort — [event.rs](crates/ktesio-engine/sr... (line 44)
ac11: The --reveal flag is the sole un-mask, scoped to config get machine-readable output (AC-C — AD-12). Add --reveal to kt agent config get (clap wiring in [main.rs](crates/kt/src/main.rs)); it flows to config_get/config_json. Default (no ... (line 46)
ac12: Output discipline + honest scoping notes (AD-12, AD-10 final delivery). config get's masked (or --revealed) values ride STDOUT (the table / the --json document); diagnostics (resolution failures, chmod 600 remediation) go to STDERR with ... (line 48)

Status: review
Full text: _bmad-output/implementation-artifacts/2-4-keep-secrets-out-of-everything.md
