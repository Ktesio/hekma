+++
id = "int-t79xrh"
kind = "intent"
title = "Item 32: a lifecycle verb on a keyed Run with no wire path is refused with the true reason"
created = "2026-12-12"
links = ["implements:dec-ahejp5"]
supersedes = ["int-q6gcv0"]
paths = ["crates/hekma-engine/src/domain/runs/verbs.rs"]
tags = ["runs", "status-done"]
+++

Problem: `hekma agent pause`, `resume`, `stop` and `drain` given the id of a Run with no wire path that holds an active Run Key (a Run opened with `hekma run open --print-key` inside a self-reported agent) are refused, which is right, but the refusal says none of its model calls pass through the metering proxy. That is false: `hekma hold`, `release` and `reject` act on the same Run's calls made with its Run Key. docs/commands.md reads as if the lifecycle verbs acted on such a Run. The ruling (dec-ahejp5) keeps the refusal and makes its reason true; behaviour does not change.

Acceptance checks:
ac1: `hekma agent pause|resume|stop|drain <run>` on a Run with no wire path that holds an active Run Key is refused (exit 4). The refusal names the hold-family command to use instead (pause: `hekma hold`, resume: `hekma release`, stop and drain: `hekma reject`, with `hekma run close` as the way to end the Run) and never says none of its calls pass through the proxy. The `--dry-run` says the same.
ac2: An observed Run known only from its telemetry, a Run whose Run Key was revoked, and a Run opened without a key keep the "nothing to hold or refuse" reason, when no Run beneath them reaches the proxy either. A keyless Run with a keyed Run beneath it is told to use the hold family, as `hekma hold` acts on it. A Run held by `hekma hold` that nothing above holds, keyed or with its key since revoked, is told to `hekma release` it, never that its parent holds it.
ac3: docs/commands.md and every other page that said the lifecycle verbs act on such a Run's calls now says they act on the calls only of a Run with a wire path, and points a keyed Run to `hekma hold`, `release` and `reject`.
ac4: CHANGELOG.md and docs/RELEASE_NOTES.md say it, with no planning ids.
