+++
id = "dec-80kzf6"
kind = "decision"
title = "401 hekma_credential_revoked names the credential class on one wire row"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/metering/proxy/wire.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Decision: 401 hekma_credential_revoked keeps one wire row (status, type, code, retry hint) and names the credential class in its message; the unknown-credential message names both classes.

A separate internal Refusal/WireError variant (ProxyAccessRevoked) carries the proxy-access message ("This proxy-access credential was revoked. Stop using it; ask your operator for a new one."); counters share the credential_revoked counter. proxy-wire v1 only adds, and no SDK handling changes because type and code are unchanged. The Run Key message is untouched.
