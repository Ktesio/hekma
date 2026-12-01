+++
id = "int-rj8fqd"
kind = "intent"
title = "2.4: Keep secrets out of everything"
created = "2026-12-01"
supersedes = ["int-865te4"]
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/2-4-keep-secrets-out-of-everything.md#c820ed54"
+++

As an Operator, I want secret values referenced indirectly and never logged, echoed, or serialized unmasked, so that my API keys are safe by construction. (FR-14, NFR-6)

Acceptance checks:
ac1: AC-A (verbatim — secret:NAME resolves to a masked-everywhere SecretString that still reaches the adapter). Given config referencing secret:NAME with the env and 0600-file resolvers (AD-10) when the instance starts then the resolved val... (line 24)
ac2: AC-B (verbatim — a test proves secrets never appear anywhere they must not). And a test proves secrets never appear in engine/CLI logs, event payloads, or --json output. This is the NO-LEAK TEST MATRIX (the security heart, NFR-6 "safe ... (line 26)
ac3: AC-C (verbatim — machine-readable cleartext only under explicit --reveal). And machine-readable output includes a secret value only under an explicit --reveal acknowledgment (AD-12). kt agent config get <name> [<key>] --json (and, if i... (line 28)

Status: review
Full text: _bmad-output/implementation-artifacts/2-4-keep-secrets-out-of-everything.md
