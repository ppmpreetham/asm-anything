use aa_core::{Contract, Lang};

use super::reference::{c_body, rust_wrapper};
use super::signature::prototype;

const SPECIFIERS: [&str; 4] = ["static ", "inline ", "__inline ", "extern "];

pub fn c_seed(c: &Contract, function: &str, symbol: &str) -> String {
    let mut original = function.trim_start();
    while let Some(rest) = SPECIFIERS.iter().find_map(|s| original.strip_prefix(s)) {
        original = rest.trim_start();
    }
    let linkage = if c.lang == Lang::Cpp { "extern \"C\" " } else { "" };
    format!(
        "#include <stdbool.h>\n#include <stddef.h>\n#include <stdint.h>\n\nstatic inline __attribute__((always_inline)) {original}\n\n{linkage}{} {{\n    {}\n}}\n",
        prototype(c, symbol),
        c_body(c)
    )
}

pub fn rust_seed(c: &Contract, items: &str, symbol: &str) -> String {
    format!("#![allow(dead_code, unused)]\n\n{items}\n\n{}", rust_wrapper(c, symbol, "C"))
}
