use std::path::{Component, Path, PathBuf};

use aa_asm::{Output, expand};
use aa_core::{Access, Contract, Lang, ParamKind, Variant};
use aa_exec::import_path;
use aa_gen::{Expanded, dist_c, dist_go, dist_rust, go_package, go_signature, go_unit};
use aa_source::{Markers, inject, strip};
use miette::{IntoDiagnostic, Result, bail, miette};

use super::gate::GateRecord;
use crate::unit::Unit;

pub fn enable(name: &str, force: bool) -> Result<()> {
    let u = Unit::open(name)?;
    let c = u.contract();
    let gate: GateRecord =
        std::fs::read_to_string(u.paths().gate()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if !(force || gate.passed && gate.fingerprint == u.fingerprint()) {
        bail!(
            help = "run `asm-anything gate` first, or pass --force",
            "`{name}` has no passing gate for the current original"
        );
    }
    let order: Vec<Variant> = gate.order.iter().filter_map(|l| c.variants().find(|v| v.label() == *l)).collect();
    let order = if order.is_empty() { c.variants().collect() } else { order };
    let src = u.source();
    let f = src.function(&c.function)?;
    let dir = u.source_path().parent().ok_or_else(|| miette!("source has no directory"))?;
    let args = args(c);
    let new = match c.lang {
        Lang::C | Lang::Cpp => {
            let header = u.paths().dist().join(format!("aa_{name}.h"));
            write(&header, &c_header(&u, &order)?)?;
            let call = format!("aa_k({})", cast_args(c));
            let body = if c.ret.is_some() { format!("return {call};") } else { format!("{{ {call}; return; }}") };
            let before = format!(
                "#ifndef AA_REFERENCE\n#include \"{}\"\n#endif",
                relative(dir, &header).display().to_string().replace('\\', "/")
            );
            let body = format!(
                "#ifndef AA_REFERENCE\n    {{ aa_{name}_fn aa_k = aa_{name}_resolve(); if (aa_k) {body} }}\n#endif"
            );
            inject(&f, Markers { unit: name, before: &before, body: &body })?
        }
        Lang::Rust => {
            write(&side_file(&u), &rust_module(&u, &order)?)?;
            let before = format!("#[path = \"asm_anything_{name}.rs\"]\nmod asm_anything_{name};");
            let body = if c.ret.is_some() {
                format!("    if let Some(r) = asm_anything_{name}::call({args}) {{\n        return r;\n    }}")
            } else {
                format!("    if asm_anything_{name}::call({args}).is_some() {{\n        return;\n    }}")
            };
            inject(&f, Markers { unit: name, before: &before, body: &body })?
        }
        Lang::Go => {
            let kernel = u.paths().dir.join("go");
            dist_go(c, &c.targets).into_iter().try_for_each(|g| write(&kernel.join(g.name), &g.text))?;
            let accessor = format!("aa{}Impl", go_unit(c));
            let package = src.go_package().ok_or_else(|| miette!("no package clause"))?;
            let pkg = go_package(c);
            let side = format!(
                "package {package}\n\nimport {pkg} \"{}\"\n\nfunc {accessor}() {} {{\n\treturn {pkg}.Impl\n}}\n",
                import_path(&kernel)?,
                go_signature(c)
            );
            write(&side_file(&u), &side)?;
            let body = if c.ret.is_some() {
                format!("\tif k := {accessor}(); k != nil {{\n\t\treturn k({args})\n\t}}")
            } else {
                format!("\tif k := {accessor}(); k != nil {{\n\t\tk({args})\n\t\treturn\n\t}}")
            };
            inject(&f, Markers { unit: name, before: "", body: &body })?
        }
    };
    write(u.source_path(), &new)?;
    println!(
        "enabled `{name}` in {} (order: {})",
        u.source_path().display(),
        order.iter().map(|v| v.label()).collect::<Vec<_>>().join(" > ")
    );
    Ok(())
}

pub fn disable(name: &str) -> Result<()> {
    let u = Unit::open(name)?;
    write(u.source_path(), &strip(&std::fs::read_to_string(u.source_path()).into_diagnostic()?, name))?;
    let side = side_file(&u);
    if u.contract().lang != Lang::C && u.contract().lang != Lang::Cpp && side.exists() {
        std::fs::remove_file(side).into_diagnostic()?;
    }
    println!("disabled `{name}`: {} calls the original again", u.contract().function);
    Ok(())
}

fn side_file(u: &Unit) -> PathBuf {
    let name = &u.contract().name;
    match u.contract().lang {
        Lang::Go => u.source_path().with_file_name(format!("aa_{name}_enable.go")),
        Lang::C | Lang::Cpp | Lang::Rust => u.source_path().with_file_name(format!("asm_anything_{name}.rs")),
    }
}

fn write(path: &Path, text: &str) -> Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).into_diagnostic()?;
    std::fs::write(path, text).into_diagnostic()
}

