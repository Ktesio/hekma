+++
id = "dec-2yvs97"
kind = "decision"
title = "from/to accept any RFC 3339 offset, normalised to UTC; the echo keeps the value as sent"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/time.rs", "crates/hekma-engine/src/store/calls_read.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 11 (from/to offsets). Chosen: parse_rfc3339 accepts Z, z and any numeric +-HH:MM offset (hours 00-23, minutes 00-59) and returns the UTC instant; an instant before the epoch after normalising is refused. The single parse site serves the CLI and GET /v0/calls. The echoed `filters.from`/`filters.to` keep the value as sent (a saved page stays self-describing, and the next-page command repeats the flag as typed); only the window the engine applies is UTC. Alternative not taken: echoing the normalised UTC value, which would change an existing echo contract.
