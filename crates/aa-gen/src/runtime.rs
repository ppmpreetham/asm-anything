use std::fmt::Write;

use aa_core::Feature;
use strum::IntoEnumIterator;

pub const RUNTIME: &str = include_str!("../../../runtime/aa_runtime.h");
pub const HARNESS: &str = include_str!("../../../runtime/aa_harness.h");
pub const MODES: &str = include_str!("../../../runtime/aa_modes.h");
pub const CHECK_X86: &str = include_str!("../../../runtime/aa_check_x86_64.S");
pub const CHECK_A64: &str = include_str!("../../../runtime/aa_check_aarch64.S");

pub fn feature_defines() -> String {
    Feature::iter().fold(String::from("#ifndef AA_F_SSE2\n"), |mut s, f| {
        let _ = writeln!(s, "#define {} 0x{:x}ull", f.c_macro(), f.bit());
        s
    }) + "#endif\n"
}
