+++
id = "int-mxqttm"
kind = "intent"
title = "Prove any adapter with the conformance test-kit"
created = "2026-12-02"
supersedes = ["int-4jr7r8"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md#fe048c27"
+++

Problem: The Adapter Contract (ktesio-adapter-api) has no systematic proof that an adapter actually honors it — "identical controls" across adapters is aspirational. ktesio-conformance ships only fixtures (MockAdapter, fake_agent, hermes_shim); the TCK it promises does not exist, and no third-party adapter has a test harness to invoke.

Acceptance checks:
ac1: Given the TCK run against the mock adapter, when all sections execute, then each of lifecycle (incl. crash), config mapping, both metering sources, memory attachment, interaction, and capability edge cases reports pass, and the report is machine-readable per capability.
ac2: Given a declaration marking pause: unsupported, when the pause section runs, then it reports not_applicable with a reason naming the declaration, and no harness panic occurs.
ac3: Given the Hermes adapter, when the TCK runs, then all sections applicable to its declaration pass and SelfReported/EngineObserved applicability matches its metering declaration.
ac4: Given a third-party adapter crate (simulated by the manifest-adapter pass), when it invokes the harness from a #[test], then it compiles against ktesio-conformance alone as a dev-dependency and yields the same report shape.
ac5: Given any section failure, when the report is produced, then every failed section is named with at least its first failure reason and the harness completes rather than aborting mid-suite.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md
