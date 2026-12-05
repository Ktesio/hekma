+++
id = "dec-8papnm"
kind = "decision"
title = "The getting-started pages describe main, not the command-scoped supervision of 0.11.0"
created = "2026-12-05"
paths = ["docs"]
tags = ["docs-port", "ruling", "docs"]
+++

Islam's ruling 2026-12-05 (docs-port item 27, R4): troubleshooting.md, get-started.md and agents-in-ci.md (and the comment in spawn.rs) still said an agent is supervised only while the `hekma` command that started it runs. On main the local Service Host supervises it after the command exits. Update the pages to describe main. Rejected: label the text as describing v0.11.0.
