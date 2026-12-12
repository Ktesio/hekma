+++
id = "int-ab1881"
kind = "intent"
title = "Deferred: on a Run whose own Run Key was revoked, release and reroute --off said calls made later with a ne..."
created = "2026-12-12"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Three slips in what Hekma says: the new-R... 53c6a477#c68f1b15"
+++

Three slips in what Hekma says: the new-Run-Key sentence of a release's qualifier, reroute --off's words and two doc comments. source_spec: docs-port findings item 32 (points 3, 4 and 6, intent int-jf9y6t) summary: on a Run whose own Run Key was revoked, release and reroute --off said calls made later with a new Run Key "are not held" while a hold still stood on the Run (a reroute --off leaves it) or on a Run above it (a release leaves it), which parks every call of the Run. hekma reroute <run> --off said "was already rerouted; nothing changed" with no reroute stored, and "rerouted" when it cleared one (words.past), and "had no reroute" was also false when a Run above reroutes the Run (the proxy uses the nearest reroute up the chain). The module header and gate()'s comment in dispositions.rs listed an observed Run among Runs with no Lease. evidence: a_revoked_key_run_is_told_its_new_run_key_calls_are_held_while_a_hold_stands failed with this Run reaches the metering proxy by no wire path, Lease or active Run Key now, nor does any Run beneath it: the reroute clears what is stored. … calls made later with a new Run Key are not held for a held Run; reroute_off_says_the_reroute_was_c […] e --off words each row once the whole set has acted, through Engine::disposition_qualifier, which skips the planner's refusals so a Run still held from above is worded from what holds it now. reroute --off says cleared its own reroute, had no reroute of its own; nothing changed and would clear its own reroute, if one is stored, alone and in a set, names a Run above that still reroutes the Run, and the --json tokens stay. The module header and gate() state the observed Lease exception. 2026-12-11
(519 bytes left out here; the whole entry is in _bmad-output/implementation-artifacts/deferred-work.md)

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
