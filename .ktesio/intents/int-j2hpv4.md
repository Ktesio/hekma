+++
id = "int-j2hpv4"
kind = "intent"
title = "Deferred: TCK harness is non-configurable"
created = "2026-12-08"
links = ["touches:int-mxqttm"]
supersedes = ["int-fyz2tk"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@TCK harness is non-configurable 46b2b410#eb3c1f92"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md summary: TCK harness is non-configurable — private 30s section timeout, fixed temp state root, no per-section selection — limiting third-party CI environments. evidence: Story 6-4 adversarial review (blind-hunter); API-surface design beyond story 6-4's captured intent; candidate for a future ergonomics story alongside the 6-6 contract freeze. resolved: story 15-3 (2026-10-17) — additive TckConfig (section_timeout, state_root, SectionSelection) + run_conformance_with; run_conformance/run_mock_conformance delegate to the Default byte-for-byte (both consumer suites green untouched), subset runs yield fewer entries in the fixed order with the report shape unchanged (schema_version stays 1).

Deferred from: code review of spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real (2026-08-31)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
