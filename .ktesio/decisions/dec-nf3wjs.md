+++
id = "dec-nf3wjs"
kind = "decision"
title = "Hekma terminal D13: remote top trusts webpki roots plus an optional --ca-cert"
created = "2026-12-12"
links = ["touches:int-enj9yb"]
paths = ["crates/hekma/Cargo.toml"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

Remote `hekma top --host https://...` trusts the webpki roots plus an optional `--ca-cert <file>`. It does not use the platform verifier: `security-framework` (macOS) and `schannel` (Windows) would break the boundary rule and the no-OS-`cfg` rule. Remote `top` is phase 7 (0.15.0 or later); this fixes the trust model so the Control API client in phase 4 is not designed against it.
