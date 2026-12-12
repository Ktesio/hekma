+++
id = "int-0ry5mg"
kind = "intent"
title = "Deferred: the refusal text of run_verb_target read only the Run's row, so for any Run without a wire path i..."
created = "2026-12-12"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hekma agent pause|resume|stop|drain <run ... aab25b88#5d12ab58"
+++

hekma agent pause|resume|stop|drain <run id> on a keyed Run with no wire path said none of its calls pass through the proxy. source_spec: docs-port findings item 32 (point 5, intent int-q6gcv0, ruling dec-ahejp5) summary: the refusal text of run_verb_target read only the Run's row, so for any Run without a wire path it said "none of its model calls pass through Hekma's metering proxy, so there is nothing to hold or refuse", though hekma hold, release and reject act on the calls such a Run makes with its Run Key. docs/commands.md read as if the lifecycle verbs acted on it. Islam's ruling (2026-12-11): the verbs stay refused, the reason becomes true. evidence: a_lifecycle_verb_on_a_keyed_run_with_no_wire_path_names_the_hold_family failed on plan stop: "stop on Run run_01M9KGN620HTA5NNCHWW3GZ3S0 is refused: on an announced Run, stop acts on its model calls (qualified: rejects further calls and ends the Lease), but none of its model calls pass through Hekma's metering proxy, so there is nothing to hold or refuse — stop the agent that hosts it, or end the Run with hekma run close run_01M9KGN620HTA5NNCHWW3GZ3S0". resolved: run_verb_target takes whether the Run reaches the proxy (dispos […] g ancestor first); a keyed Run's refusal says the verb acts on calls only for a Run with a wire path and names hekma hold, release or reject (and hekma run close); the "nothing to hold or refuse" reason stays for an observed Run known only from its telemetry, a revoked key and a Run opened without a key, when no Run beneath them reaches the proxy either (lifecycle_target reads the same reach as hekma hold, the Run and beneath it). The commands, runs and Control API pages say the same. 2026-12-11
(383 bytes left out here; the whole entry is in _bmad-output/implementation-artifacts/deferred-work.md)

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
