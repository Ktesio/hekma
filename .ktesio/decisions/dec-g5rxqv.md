+++
id = "dec-g5rxqv"
kind = "decision"
title = "The calls file roll: the docs describe the first-batch, own-process roll"
created = "2026-12-01"
paths = ["docs/architecture.md", "docs/metering-proxy.md"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 20, bullet 6. Docs said a call in flight at midnight moves to the new calls file. The code (`SqliteStore::rotate_calls_if_due`, called from the writer loop before each batch) rolls the head file at the first writer batch after the UTC date changes, so an idle host rolls when its next write arrives, and the roll carries only this process's open calls (another owner's stay in their file until that owner closes them or the next open absorbs them once it is gone); a failed roll keeps the old file and retries a minute later.

Ruling (unattended): the behaviour is right (a roll inside a batch or a roll of another process's calls would be wrong), so the docs change to say it: docs/architecture.md, docs/metering-proxy.md, docs/runs.md.
