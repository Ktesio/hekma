+++
id = "int-c0j5jd"
kind = "intent"
title = "Deferred: the gallery lane runs the full TCK suite serially per manifest (~4s each today)"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-20-3-adapter-galler...~2#8abfcd1b"
+++

source_spec: spec-20-3-adapter-gallery.md (review finding: lane cost as the gallery grows) summary: the gallery lane runs the full TCK suite serially per manifest (~4s each today); pacing (subsets, parallelization, or a budget cap) is deferred until the manifest count grows. evidence: gallery_manifests.rs single-loop design; measured 3.7-3.9s per manifest at one entry. Trigger: manifest entries grow past a handful or the lane exceeds its budget on windows-latest.

Deferred from: Deferred from: spec-20-3 review triage (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
