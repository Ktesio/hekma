+++
id = "dec-b2xk8t"
kind = "decision"
title = "Every child kind ends with its parent: opened, parent-hint and announced"
created = "2026-12-08"
links = ["depends_on:dec-ryffsq", "implements:int-0m56ax"]
paths = ["crates/hekma-engine/src/domain/runs/ops.rs", "docs/runs.md", "docs/announce.md"]
tags = ["runs", "sweep"]
source = "Islam, 2026-12-08, AskUserQuestion"
+++

Islam's ruling 2026-12-08, asked directly by AskUserQuestion ("All three end"). Settles the open question of int-0m56ax under dec-ryffsq: when a parent Run ends, by any path, every open Run beneath it ends with cause `parent-ended` and its Run Keys and refresh credentials are revoked. That covers children opened with `hekma run open` or `POST /v0/runs`, children a parent hint (`x-hekma-run`) created, and announced children (`x-hekma-announce`). A binding's split Runs are top-level, not children. Rejected: sparing hint children (the sweep would end them later); ending only opened children (an announced child could keep its own Run Key alive by heartbeat).
