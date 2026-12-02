+++
id = "int-p94wbh"
kind = "intent"
title = "Self-announce, run identities and Leases"
created = "2026-12-02"
links = ["depends_on:int-5edzte", "depends_on:int-vcqynm"]
supersedes = ["int-db962e"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-23-2-self-announce-run-identities-and-leases.md#8b7a5ceb"
+++

Problem: A framework or plain client that Hekma did not start can only become a wire Run by accident — a hint split or a binding's shared Run — and only on its first call: Hekma learns the Run exists when traffic arrives, cannot tell one client's job from another's beneath the same binding before that, and never learns a discovered Run went away (23-1's wire Runs stay open forever; the cap bounds them instead of the truth). The hk_ann_ announce credentials 23-1 issues are inert — nothing accepts one, the Heartbeat route family has no route, and 22-1's authority matrix refuses a Run Ke...

Split into 2 parts with 19 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-2-self-announce-run-identities-and-leases.md
