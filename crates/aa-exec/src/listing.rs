use std::path::Path;
use std::process::Command;

use aa_asm::import;
use aa_core::{Abi, Arch, Contract, Lang, NO_CONTRACT, Target, UnitPaths, Variant};
use aa_gen::{RUNTIME, feature_defines};
use miette::{IntoDiagnostic, Result, miette};

use super::files::write_if_changed;
use super::tool::{Tool, run};

pub const fn elf(arch: Arch) -> Abi {
    match arch {
        Arch::X86_64 => Abi::SysvElf,
        Arch::Aarch64 => Abi::A64Elf,
    }
}

pub fn seed_source(paths: &UnitPaths, t: Target) -> Result<String> {
    std::fs::read_to_string(paths.seed(t))
        .map_err(|_| miette!(help = "run `asm-anything scaffold`", "no compiler seed for {t}"))
}

pub fn kernel_source(c: &Contract, paths: &UnitPaths, v: Variant) -> Result<String> {
    match v {
        Variant::Asm(t) => std::fs::read_to_string(paths.asm_source(t)).into_diagnostic(),
        Variant::Intrinsics(t) => compiled_intrinsics(c, paths, t, &v.symbol(&c.name)),
    }
}

fn compiled_intrinsics(c: &Contract, paths: &UnitPaths, t: Target, symbol: &str) -> Result<String> {
    let dir = paths.build().join("listing");
    std::fs::create_dir_all(&dir).into_diagnostic()?;
    let out = dir.join(format!("{t}.intrinsics.s"));
    let mut cmd = if c.lang == Lang::Rust { rustc(paths, t, &out) } else { clang(paths, &dir, t, &out)? };
    let result = run(Tool::Clang, &mut cmd)?;
    if !result.status.success() {
        return Err(miette!("intrinsics for {t} do not compile:\n{}", String::from_utf8_lossy(&result.stderr)));
    }
    import(&std::fs::read_to_string(&out).into_diagnostic()?, symbol)
}

fn clang(paths: &UnitPaths, dir: &Path, t: Target, out: &Path) -> Result<Command> {
    write_if_changed(&dir.join("aa_runtime.h"), &(feature_defines() + RUNTIME))?;
    let mut cmd = Tool::Clang.command();
    cmd.arg(format!("--target={}", elf(t.arch()).triple()))
        .args([
            "-O3",
            "-S",
            "-w",
            "-ffreestanding",
            "-DAA_NO_DETECT",
            "-fno-asynchronous-unwind-tables",
            "-fno-unwind-tables",
        ])
        .args(["-fcf-protection=none", "-fno-stack-protector", NO_CONTRACT])
        .args(if t.arch() == Arch::X86_64 { &["-masm=intel"][..] } else { &[] })
        .arg("-I")
        .arg(dir)
        .arg(paths.intrinsics_source(t, "c"))
        .arg("-o")
        .arg(out);
    Ok(cmd)
}

fn rustc(paths: &UnitPaths, t: Target, out: &Path) -> Command {
    let mut cmd = Tool::Rustc.command();
    cmd.args(["--crate-type=lib", "--edition=2024", "--emit=asm", "-C", "opt-level=3", "-C", "panic=abort"])
        .args(["-C", "llvm-args=-x86-asm-syntax=intel", "--target", elf(t.arch()).triple()])
        .arg("-o")
        .arg(out)
        .arg(paths.intrinsics_source(t, "rs"));
    cmd
}
