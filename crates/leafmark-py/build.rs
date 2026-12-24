//! Link arguments for a Python extension module (`-undefined dynamic_lookup` on macOS), so plain
//! `cargo build`/`cargo test --workspace` link the cdylib the way maturin does.
fn main() {
    pyo3_build_config::add_extension_module_link_args();
}