fn expanded(u: &Unit) -> Result<Vec<(Variant, aa_core::Abi, String)>> {
    let c = u.contract();
    c.targets
        .iter()
        .flat_map(|&t| t.arch().abis().map(move |abi| (t, abi)))
        .map(|(t, abi)| {
            let v = Variant::Asm(t);
            let src = std::fs::read_to_string(u.paths().asm_source(t)).into_diagnostic()?;
            expand(&src, abi, &v.symbol(&c.name), Output::Asm).map(|text| (v, abi, text))
        })
        .collect()
}

fn intrinsics(u: &Unit, ext: &str) -> Result<Vec<(aa_core::Target, String)>> {
    u.contract()
        .intrinsics
        .iter()
        .map(|&t| std::fs::read_to_string(u.paths().intrinsics_source(t, ext)).into_diagnostic().map(|s| (t, s)))
        .collect()
}

fn c_header(u: &Unit, order: &[Variant]) -> Result<String> {
    let texts = expanded(u)?;
    let asm: Vec<Expanded<'_>> =
        texts.iter().map(|(variant, abi, text)| Expanded { variant: *variant, abi: *abi, text }).collect();
    let intr = intrinsics(u, "c")?;
    let intr: Vec<_> = intr.iter().map(|(t, s)| (*t, s.as_str())).collect();
    Ok(dist_c(u.contract(), &asm, &intr, order))
}

fn rust_module(u: &Unit, order: &[Variant]) -> Result<String> {
    let texts = expanded(u)?;
    let asm: Vec<Expanded<'_>> =
        texts.iter().map(|(variant, abi, text)| Expanded { variant: *variant, abi: *abi, text }).collect();
    let intr = intrinsics(u, "rs")?;
    let intr: Vec<_> = intr.iter().map(|(t, s)| (*t, s.as_str())).collect();
    Ok(dist_rust(u.contract(), &asm, &intr, order))
}

fn args(c: &Contract) -> String {
    c.params
        .iter()
        .filter(|p| !matches!(p.kind, ParamKind::SliceLen { .. }))
        .map(|p| p.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn cast_args(c: &Contract) -> String {
    c.params
        .iter()
        .map(|p| match p.kind {
            ParamKind::Buffer { elem, access: Access::Ro, .. } => format!("(const {} *){}", elem.c(), p.name),
            ParamKind::Buffer { elem, .. } => format!("({} *){}", elem.c(), p.name),
            _ => format!("({}){}", c.kernel_type(p).c(), p.name),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn relative(from: &Path, to: &Path) -> PathBuf {
    let (f, t): (Vec<Component<'_>>, Vec<Component<'_>>) = (from.components().collect(), to.components().collect());
    let common = f.iter().zip(&t).take_while(|(a, b)| a == b).count();
    std::iter::repeat_n(Component::ParentDir, f.len() - common).chain(t[common..].iter().copied()).collect()
}
