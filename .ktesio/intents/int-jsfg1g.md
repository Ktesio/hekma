+++
id = "int-jsfg1g"
kind = "intent"
title = "hekma top actions (C6): host plans and confirmations, budget editor, reroute, remote --host, suffix ids"
created = "2026-12-13"
links = ["implements:int-rbm9yv", "implements:int-enj9yb"]
supersedes = ["int-ds1b74"]
paths = ["crates/hekma/src/top", "crates/hekma/src/cli/fanout.rs", "crates/hekma/src/cli/breach_confirm.rs", "crates/hekma/src/cli/host_client.rs", "crates/hekma/tests/top_cli.rs", "docs/top.md"]
tags = ["hekma-terminal", "cli", "status-done"]
+++

Goal: `hekma top` acts, and watches a remote host (the terminal plan's C6: Phase 5 PRs 5.2, 5.3a, 5.3b, 5.4, 5.5, Phase 7 PR 7.4 and suffix ids in find). It meets story 21.7's ac2 (pause, stop, hold and raise a limit, each confirming) and ac3 (a local or remote Service Host). The attach part of ac2 and ac4 stay open under int-rbm9yv: attach is deferred by D14 (dec-sft3qv) and not drawn.

Acceptance checks:
ac1 (5.2, D4): Given an action key, then anything that ends, parks or breaches a Run (pause, hold, drain, stop, reject, close, reroute, any budget change) and any action on more than one Run opens a dialog with the host's per-Run dry run (what it would do, from → to, the blast radius such as "pauses agent X: 3 Runs") and the matching CLI command; it defaults to no, only `y` confirms and `enter` never does; resume, release and a label edit act at once only when the plan reaches exactly that Run, and each leaves an undo line.
ac2 (keys, Appendix C #18): Given the key map, then every action key (p r h u d t w c v b e) is lower case, its capital does nothing, and no key that moves or views has an action in its other case; docs/top.md and the help overlay list the map; a test checks every letter.
ac3 (targets and timing): Given marks, `*` (the whole Selector) or the selected Run, then the action binds Run ids, the board's order holds while a dialog or a mark is open, the plan is asked again on `y` and a changed Run comes back as a new dialog with nothing done, a set token near its 10 minutes or refused (set-token-*) is minted again, and more than 1000 Selector matches shows its own error.
ac4 (threads): Given actions in flight, then each runs on its own thread, the footer's rule shows the queue, and `q` asks first and says quitting does not cancel (the host runs verbs to completion whatever the connection does).
ac5 (start a host, --read-only): Given no host, then the first action asks "This starts a Service Host on <state dir>. Continue? [y/N]" and nothing else starts one; --read-only turns every action key off and never starts a host; a host without run-dry-run is never sent an action.
ac6 (5.3a): Given the CLI's fan-out and breach warning, then their plan steps (select, set token, plan table, act body, set rows; the breach-at-once line) are pure functions shared with `top`, and the CLI's text and documents are unchanged.
ac7 (5.4): Given `b`, then the budget editor sets the selected Run's own limits (whole-number tokens, dollars through hekma_engine::parse_dollars_to_micros, `-` clears) and the breach action, flags a ceiling at or below use, and the confirm shows the host's dry run with each breach-at-once line (what warn, pause, stop and block do).
ac8 (5.5): Given `v`, then a route (`binding/route`, or empty to send the calls back) is planned and confirmed as `hekma reroute --via`.
ac9 (7.4, D13): Given `--host https://… --bearer-secret NAME [--ca-cert FILE]`, then the token resolves from the environment then secrets.toml, HTTPS goes through ureq's rustls with the webpki roots and the given CA tried in turn (no platform verifier), http is taken only on loopback, `cargo tree` shows one rustls and one ring, the header names the remote host, and the log pane says it is not available remotely.
ac10 (suffix ids): Given the find box, then the end of a Run id no loaded row matches is resolved (the host's runs-resolve, or the state directory) and a single match opens; several are listed.
ac11: Given every dialog and state, then TestBackend snapshots pin them; model tests cover target drift, re-plan, queueing, quitting, start-host and read-only; worker tests against a scripted host cover the dry run, the re-check, the token re-mint and the 1000 cap; one integration test against a real host pauses with a confirm (enter does nothing) and resumes at once with an undo line; docs/top.md, docs/commands.md, README and the CHANGELOG describe it; real light and dark captures show a stop confirm, the budget editor's breach warning, an undo line and the remote header.

Status: done
