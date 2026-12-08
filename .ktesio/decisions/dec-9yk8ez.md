+++
id = "dec-9yk8ez"
kind = "decision"
title = "A cooperative resume lifts the parking before its command runs, budget pause that paused the agent included"
created = "2026-12-08"
links = ["depends_on:dec-fna04v", "depends_on:dec-7j4gc0"]
supersedes = ["dec-yhymj0"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/domain/supervisor/lifecycle.rs"]
tags = ["ruling", "enforcement"]
+++

Supersedes dec-yhymj0 on which budget `pause` still applies while the resume command runs: dec-7j4gc0 narrowed it without superseding it. Checked at 8b0fbbc4.

Islam's ruling 2026-12-07, asked directly by AskUserQuestion in the coordinating session ("lift parking first"). A cooperative resume runs the adapter's resume command before it records paused→running, so a resume command that needs a model call was parked and timed out. The proxy stops parking the agent's calls just before the command runs, without recording the agent running yet, and parks again if the command fails. An Operator hold, a reject, a latch on a child Run and a budget `pause` that could NOT pause the agent still apply; a budget `pause` that did pause the agent is lifted with the rest, since the resume overrides it (dec-7j4gc0, ruled the same day). Consequence: calls released while a resume command that then fails was running have been forwarded. Rejected: recording the agent running before the command succeeds.
