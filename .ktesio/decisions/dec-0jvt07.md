+++
id = "dec-0jvt07"
kind = "decision"
title = "Usage loss bound stated as the writer's batch, not 5 seconds"
created = "2026-12-01"
paths = ["docs/hosting.md"]
tags = ["docs-port-findings", "unattended"]
+++

Item 24. The docs' "5-second loss bound" for usage matches nothing in the build. Replaced with what the writer does: unacked per-call records commit in one transaction per batch, after at most 250 ms from the batch's first record or 512 records; a hard kill loses the collecting batch and whatever queued behind it (more than 250 ms under a heavy backlog); a power loss can lose the last committed transactions too (WAL, synchronous=NORMAL). No fixed time bound is promised. Docs only.
