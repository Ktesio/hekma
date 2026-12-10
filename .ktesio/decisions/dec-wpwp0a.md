+++
id = "dec-wpwp0a"
kind = "decision"
title = "The budget dry run asks a running Service Host for its plan and says when it could not"
created = "2026-12-09"
paths = ["crates/hekma/src/cli/budget.rs"]
tags = ["item-28", "ruling", "cli"]
+++

Islam's ruling 2026-12-09 (item 28, slip 5): `hekma budget set --dry-run` must show what a lowering would breach at once for a Run with no agent. The dry run asks an ALREADY-RUNNING Service Host for its plan (a `PATCH /v0/runs/{id}/limits` with `dry_run`, the machinery the confirmation question already uses), because only the host's engine serves the metering proxy that decides whether such a Run breaches at once. It connects only, never starts a host. With no host running, or one that cannot give a plan, it falls back to the read-only plan and prints a stderr note saying a breach on a Run with no agent is not shown (and why the host was not used). The note appears only when it is true: a Run with an agent is planned the same either way, so it prints nothing. Rejected: passing `supervised = true` blindly to the read-only plan (the host's proxy can fail to bind, and then the write would not breach at once, so the dry run would lie the other way); docs-only.
