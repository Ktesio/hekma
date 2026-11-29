+++
id = "int-ck39m0"
kind = "intent"
title = "Prove the boundary and publish the crates (prepare-only under the deployment hold)"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-7-4-prove-the-boundary-and-publish-the-crates.md#a726a145"
+++

Problem: FR-32's build-level boundary proof and the crates.io publication are the epic's distribution capstone, but the publish itself is ON HOLD by Islam's non-negotiable standing instruction (no deployments, no releases, nothing that costs money) until he says otherwise.

Acceptance checks:
ac1: Given CI, when it runs, then the embedding example compiles (and runs hermetically) and the ktesio-engine in-repo semver baseline guard is armed alongside adapter-api's.
ac2: Given the runbook, when Islam reads it, then every held deployment action is named with its exact command, order, and precondition — nothing ambiguous.
ac3: Given the repo after the story, when grepping manifests for publish = false, then it is still present (the flip is runbook content, not a code change).
ac4: Given the workspace battery, then everything passes.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-7-4-prove-the-boundary-and-publish-the-crates.md
