+++
id = "asm-vkm23r"
kind = "assumption"
title = "A lift renews a Lease that lapsed while its Run was parked for one Lease term from the lift"
created = "2026-12-03"
links = ["implements:int-m06vn1"]
paths = ["crates/hekma-engine/src/domain/runs/lease.rs"]
tags = ["sweep"]
confidence = 0.85
leash = 50
+++

Ruled by the coordinator in the review of PR #513: on a lift (release, resume, a re-arm that clears a pause latch, or the end of a Run above), a freed Run whose Lease lapsed while its calls were parked gets lease_expires_at = lift time + the engine's Lease term (it could not heartbeat while parked); a live Lease is left alone. The term is the engine's LeaseOptions::lease_secs, carried on the writer's store (LeaseTerm, set at engine open) so the lift paths need no new parameters.
