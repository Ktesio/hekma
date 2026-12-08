+++
id = "dec-ahhe0d"
kind = "decision"
title = "The CLI confirms a limit change that breaches at once, and asks too when it cannot check; scripts are warned and proceed"
created = "2026-12-08"
supersedes = ["dec-svksnr"]
paths = ["crates/hekma/src/cli"]
tags = ["docs-port", "ruling", "cli"]
+++

Supersedes dec-svksnr on one point. Islam's ruling 2026-12-08, asked directly by AskUserQuestion ("Keep asking"): when the CLI cannot check whether a change breaches at once (the plan cannot be read), it asks on a terminal whatever the change is, a raise included. Checked at 8b0fbbc4.

Islam's ruling 2026-12-05 (docs-port item 27) otherwise stands: before a `hekma budget set` or `hekma policy` change that would breach at once (its dry run fires: a ceiling lowered to or below current usage), the CLI shows what will fire (the Run, the dimension, the usage against the new ceiling, the Breach Action and what it does to the next call) and asks "Continue? [y/N]" on a terminal. Without a terminal the same warning goes to stderr and the change proceeds (existing scripts keep working). `--yes` skips the question. A raise, or a lowering that stays above usage, does not ask when the check could be read. The Control API is unchanged (clients use dry_run). Rejected: refusing without a terminal unless `--yes`; a raise that never asks even when nothing could be checked.
