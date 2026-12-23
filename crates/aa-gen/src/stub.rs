use aa_core::{Arch, Contract, Lang, Target, Variant};

use super::reference::{rust_abi, rust_params};
use super::signature::kernel_prototype;

pub fn asm_stub(header: &str) -> String {
    format!("{header}AA_FUNC\n    AA_TODO\nAA_ENDFUNC\n")
}

pub fn intrinsics_stub(c: &Contract, target: Target) -> String {
    let symbol = Variant::Intrinsics(target).symbol(&c.name);
    match c.lang {
        Lang::Rust => rust_stub(c, target, &symbol),
        Lang::C | Lang::Cpp | Lang::Go => c_stub(c, target, &symbol),
    }
}

fn c_stub(c: &Contract, target: Target, symbol: &str) -> String {
    let header = match target {
        Target::A64Sve | Target::A64Sve2 => "<arm_sve.h>",
        t if t.arch() == Arch::Aarch64 => "<arm_neon.h>",
        _ => "<immintrin.h>",
    };
    format!(
        "#include <stdbool.h>\n#include <stddef.h>\n#include <stdint.h>\n#include {header}\n#include \"aa_runtime.h\"\n\nAA_TARGET(\"{}\") {} {{\n    AA_TODO;\n}}\n",
        target.c_attr(),
        kernel_prototype(c, symbol)
    )
}

fn rust_stub(c: &Contract, target: Target, symbol: &str) -> String {
    let ret = c.ret.map_or_else(String::new, |r| format!(" -> {}", r.rust()));
    format!(
        "use core::arch::{arch}::*;\n\n#[unsafe(no_mangle)]\n#[target_feature(enable = \"{feat}\")]\npub unsafe extern \"{abi}\" fn {symbol}({params}){ret} {{\n    todo!(\"AA_TODO\")\n}}\n",
        arch = target.arch(),
        feat = target.rust_features(),
        abi = rust_abi(target.arch()),
        params = rust_params(c),
    )
}
