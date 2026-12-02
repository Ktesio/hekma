+++
id = "dec-9gyq24"
kind = "decision"
title = "serve --upgrade with no host exits 2, documented (user ruling)"
created = "2026-12-01"
paths = ["docs/commands.md"]
tags = ["docs-port-findings"]
+++

Item 23(a). The user ruled (Islam, 2026-12-01): "Keep exit 2, fix docs". `hekma serve --upgrade` with no host serving the state directory keeps exiting 2 (a usage-class refusal with its message "no host serves ..., so there is nothing to upgrade"); the docs now say so instead of "does nothing". A refused upgrade, or no successor within 150 seconds, exits 1; the docs say that too. No code change. Not unattended: a user ruling.
