+++
id = "int-xq2jf2"
kind = "intent"
title = "Deferred: the old host's release (Registry::release_spawn_owner) cleared the spawn record's owner but not i..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@An in-place upgrade dropped an agent the ... 7ad55fb1#8d86c9c1"
+++

An in-place upgrade dropped an agent the old host had adopted, and its notice counted it as reconnected. source_spec: docs-port findings item 26 (bug 1) summary: the old host's release (Registry::release_spawn_owner) cleared the spawn record's owner but not its adoption lease, so the successor (which opens while the old host is alive) skipped an agent the old host had adopted after a restart: it ran on in its Shim with no host watching it, and the next upgrade or stop ended it. The successor's took over ... N agent(s) reconnected counted Fleet rows, so it counted the skipped agent too. evidence: reproduced on 51d06bc7 (the successor logged "adopted by another live engine" and "1 agent(s) reconnected"); crates/hekma/tests/shim_cli.rs an_upgrade_hands_over_an_agent_the_old_host_adopted failed before the fix. resolved: the release clears owner and lease; HostRecovery.skipped names what an open left to another live engine; the notice and the count sent to the old host count only held agents and name skipped ones (tests an_upgrade_hands_over_an_agent_the_old_host_adopted, release_clears_the_owner_and_the_adoption_lease, the_takeover_note_counts_only_held_agents_and_names_skipped_ones) 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
