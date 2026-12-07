+++
id = "dec-svksnr"
kind = "decision"
title = "The CLI confirms a limit change that breaches at once; scripts are warned and proceed"
created = "2026-12-05"
paths = ["crates/hekma/src/cli"]
tags = ["docs-port", "ruling", "cli"]
+++

Islam's ruling 2026-12-05 (docs-port item 27): before a `hekma budget set` or `hekma policy` change that would breach at once (its dry run fires: a ceiling lowered to or below current usage), the CLI shows what will fire (the Run, the dimension, the usage against the new ceiling, the Breach Action and what it does to the next call) and asks "Continue? [y/N]" on a terminal. Without a terminal the same warning goes to stderr and the change proceeds (existing scripts keep working). `--yes` skips the question. A raise, or a lowering that stays above usage, never asks. The Control API is unchanged (clients use dry_run). Rejected: refusing without a terminal unless `--yes`.
