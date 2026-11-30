//! The `hkm` binary — the short alias for `hekma`. Both names run the
//! same CLI implementation (the crate library); `hkm --version` reports
//! the shared `hekma` identity so version checks match either binary.

#[cfg(not(tarpaulin_include))]
fn main() {
    hekma::main_entry();
}
