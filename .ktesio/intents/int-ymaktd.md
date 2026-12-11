+++
id = "int-ymaktd"
kind = "intent"
title = "Deferred: each member's still_parked was worded right after its own act, from the state then, while a set a..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A set resume or release told a Run it sta... 844840a5#1066d072"
+++

A set resume or release told a Run it stayed parked for a hold the same set lifted. source_spec: docs-port findings item 31 (point 1, intent int-sm5vxj) summary: each member's still_parked was worded right after its own act, from the state then, while a set acts concurrently (resume) or one Run at a time in set order (release). A child could answer "a Run above it is held" though the set resumed or released its parent, and hekma run show read it active. Islam's ruling (2026-12-11, dec-j6cet5): the acts stay as they are and each sentence is written after the whole set has acted. evidence: a_set_resume_does_not_tell_a_run_it_stays_parked_for_a_hold_the_set_lifts failed with left: [Some("its calls stay parked: a Run above it is held (until that Run is released)"), None] right: [None, None], and a_set_release_listing_a_child_first_does_not_tell_it_a_parent_the_set_releases_is_held with the same sentence on the child. resolved: settle (resume) and disposition_set (release) read each acted member's sentence again from the published snapshot (Engine::parked_now) once the set is done. 2026-12-11

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at dbe434c8ac74
