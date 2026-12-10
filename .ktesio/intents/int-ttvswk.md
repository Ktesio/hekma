+++
id = "int-ttvswk"
kind = "intent"
title = "The budget dry run shows what a Run with no agent would breach"
created = "2026-12-10"
links = ["implements:dec-7bqxd2"]
supersedes = ["int-p4x0zk"]
paths = ["crates/hekma/src/cli", "crates/hekma/tests"]
tags = ["item-28", "cli", "status-done"]
+++

Problem: `hekma budget set --dry-run` plans on the read-only engine, which does not serve the metering proxy, so for a Run with no agent (a binding's, announced or wire Run) it left out the breach the write would fire at once. The changelog said its dry run says so, and the output was silent. Islam's ruling (the decision this implements, item 28 slip 5): the dry run asks an already-running Service Host and shows its `fired`; with none it falls back and says so on stderr.

Acceptance checks:
ac1: Given a running Service Host and a no-agent Run whose usage is above the new ceiling, then `hekma budget set --dry-run` lists what would breach (human line and `fired` in `--json`), prints no note, and writes nothing.
ac2: Given no Service Host running, then `--dry-run` starts none to plan (no control.json), falls back to the read-only plan, and prints one stderr note saying a no-agent Run is planned without the metering proxy so a breach it would fire is not shown; human and `--json`, stdout the same shape.
ac3: Given a Selector `--dry-run`, then each Run is planned by the running host, or, with none, the same note prints once on stderr.
ac4: Given a Run with an agent, then the plan and stderr are unchanged and no note prints; the note prints only when a Run with no agent was planned without the host.
ac5: Given a host that is running but cannot give a plan (it fails, times out or does not know the route), then the dry run falls back, asks it no more for the rest of the command, and one note names that reason (no Run id in it).
ac6: docs/commands.md (budget table and `--dry-run` row), CHANGELOG.md and docs/RELEASE_NOTES.md say it, with no planning ids; fmt, clippy and check_docs pass.
ac7: Given a running host that refuses the change (for example the Run has ended), then the refusal is the dry run's answer, with the refusal's exit code, and no note prints.
ac8: Given a running host of another hekma version, then it is asked as the confirmation question asks it, with the same one stderr note naming both versions.

Status: done
