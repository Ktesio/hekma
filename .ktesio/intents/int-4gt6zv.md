+++
id = "int-4gt6zv"
kind = "intent"
title = "Deferred: the single-Run act path in hold.rs returned the diagnostic without a document, unlike the lifecyc..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A refused hold of one Run printed no resu... ee146f17#8a5c5ba2"
+++

A refused hold of one Run printed no results document under --json. source_spec: docs-port findings item 30 (point 3, intent int-58936x) summary: the single-Run act path in hold.rs returned the diagnostic without a document, unlike the lifecycle verbs. evidence: a_run_reached_only_by_its_run_key_is_held_released_and_rejected_by_the_cli failed with hold json: EOF while parsing a value. resolved: the refusal is a refused row of the document, same exit code. 2026-12-11

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 46e11f9be084
