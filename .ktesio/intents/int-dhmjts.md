+++
id = "int-dhmjts"
kind = "intent"
title = "The budget dry run shows what a Run with no agent would breach"
created = "2026-12-09"
links = ["implements:dec-wpwp0a"]
paths = ["crates/hekma/src/cli", "crates/hekma/tests"]
tags = ["item-28", "cli"]
+++

Problem: `hekma budget set --dry-run` plans on the read-only engine, which does not serve the metering proxy, so for a Run with no agent (a binding's, announced or wire Run) it left out the breach the write would fire at once. The changelog said its dry run says so, and the output was silent. Islam's ruling (dec-wpwp0a, item 28 slip 5): the dry run asks an already-running Service Host (never starts one) and shows its `fired`; with none it falls back and says so on stderr.

Acceptance checks:
ac1: Given a running Service Host and a no-agent Run whose usage is above the new ceiling, then `hekma budget set --dry-run` lists what would breach (human line and `fired` in `--json`), prints no note, and writes nothing.
ac2: Given no Service Host running, then `--dry-run` starts none (no control.json), falls back to the read-only plan, and prints one stderr note saying a no-agent Run is planned without the metering proxy so a breach it would fire is not shown; human and `--json`, stdout unchanged in shape.
ac3: Given a Selector `--dry-run`, then each Run is planned by the running host, or, with none, the same note prints once on stderr.
ac4: Given a Run with an agent, then the plan and stderr are unchanged and no note prints; the note prints only when a Run with no agent was planned without the host.
ac5: Given a host that is running but cannot give a plan (it fails, times out or does not know the route), then the dry run falls back, asks it no more for the rest of the command, and one note names that reason.
ac6: docs/commands.md (budget table and `--dry-run` row), CHANGELOG.md and docs/RELEASE_NOTES.md say it, with no planning ids; fmt, clippy and check_docs pass.

Status: open
