+++
id = "dec-mj2sc5"
kind = "decision"
title = "ps STATUS keeps a held cell whole; proxy set tells the truth under a serve flag"
created = "2026-12-01"
paths = ["crates/hekma/src/cli/ps.rs", "crates/hekma/src/cli/proxy.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 16/17 (ps STATUS, proxy set). The `hekma ps` STATUS column is keep-whole with a cap of 32, so `held (3 calls, oldest 12s)` shows whole and the other columns give way; a list with no parked calls reserves nothing. `hekma proxy set identity-headers` under a host started with an identity-header flag prints "stored; applies from the next start without the serve flag" as its first line (the existing note below it already said so), and `set --json` copies `url` and `port` from the host's answer so it matches `show --json`.
