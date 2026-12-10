+++
id = "dec-jamv76"
kind = "decision"
title = "A silent mark's cause says why: lease-expired for a lapsed Lease, idle for a Run that holds none"
created = "2026-12-10"
links = ["depends_on:int-18ddq3"]
paths = ["crates/hekma-engine/src/domain/runs/lease.rs"]
tags = ["docs-port-findings", "runs"]
source = "int-18ddq3, Islam's ruling 2026-12-10 (item 29, point 6)"
+++

Islam ruled on 2026-12-10 (item 29, point 6): the sweep records cause `idle`, not `lease-expired`, when it marks `silent` a Run that holds no Lease; Lease Runs keep `lease-expired`. Runs are in no release, so no earlier event or consumer has to be kept.

- Which one is read from the Run's stored Lease inside the sweep's own writer job (`run_lease(..).0`): the two index reads are exclusive (one requires a lapsed Lease, the other no Lease), so the stored column is the exact discriminator and `runs_going_silent` keeps its merged, batch-bounded answer.
- A wire Run that a heartbeat granted a Lease is a Lease Run from then on.
- The cause is a record only. Nothing reads it to act: the Lease renewal at a release reads the Lease column, retention copies end causes only, and no SQL constraint or conformance fixture names it.
- Rejected: keeping one cause and documenting it as "the sweep's silent mark" (the word stays false for a client that never held a Lease).
