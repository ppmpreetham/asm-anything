use std::fmt::Write;

use aa_core::{Abi, Access, Arch, Contract, ParamKind, Target, Variant};

use super::dist_c::Expanded;
use super::reference::{rust_abi, rust_params};
use super::template::render;

const TEMPLATE: &str = include_str!("../templates/dist.rs.tpl");

const fn cfg(abi: Abi) -> &'static str {
    match abi {
        Abi::SysvCoff => "all(target_arch = \"x86_64\", target_os = \"windows\")",
        Abi::SysvMacho => "all(target_arch = \"x86_64\", target_vendor = \"apple\")",
        Abi::SysvElf => "all(target_arch = \"x86_64\", not(target_os = \"windows\"), not(target_vendor = \"apple\"))",
        Abi::A64Coff => "all(target_arch = \"aarch64\", target_os = \"windows\")",
        Abi::A64Macho => "all(target_arch = \"aarch64\", target_vendor = \"apple\")",
        Abi::A64Elf => "all(target_arch = \"aarch64\", not(target_os = \"windows\"), not(target_vendor = \"apple\"))",
    }
}

fn kernel_type(c: &Contract, abi: &str) -> String {
    let params = c
        .params
        .iter()
        .map(|p| match p.kind {
            ParamKind::Buffer { elem, access: Access::Ro, .. } => format!("*const {}", elem.rust()),
            ParamKind::Buffer { elem, .. } => format!("*mut {}", elem.rust()),
            _ => c.kernel_type(p).rust().to_owned(),
        })
        .collect::<Vec<_>>()
        .join(", ");
    let ret = c.ret.map_or_else(String::new, |r| format!(" -> {}", r.rust()));
    format!("unsafe extern \"{abi}\" fn({params}){ret}")
}

fn call_args(c: &Contract) -> String {
    c.params.iter().enumerate().fold(String::new(), |mut s, (i, p)| {
        let sep = if i == 0 { "" } else { ", " };
        let _ = match p.kind {
            ParamKind::Buffer { access: Access::Ro, .. } if c.is_slice_data(i) => write!(s, "{sep}{}.as_ptr()", p.name),
            ParamKind::Buffer { .. } if c.is_slice_data(i) => write!(s, "{sep}{}.as_mut_ptr()", p.name),
            ParamKind::SliceLen { of } => write!(s, "{sep}{}.len()", c.params[of].name),
            _ => write!(s, "{sep}{}", p.name),
        };
        s
    })
}

fn outer_params(c: &Contract) -> String {
    c.params
        .iter()
        .filter(|p| !matches!(p.kind, ParamKind::SliceLen { .. }))
        .map(|p| format!("{}: {}", p.name, p.orig.as_deref().unwrap_or_else(|| c.kernel_type(p).rust())))
        .collect::<Vec<_>>()
        .join(", ")
}

fn detect(t: Target) -> String {
    let mac = match t.arch() {
        Arch::X86_64 => "is_x86_feature_detected",
        Arch::Aarch64 => "is_aarch64_feature_detected",
    };
    t.features().iter().map(|f| format!("std::arch::{mac}!(\"{}\")", f.rust_name())).collect::<Vec<_>>().join(" && ")
}

pub fn dist_rust(c: &Contract, asm: &[Expanded<'_>], intrinsics: &[(Target, &str)], order: &[Variant]) -> String {
    let blocks = asm.iter().fold(String::new(), |mut s, e| {
        let _ = writeln!(
            s,
            "#[cfg({cfg})]\ncore::arch::global_asm!(r#\"{text}\"#, options(raw));\n#[cfg({cfg})]\nunsafe extern \"{abi}\" {{\n    fn {sym}({params}){ret};\n}}\n",
            cfg = cfg(e.abi),
            text = e.text.lines().filter(|l| !l.ends_with("_syntax noprefix") && !l.ends_with("_syntax prefix")).collect::<Vec<_>>().join("\n"),
            sym = e.variant.symbol(&c.name),
            abi = rust_abi(e.abi.arch()),
            params = rust_params(c),
            ret = c.ret.map_or_else(String::new, |r| format!(" -> {}", r.rust())),
        );
        s
    });
    let intr = intrinsics.iter().fold(String::new(), |mut s, (t, src)| {
        let _ = writeln!(s, "#[cfg(target_arch = \"{}\")]\nmod intrinsics_{} {{\n{src}\n}}\n", t.arch(), t.ident());
        s
    });
    let picks = order.iter().fold(String::new(), |mut s, &v| {
        let path = match v {
            Variant::Asm(_) => v.symbol(&c.name),
            Variant::Intrinsics(t) => format!("intrinsics_{}::{}", t.ident(), v.symbol(&c.name)),
        };
        let gate = match v {
            Variant::Asm(t) => asm.iter().filter(|e| e.variant == Variant::Asm(t)).map(|e| cfg(e.abi)).collect::<Vec<_>>().join(", "),
            Variant::Intrinsics(t) => format!("target_arch = \"{}\"", t.arch()),
        };
        let _ = writeln!(s, "    #[cfg(any({gate}))]\n    {{\n        if {} {{\n            return Some({path} as Kernel);\n        }}\n    }}", detect(v.target()));
        s
    });
    let ret = c.ret.map_or("()", aa_core::Scalar::rust);
    render(
        TEMPLATE,
        &[
            ("asm", &blocks),
            ("intrinsics", &intr),
            ("kernel_x86", &kernel_type(c, rust_abi(Arch::X86_64))),
            ("kernel_other", &kernel_type(c, rust_abi(Arch::Aarch64))),
            ("picks", &picks),
            ("params", &outer_params(c)),
            ("ret", ret),
            ("args", &call_args(c)),
        ],
    )
}
