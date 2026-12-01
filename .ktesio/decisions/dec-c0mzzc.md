+++
id = "dec-c0mzzc"
kind = "decision"
title = "The proxy-access credential draws its binding's custodied key and reads all four API-key slots (intended; docs fixed)"
created = "2026-12-01"
paths = ["docs/run-keys.md", "docs/metering-proxy.md"]
tags = ["docs-port-findings"]
+++

Decision (intended, docs fixed, no code change): a proxy-access credential draws its own binding's custodied key, and reads the same four API-key slots a Run Key does.

Evidence, custody draw: security-review-key-custody-2026-11 section P4-A ("or, beyond loopback, the binding's proxy-access credential (AD-20)" may draw a custodied key), asset A5 ("Swapped for the binding's custodied key"), T5.5 and R5.3 ("swapped only for that binding's custodied key toward its pinned origin"), the published promise "A call reaches your key only with a Run Key or a proxy-access credential"; spec-22-5 acceptance ("the credential is stripped and the binding's custodied key inserted") and the PRD Glossary. The swap is scoped to the binding's prefix and pinned origin, the token is stripped from every credential header, and the credential is revocable and rotatable.

Evidence, slots: spec-22-5 O2 says the carrier is "the same slots a Run Key uses under custody - the two classes are distinguished by prefix, never by position"; spec-22-2 made all four headers (authorization, x-api-key, x-goog-api-key, api-key) slots, and forward.rs strips an hk_ token from all five credential headers. The docs wrongly listed two.

Docs fixed: run-keys.md "Which calls get the key", metering-proxy.md (binding custodied key, beyond-loopback credential, slots). The custody draw by a long-lived virtual key stays the accepted risk T5.5; no code change. Open for Islam: none required; confirm if the draw should instead be opt-in per binding.
