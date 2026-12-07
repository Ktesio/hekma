+++
id = "dec-yhymj0"
kind = "decision"
title = "A cooperative resume lifts the parking before its command runs"
created = "2026-12-07"
links = ["depends_on:dec-fna04v"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/domain/supervisor/lifecycle.rs"]
tags = ["ruling", "enforcement"]
+++

Islam's ruling 2026-12-07, asked directly by AskUserQuestion in the coordinating session ("lift parking first"). A cooperative resume runs the adapter's resume command before it records paused→running, so a resume command that needs a model call was parked and timed out. The proxy stops parking the agent's calls just before the command runs, without recording the agent running yet, and parks again if the command fails. A budget `pause`, an Operator hold or a reject still apply. Consequence: calls released while a resume command that then fails was running have been forwarded. Rejected: recording the agent running before the command succeeds.
