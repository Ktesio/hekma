+++
id = "dec-nv7nng"
kind = "decision"
title = "Metering proxy beyond loopback: only a wildcard bind; a loopback bind advertises itself"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/metering/proxy/mod.rs", "crates/hekma-host/src/lib.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Decision: beyond loopback the metering proxy accepts only a wildcard bind (0.0.0.0, or [::] where it also answers on IPv4); a loopback bind advertises itself.

Context: `--metering-listen <specific address>` bound that address alone while ProxyInfo.url, the injected Run route, control.json, the started notice and `hekma binding show` always named http://127.0.0.1:<port>, which that bind refuses.

Options: (a) also bind 127.0.0.1 beside a specific address; (b) advertise the bound address when it is loopback, and refuse a specific non-loopback address; (c) advertise the bound address always.

Chosen: (b). A loopback bind (`[::1]:4693`, `127.0.0.2`) binds that address alone and every address the proxy hands out names it (bracketed for IPv6). Beyond loopback, 0.0.0.0 and `[::]` are accepted; `[::]` is probed at start for a reachable 127.0.0.1 (Windows IPv6 sockets are v6-only); any other address is refused at start (host: exit 2, InvalidOptions; engine: ProxyStartError::BindMissesLoopback).

Evidence: spec-22-5 "exactly one proxy listener (still one per data-path owner - no second listener)" and "a supervised agent's injected base URL still points at 127.0.0.1"; docs/metering-proxy.md "It is always one listener"; the 24-2 upgrade hands over exactly one listening socket (shutdown_keeping_listener), so a companion loopback socket would break the no-refused-connection hand-over; a supervised agent's calls from a non-wildcard interface address would arrive from a non-loopback peer and meet TLS plus a credential (peer-level P5 rule).

Rejected: (a) contradicts the one-listener rule and the hand-over; (c) leaves supervised agents unable to connect. Cost: an operator who wanted a single-interface bind must bind 0.0.0.0 and restrict the interface with a firewall.
