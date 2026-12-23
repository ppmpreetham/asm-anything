[package]
name = "aa_ref_{{name}}"
version = "0.0.0"
edition = "2024"
publish = false

[lib]
path = "lib.rs"
crate-type = ["staticlib"]

[profile.release]
opt-level = 3
panic = "abort"
debug = false

[workspace]
