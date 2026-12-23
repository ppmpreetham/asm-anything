use std::fmt::Write;
use std::path::Path;

use aa_core::{Access, Arch, Contract, Param, ParamKind, Target};

use super::signature::prototype;
use super::template::render;

const C_TEMPLATE: &str = include_str!("../templates/reference.c.tpl");
const RS_TEMPLATE: &str = include_str!("../templates/reference.rs.tpl");
const CARGO_TEMPLATE: &str = include_str!("../templates/reference.toml.tpl");

pub fn c_reference(c: &Contract, source: &Path) -> String {
    render(
        C_TEMPLATE,
        &[
            ("source", &source.to_string_lossy().replace('\\', "/")),
            ("prototype", &prototype(c, &c.ref_symbol())),
            ("body", &c_body(c)),
        ],
    )
}

pub fn c_body(c: &Contract) -> String {
    let args = c.params.iter().enumerate().fold(String::new(), |mut acc, (i, p)| {
        let sep = if i == 0 { "" } else { ", " };
        let _ = match &p.orig {
            Some(t) => write!(acc, "{sep}({t}){}", p.name),
            None => write!(acc, "{sep}{}", p.name),
        };
        acc
    });
    let call = format!("{}({args})", c.function);
    if c.ret.is_some() { format!("return {call};") } else { format!("{call};") }
}

pub fn rust_reference(c: &Contract, items: &str, intrinsics: &[(Target, String)]) -> (String, String) {
    let modules = intrinsics
        .iter()
        .map(|(t, src)| {
            format!("#[cfg(target_arch = \"{}\")]\npub mod intrinsics_{} {{\n{src}\n}}", t.arch(), t.ident())
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let wrapper = rust_wrapper(c, &c.ref_symbol(), "C");
    let lib = render(RS_TEMPLATE, &[("items", items), ("wrapper", &wrapper), ("intrinsics", &modules)]);
    (render(CARGO_TEMPLATE, &[("name", &c.name)]), lib)
}

pub fn rust_wrapper(c: &Contract, symbol: &str, abi: &str) -> String {
    let lets = c
        .params
        .iter()
        .enumerate()
        .filter(|&(i, _)| c.is_slice_data(i))
        .map(|(i, p)| slice_let(c, i, p))
        .collect::<Vec<_>>()
        .join("\n    ");
    let args = c
        .params
        .iter()
        .filter(|p| !matches!(p.kind, ParamKind::SliceLen { .. }))
        .map(|p| p.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let ret = c.ret.map_or_else(String::new, |r| format!(" -> {}", r.rust()));
    format!(
        "#[unsafe(no_mangle)]\npub unsafe extern \"{abi}\" fn {symbol}({}){ret} {{\n    {lets}\n    {}({args})\n}}\n",
        rust_params(c),
        c.function
    )
}

pub const fn rust_abi(arch: Arch) -> &'static str {
    match arch {
        Arch::X86_64 => "sysv64",
        Arch::Aarch64 => "C",
    }
}

pub fn rust_params(c: &Contract) -> String {
    c.params
        .iter()
        .map(|p| match p.kind {
            ParamKind::Buffer { elem, access: Access::Ro, .. } => format!("{}: *const {}", p.name, elem.rust()),
            ParamKind::Buffer { elem, .. } => format!("{}: *mut {}", p.name, elem.rust()),
            _ => format!("{}: {}", p.name, c.kernel_type(p).rust()),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn slice_let(c: &Contract, i: usize, p: &Param) -> String {
    let len = c
        .params
        .iter()
        .find(|q| matches!(q.kind, ParamKind::SliceLen { of } if of == i))
        .map_or("0", |q| q.name.as_str());
    let (empty, make) = match p.kind {
        ParamKind::Buffer { access: Access::Ro, .. } => ("&[][..]", "from_raw_parts"),
        _ => ("&mut [][..]", "from_raw_parts_mut"),
    };
    format!(
        "let {n} = if {len} == 0 {{ {empty} }} else {{ unsafe {{ core::slice::{make}({n}, {len}) }} }};",
        n = p.name
    )
}
