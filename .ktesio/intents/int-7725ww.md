+++
id = "int-7725ww"
kind = "intent"
title = "Freeze and publish the Adapter Contract v1"
created = "2026-11-29"
supersedes = ["int-6z4fbp"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-6-6-freeze-and-publish-the-adapter-contract-v1.md#ac8e757b"
+++

Problem: The Adapter Contract is a seed (0.4.0) whose version string is parsed then ignored — nothing negotiates, no compatibility rule exists, the memory wire surface Epic 5 deferred is still missing, and the contract has never been proven against a second agent. Epics bind 6.6 to apply 6.4+6.5 feedback, tag contract v1, make incompatible loading fail naming BOTH versions plus the compatibility rule (FR-30), publish contract docs with the versioning/deprecation policy (NFR-7, AI-68), and freeze the deferred --json memory wire — v1 must NOT tag with that surface still deferred (epics.md...

Acceptance checks:
ac1: Given a manifest whose contract major differs from the engine's, when registering, then loading fails naming BOTH versions and quoting the compatibility rule; a same-major manifest loads.
ac2: Given the frozen contract, when reading the docs page, then the versioning policy, deprecation policy (as ratified), CP/R resolutions, and the semver-gate dormancy are all stated — no open "TBD" text.
ac3: Given the memory commands, when invoked with --json, then the documents carry the typed snake_case backing/guarantee keys verbatim and their key-sets are pinned by exact-match fixtures with every optional field populated.
ac4: Given the 4-3 frozen assertions, when the workspace test suite runs, then the re-pinned key-sets (including the ONE memory edit) pass and no other frozen set changed.
ac5: Given the repo after the story, when reading the story file's Ratified-decisions section, then every CP-6.5-a…f and R1-R11 carries an explicit verdict — none silently dropped.
ac6: Given AI-64, when the adversarial mutation pass runs, then every closed hole is re-verified by re-applying its original mutation, and freeze fixtures populate every optional field.
ac7: The contract page: trait surface, CP/R verdict table, Versioning + verbatim ratified deprecation policy. [adapter-contract.md:1](../../docs/adapter-contract.md#L1)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-6-6-freeze-and-publish-the-adapter-contract-v1.md
