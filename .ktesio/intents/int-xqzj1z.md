+++
id = "int-xqzj1z"
kind = "intent"
title = "Deferred: Seams the 23-2, 23-3 and 23-4 change logs and PR bodies call untested: 23-2, a kill -9 of the Ser..."
created = "2026-12-03"
supersedes = ["int-xapnp3"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Seams the 23-2, 23-3 and 23-4 change logs... d7e4ea06#f3fc1382"
+++

source_spec: epic-23-retro-2026-12-01.md (F7) summary: Seams the 23-2, 23-3 and 23-4 change logs and PR bodies call untested: 23-2, a kill -9 of the Service Host mid Lease sweep; 23-3, the 503 writer-bound path, 50 concurrent first posts for one Run, the 409 cap through the route, and a kill -9 between posts; 23-4, reroute with a route's custodied key. 23-3 also had a test that failed once and passed on retry, and its name was lost to the run's output filter (#408 body). evidence: spec-23-2-self-announce-run-identities-and-leases.md, spec-23-3-inbound-otlp-and-observed-runs.md, spec-23-4-wire-hold-release-reroute-reject.md change logs; PR bodies #407, #408, #409. Trigger: the AI-55 independent pass over 23-2..23-4 (AI-82), or the next change to announce, inbound OTLP or reroute.

Deferred from: From the Epic 19, 22, 23 and 24 retrospectives (closeout, 2026-12-01)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
