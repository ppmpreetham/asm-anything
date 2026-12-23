use std::fmt::Write;

use aa_core::{Abi, Arch, Contract, Target, Variant};

use super::runtime::{RUNTIME, feature_defines};
use super::signature::{c_params, kernel_prototype};
use super::template::render;

const TEMPLATE: &str = include_str!("../templates/dist.h.tpl");

#[derive(Debug, Clone, Copy)]
pub struct Expanded<'a> {
    pub variant: Variant,
    pub abi: Abi,
    pub text: &'a str,
}

const fn host_cond(abi: Abi) -> &'static str {
    match abi {
        Abi::SysvCoff => "defined(AA_HOST_X86_64) && defined(_WIN32)",
        Abi::SysvMacho => "defined(AA_HOST_X86_64) && defined(__APPLE__)",
        Abi::SysvElf => "defined(AA_HOST_X86_64) && !defined(_WIN32) && !defined(__APPLE__)",
        Abi::A64Coff => "defined(AA_HOST_AARCH64) && defined(_WIN32)",
        Abi::A64Macho => "defined(AA_HOST_AARCH64) && defined(__APPLE__)",
        Abi::A64Elf => "defined(AA_HOST_AARCH64) && !defined(_WIN32) && !defined(__APPLE__)",
    }
}

const fn arch_cond(arch: Arch) -> &'static str {
    match arch {
        Arch::X86_64 => "defined(AA_HOST_X86_64)",
        Arch::Aarch64 => "defined(AA_HOST_AARCH64)",
    }
}

fn have(c: &Contract, v: Variant) -> String {
    format!("AA_HAVE_{}", v.symbol(&c.name).to_ascii_uppercase())
}

fn asm_block(c: &Contract, abi: Abi, asm: &[Expanded<'_>]) -> String {
    let mine = || asm.iter().filter(move |e| e.abi == abi);
    let body = mine().fold(String::new(), |mut s, e| {
        e.text.lines().for_each(|l| {
            let _ = writeln!(s, "    \"{}\\n\"", l.replace('\\', "\\\\").replace('"', "\\\""));
        });
        s
    });
    let decls = mine().fold(String::new(), |mut s, e| {
        let _ = writeln!(s, "{};\n#define {} 1", kernel_prototype(c, &e.variant.symbol(&c.name)), have(c, e.variant));
        s
    });
    format!("#if {}\n__asm__(\n{body});\n{decls}#endif\n", host_cond(abi))
}

pub fn dist_c(c: &Contract, asm: &[Expanded<'_>], intrinsics: &[(Target, &str)], order: &[Variant]) -> String {
    let abis = [Abi::SysvCoff, Abi::SysvMacho, Abi::SysvElf, Abi::A64Coff, Abi::A64Macho, Abi::A64Elf];
    let asm_blocks =
        abis.iter().filter(|&&a| asm.iter().any(|e| e.abi == a)).map(|&a| asm_block(c, a, asm)).collect::<String>();
    let intr = intrinsics.iter().fold(String::new(), |mut s, (t, src)| {
        let src = src.lines().filter(|l| !l.contains("\"aa_runtime.h\"")).collect::<Vec<_>>().join("\n");
        let _ =
            writeln!(s, "#if {}\n{src}\n#define {} 1\n#endif", arch_cond(t.arch()), have(c, Variant::Intrinsics(*t)));
        s
    });
    let picks = order.iter().fold(String::new(), |mut s, &v| {
        let _ = writeln!(
            s,
            "#ifdef {h}\n    if ((cpu & 0x{m:x}ull) == 0x{m:x}ull) return {sym};\n#endif",
            h = have(c, v),
            m = v.target().feature_mask(),
            sym = v.symbol(&c.name)
        );
        s
    });
    render(
        TEMPLATE,
        &[
            ("guard", &format!("AA_{}_H", c.name.to_ascii_uppercase())),
            ("features", &feature_defines()),
            ("runtime", RUNTIME),
            ("unit", &c.name),
            ("ret", c.ret_text()),
            ("params", &c_params(c)),
            ("asm", &asm_blocks),
            ("intrinsics", &intr),
            ("picks", &picks),
        ],
    )
}
