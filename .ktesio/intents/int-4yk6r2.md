+++
id = "int-4yk6r2"
kind = "intent"
title = "Deferred: The subject-declared memory.dir delivery proof covers only the hermes builtin (an engine test ove..."
created = "2026-12-08"
links = ["touches:int-phdrb3"]
supersedes = ["int-g02h5f"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The subject-declared memory.dir delivery ... 93759c1c#ebce24ee"
+++

source_spec: _bmad-output/implementation-artifacts/spec-epic-6-retro-remediation.md (epic-6 retro #163/B11 residual) summary: The subject-declared memory.dir delivery proof covers only the hermes builtin (an engine test over the shim --dump seam); a THIRD-PARTY manifest adapter's own declared delivery is still proven only on the TCK probe twin's env var — the memory section has no subject-delivery leg for manifest subjects. evidence: Retro remediation review (blind-hunter finding on the remediation diff, 2026-09-05): closing it generally needs a subject --dump seam convention for manifest adapters, which is a contract/docs decision (document the --dump proof convention) rather than test-only work. resolved: story 15-3 (2026-10-17, Fibery 174) — the --dump subject-delivery convention is documented in docs/adapter-contract.md, and the TCK memory section carries the manifest-subject leg: a manifest subject declaring memory.dir whose launch carries --dump <path> gets its OWN delivery proven (dump echoes the managed dir through its declared env var; a --drop-env negative control proves the leg runs); adapters without a seam keep the probe-twin proof.

Deferred from: code review of spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real (2026-08-31)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
