use std::fmt::Write;

use aa_core::{Arch, Contract, Feature, Target};
use strum::IntoEnumIterator;

use super::go::{GoFile, go_arch, go_package, go_signature, go_symbol};
use super::template::render;

const KERNEL: &str = include_str!("../templates/go_kernel.go.tpl");
const CPU_AMD64: &str = include_str!("../templates/go_cpu_amd64.s.tpl");
const AMD64: &str = include_str!("../templates/go_kernel_amd64.go.tpl");

pub fn dist_go(c: &Contract, order: &[Target]) -> Vec<GoFile> {
    let pkg = go_package(c);
    let sig = go_signature(c);
    let decl = |t: &Target| format!("//go:noescape\nfunc {}{}\n", go_symbol(*t), sig.trim_start_matches("func"));
    let arch_file = |arch: Arch, check: &dyn Fn(Target) -> String| {
        let mine: Vec<&Target> = order.iter().filter(|t| t.arch() == arch).collect();
        let decls = mine.iter().map(|t| decl(t)).collect::<Vec<_>>().join("\n");
        let rows = mine.iter().fold(String::new(), |mut s, t| {
            let _ = writeln!(s, "\t{{Name: \"asm:{t}\", Available: {}, Fn: {}}},", check(**t), go_symbol(**t));
            s
        });
        (decls, rows)
    };
    let (x_decls, x_rows) = arch_file(Arch::X86_64, &|t| format!("aaHas(0x{:x})", t.feature_mask()));
    let (a_decls, a_rows) = arch_file(Arch::Aarch64, &|t| (t == Target::A64Neon).to_string());
    let tags = [Arch::X86_64, Arch::Aarch64].map(go_arch).join(" && !");
    vec![
        GoFile { name: "kernel.go".into(), text: render(KERNEL, &[("package", &pkg), ("sig", &sig)]) },
        GoFile { name: "kernel_amd64.go".into(), text: amd64(&pkg, &x_decls, &x_rows) },
        GoFile { name: "cpu_amd64.s".into(), text: CPU_AMD64.to_owned() },
        GoFile {
            name: "kernel_arm64.go".into(),
            text: format!("//go:build arm64\n\npackage {pkg}\n\n{a_decls}\nvar Variants = []Variant{{\n{a_rows}}}\n"),
        },
        GoFile {
            name: "kernel_other.go".into(),
            text: format!("//go:build !{tags}\n\npackage {pkg}\n\nvar Variants []Variant\n"),
        },
    ]
}

fn amd64(pkg: &str, decls: &str, rows: &str) -> String {
    let bits: Vec<(&str, String)> = Feature::iter().map(|f| (<&str>::from(f), format!("0x{:x}", f.bit()))).collect();
    let vars: Vec<(&str, &str)> = [("package", pkg), ("decls", decls), ("rows", rows)]
        .into_iter()
        .chain(bits.iter().map(|(k, v)| (*k, v.as_str())))
        .collect();
    render(AMD64, &vars)
}
