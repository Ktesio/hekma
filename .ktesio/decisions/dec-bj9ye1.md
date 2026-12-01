+++
id = "dec-bj9ye1"
kind = "decision"
title = "A wildcard proxy bind without --proxy-public-host shows no public URL, and says so"
created = "2026-12-01"
paths = ["crates/hekma-host/src/lib.rs", "crates/hekma-engine/src/metering/proxy/mod.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Decision: without --proxy-public-host a bind beyond loopback has no public URL; the started notice says so.

Options: leave the URL out with a surfaced note (chosen), or refuse the start.

Chosen: ProxyInfo.public_url, GET /v0/proxy public_url, control.json metering_proxy_public_url and the `hekma binding show` remote line are absent; the started notice says the proxy listens on every address of the machine and asks for --proxy-public-host. Refusing was rejected: the flag is display-only, and a deployment fronted by a load balancer or DNS name Hekma does not know is legitimate. The old `https://0.0.0.0:<port>` was an address no client can dial. Surfaced-not-silent (AI-18): the missing address is stated in the notice, not only in docs. A public host given as an IPv6 literal is bracketed.
