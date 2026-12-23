use std::fmt::Write;

use aa_core::{Abi, Arch, Contract, Lang, ParamKind, UnitPaths, VerifyMode};
use aa_gen::{go_frame, go_stub};

const RULES: &str = include_str!("../../templates/rules.md");

pub fn prompt(c: &Contract, paths: &UnitPaths) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# Port `{}` ({}) to hand-written kernels\n", c.function, c.source.display());
    let _ = writeln!(
        s,
        "Unit `{}`. Contract: `{}`. Every variant must behave exactly like the original.\n",
        c.name,
        paths.contract().display()
    );
    let _ = writeln!(
        s,
        "## Parameters\n\n| # | name | kind | x86_64 (SysV on every OS) | AArch64 |\n|---|---|---|---|---|"
    );
    for (i, p) in c.params.iter().enumerate() {
        let kind = match p.kind {
            ParamKind::Buffer { elem, access, len } => format!("{access:?} buffer of {} x {elem}", c.len_text(len)),
            ParamKind::Scalar(t) => t.to_string(),
            ParamKind::SliceLen { of } => format!("length of `{}`", c.params[of].name),
        };
        let reg = |abi: Abi| abi.int_args().get(i).map_or_else(|| "stack".to_owned(), |r| (*r).to_owned());
        let _ = writeln!(s, "| {i} | `{}` | {kind} | {} | {} |", p.name, reg(Abi::SysvElf), reg(Abi::A64Elf));
    }
    let _ = writeln!(s, "\nReturns: `{}`.\n\n## Files to write\n", c.ret.map_or("void", aa_core::Scalar::rust));
    for &t in &c.targets {
        let file = if c.lang == Lang::Go { paths.dir.join("go").join(go_stub(c, t).name) } else { paths.asm_source(t) };
        let _ = writeln!(
            s,
            "- `{}`: asm for {t} (features: {:?}); compiler seed: `{}`",
            file.display(),
            t.features(),
            paths.seed(t).display()
        );
    }
    for &t in c.intrinsics.iter().filter(|_| c.lang != Lang::Go) {
        let ext = if c.lang == Lang::Rust { "rs" } else { "c" };
        let _ = writeln!(s, "- `{}`: intrinsics for {t}", paths.intrinsics_source(t, ext).display());
    }
    if c.lang == Lang::Go {
        let (slots, frame) = go_frame(c);
        let _ = writeln!(s, "\nGo ABI0 frame (${frame}): {}", slots.join(", "));
    }
    let _ = writeln!(s, "\n{RULES}");
    let _ = writeln!(s, "Scratch registers: x86_64: {}; AArch64: {}.", scratch(Arch::X86_64), scratch(Arch::Aarch64));
    if c.verify.mode != VerifyMode::Off {
        let _ = writeln!(
            s,
            "\n## Formal verification is {:?}\n\n`asm-anything verify {}` proves every variant equivalent to its `-O3` seed for every length 0..={} at several alignments and at boundary lengths, memory-safe, and ABI-correct. It reports counterexamples with concrete inputs. Use integer SIMD it models (see docs/VERIFY.md); a `cannot model` verdict means rewrite that instruction.",
            c.verify.mode, c.name, c.verify.bound
        );
    }
    let _ = writeln!(
        s,
        "\n## Done means\n\n`asm-anything gate {}` passes: lint + assemble on every ABI, every recorded case, fuzzing, guard pages, register clobber checks, speed >= {:.2}x{}.",
        c.name,
        c.min_speedup,
        if c.verify.mode == VerifyMode::Off { "" } else { ", and the verification policy" }
    );
    s
}

const fn scratch(arch: Arch) -> &'static str {
    match arch {
        Arch::X86_64 => {
            "rax, rcx, rdx, rsi, rdi, r8-r11 and every xmm/ymm/zmm register; rbx, rbp, r12-r15 are callee-saved"
        }
        Arch::Aarch64 => "x0-x17 and v0-v7, v16-v31; never x18",
    }
}
