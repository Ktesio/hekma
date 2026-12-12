+++
id = "dec-sft3qv"
kind = "decision"
title = "Hekma terminal D14: attach deferred until AD-20's raw-output switch is decided; not built"
created = "2026-12-12"
links = ["touches:int-enj9yb", "touches:int-fgbt6e", "touches:dec-xx78wm"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

Attach (live agent input and output in `top`, FR-57 and int-rbm9yv ac2) is deferred until Islam decides the AD-20 raw-output switch (int-fgbt6e ac4: record the explicit enabling switch and its authority in AD-20 before the story starts). It is not built and not drawn in `top`; the Control API serves no raw agent output, and `hekma agent logs` stays a local disk read. int-fgbt6e ac4 stays open. When Islam rules the switch, attach becomes its own intent (plan item A3).

This is not the shipped "Attach and wire control" of 0.12.0 (docs/attach.md: bindings, wire Runs, announce, hold, release, reroute and reject), which stands unchanged.
