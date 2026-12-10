+++
id = "dec-7bqxd2"
kind = "decision"
title = "The budget dry run asks a running Service Host for its plan and says when it could not"
created = "2026-12-09"
supersedes = ["dec-wpwp0a"]
paths = ["crates/hekma/src/cli/budget.rs"]
tags = ["item-28", "ruling", "cli"]
+++

Islam's ruling 2026-12-09 (item 28, slip 5): `hekma budget set --dry-run` must show what a lowering would breach at once for a Run with no agent. The dry run asks an ALREADY-RUNNING Service Host for its plan (a `PATCH /v0/runs/{id}/limits` with `dry_run`, the machinery the confirmation question already uses), because only the host's engine serves the metering proxy that decides whether such a Run breaches at once. It starts no host to plan (like every read-only command it may start one to migrate an older state database). With no host running, or one that fails, times out or does not know the route, it falls back to the read-only plan and prints one stderr note saying a breach on a Run with no agent is not shown, and why. A host that failed once is not asked again for the rest of the command. The note appears whenever a Run with no agent was planned without a host, even for a change that could not breach it (whether the cleared `fired` was empty is not known); a Run with an agent gets none, since it is planned the same either way. A host from another version is asked as the confirmation question asks it, with the same one stderr skew note. Rejected: passing `supervised = true` blindly to the read-only plan (the host's proxy can fail to bind, and then the write would not breach at once, so the dry run would lie the other way); docs-only; refusing to ask a host of another version (every host with the limits route honours `dry_run`).
