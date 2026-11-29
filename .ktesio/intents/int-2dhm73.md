+++
id = "int-2dhm73"
kind = "intent"
title = "Deferred: check_docs strips #fragment targets, so the gallery's deep anchors (adapter-contract.md#…, agen..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-20-3-adapter-galler...#f57b0088"
+++

source_spec: spec-20-3-adapter-gallery.md (review finding: fragment anchors unvalidated) summary: check_docs strips #fragment targets, so the gallery's deep anchors (adapter-contract.md#…, agents.md#the-re-validation-duty) break silently when a heading is reworded — fragment-existence validation is deferred. evidence: scripts/check_docs.py validate_link skips http(s) and fragments (:242-248); ten gallery pages lean on deep anchors. Trigger: the first heading reword breaks a gallery link.

Deferred from: Deferred from: spec-20-3 review triage (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
