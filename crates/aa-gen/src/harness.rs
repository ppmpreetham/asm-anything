use aa_core::{Abi, Access, Contract, Param, ParamKind, Variant};

use super::runtime::feature_defines;
use super::signature::{checkable, invoke, kernel_prototype, prototype};
use super::template::render;

const TEMPLATE: &str = include_str!("../templates/harness.c.tpl");

pub fn harness_c(c: &Contract, abi: Abi, with_variants: bool) -> String {
    let variants: Vec<Variant> = c.variants().filter(|v| with_variants && v.target().arch() == abi.arch()).collect();
    let decls = std::iter::once(prototype(c, &c.ref_symbol()))
        .chain(variants.iter().map(|v| kernel_prototype(c, &v.symbol(&c.name))))
        .map(|p| format!("{p};"))
        .collect::<Vec<_>>()
        .join("\n");
    let rows = std::iter::once(format!("{{\"ref\", (void *){}, 0, 0, 1}}", c.ref_symbol()))
        .chain(variants.iter().map(|&v| {
            let asm = i32::from(matches!(v, Variant::Asm(_)));
            format!(
                "{{\"{}\", (void *){}, 0x{:x}ull, {asm}, 0}}",
                v.label(),
                v.symbol(&c.name),
                v.target().feature_mask()
            )
        }))
        .collect::<Vec<_>>()
        .join(",\n    ");
    let params = c.params.iter().map(|p| param_row(c, p)).collect::<Vec<_>>().join(", ");
    let ret_float = c.ret.filter(|r| r.is_float()).map_or(0, aa_core::Scalar::size);
    render(
        TEMPLATE,
        &[
            ("features", &feature_defines()),
            ("decls", &decls),
            ("nparams", &c.params.len().to_string()),
            ("nvariants", &(variants.len() + 1).to_string()),
            ("ret_size", &c.ret.map_or(0, aa_core::Scalar::size).to_string()),
            ("ret_float", &ret_float.to_string()),
            ("ulps", &c.float_ulps.to_string()),
            ("checkable", if checkable(c, abi) { "1" } else { "0" }),
            ("params", if params.is_empty() { "{0, 0, 0, 0}" } else { &params }),
            ("variants", &rows),
            ("invoke", &invoke(c)),
        ],
    )
}

fn param_row(c: &Contract, p: &Param) -> String {
    if let ParamKind::Buffer { elem, access, .. } = p.kind {
        let code = match access {
            Access::Ro => 0,
            Access::Rw => 1,
            Access::Wo => 2,
        };
        return format!("{{1, {}, {}, {code}}}", elem.size(), i32::from(elem.is_float()));
    }
    let t = c.kernel_type(p);
    format!("{{0, {}, {}, 0}}", t.size(), i32::from(t.is_float()))
}
