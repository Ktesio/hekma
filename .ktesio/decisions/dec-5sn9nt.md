+++
id = "dec-5sn9nt"
kind = "decision"
title = "A Run's end no longer frees what it held beneath: those Runs end"
created = "2026-12-08"
links = ["depends_on:dec-b2xk8t", "depends_on:dec-8gcj5g"]
supersedes = ["asm-g0psqa"]
paths = ["crates/hekma-engine/src/domain/runs/ops.rs"]
tags = ["runs", "sweep"]
source = "int-0m56ax build, 2026-12-08"
+++

A consequence of Islam's ruling that every child ends with its parent (dec-ryffsq, dec-b2xk8t, 2026-12-08), recorded so older text is not read as current.

Replaces the lift beneath an ended Run (asm-g0psqa): a Run that ends no longer frees what it held or parked; ops::move_to ends every open Run beneath it. A hold release still frees (ops::free_held_below).

In int-rw5zzp and int-eyz7kc (an agent's pause holds every Run it started), the cases where a Run between ends and the Runs beneath stay held (ac1) or are freed (ac4) can no longer happen: those Runs end. Their remaining cases need an open Run beneath an ended one, which only a pre-release state database can hold; the tests seed it (ended_by_an_earlier_version) and the walk past an ended Run stays as a defence. Runs are in no release yet, so no upgrade pass ends such Runs (asm-q41dqy).
