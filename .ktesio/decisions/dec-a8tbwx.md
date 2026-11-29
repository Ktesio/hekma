+++
id = "dec-a8tbwx"
kind = "decision"
title = "Architecture: Stack"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Stack#6087dfb8"
+++

*Seed — pins read from the workspace (`cargo tree`, 2026-10-30); the code's Cargo.lock owns exact versions.*

| Name | Version |
| --- | --- |
| Rust (edition) | 2021+ (existing) |
| clap (derive) | 4 (existing) |
| miette (kt only) | 7 (existing) |
| thiserror | 2 (existing) |
| serde / serde_json | 1 (existing) |
| indicatif / console / dialoguer | 0.18 / 0.16 / 0.12 (existing, kt only) |
| tokio | 1.54 (in-tree 2026-10-30) |
| axum / hyper | 0.8.9 / 1.12 (in-tree; AD-20) |
| rustls / tokio-rustls / hyper-rustls | 0.23 / 0.26 / 0.27 (in-tree; TLS beyond loopback, AD-20, AD-26; ring provider) |
| getrandom | in-tree (token and ULID randomness, AD-22, AD-25) |
| rusqlite | bundled, in-tree (AD-6, AD-27) |
| git (external) | shell-out, no libgit2 (ADOPTED) |

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
