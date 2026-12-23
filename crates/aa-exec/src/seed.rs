use std::fmt::Write;
use std::path::Path;
use std::process::Command;

use aa_asm::import;
use aa_core::{Abi, Arch, Contract, Lang, NO_CONTRACT, Target, UnitPaths, Variant};
use aa_gen::{c_seed, rust_seed};
use miette::{IntoDiagnostic, Result, miette};

use super::parallel::each;
use super::tool::{Tool, run};

const fn seed_abi(arch: Arch) -> Abi {
    match arch {
        Arch::X86_64 => Abi::SysvElf,
        Arch::Aarch64 => Abi::A64Elf,
    }
}

pub fn seeds(c: &Contract, paths: &UnitPaths, function: &str, items: Option<&str>) -> Result<Vec<String>> {
    std::fs::create_dir_all(paths.dir.join("seed")).into_diagnostic()?;
    let failures = each(&c.targets, |&t| seed(c, paths, function, items, t).err().map(|e| format!("seed {t}: {e}")));
    Ok(failures.into_iter().flatten().collect())
}

fn seed(c: &Contract, paths: &UnitPaths, function: &str, items: Option<&str>, t: Target) -> Result<()> {
    let dir = paths.dir.join("seed");
    let symbol = Variant::Asm(t).symbol(&c.name);
    let listing = dir.join(format!("{t}.compiler.s"));
    let mut cmd = match c.lang {
        Lang::C | Lang::Cpp => c_command(c, &dir, function, t, &symbol, &listing)?,
        Lang::Rust => rust_command(c, &dir, items.unwrap_or(function), t, &symbol, &listing)?,
        Lang::Go => return Err(miette!("Go kernels start from the Plan 9 stub")),
    };
    let out = run(Tool::Clang, &mut cmd)?;
    if !out.status.success() {
        return Err(miette!(
            "{}",
            String::from_utf8_lossy(&out.stderr).lines().take(3).collect::<Vec<_>>().join(" | ")
        ));
    }
    let compiled = std::fs::read_to_string(&listing).into_diagnostic()?;
    std::fs::write(paths.seed(t), import(&compiled, &symbol)?).into_diagnostic()
}

fn c_command(c: &Contract, dir: &Path, function: &str, t: Target, symbol: &str, listing: &Path) -> Result<Command> {
    let file = dir.join(format!("{t}.{}", if c.lang == Lang::Cpp { "cpp" } else { "c" }));
    std::fs::write(&file, c_seed(c, function, symbol)).into_diagnostic()?;
    let mut cmd = Tool::Clang.command();
    cmd.arg(format!("--target={}", seed_abi(t.arch()).triple()))
        .args([
            "-O3",
            "-S",
            "-w",
            "-ffreestanding",
            "-fno-builtin",
            "-fno-asynchronous-unwind-tables",
            "-fno-unwind-tables",
        ])
        .args(["-fcf-protection=none", "-fno-stack-protector", NO_CONTRACT, t.march()])
        .args(if t.arch() == Arch::X86_64 { &["-masm=intel"][..] } else { &[] })
        .arg(&file)
        .arg("-o")
        .arg(listing);
    Ok(cmd)
}

fn rust_command(c: &Contract, dir: &Path, items: &str, t: Target, symbol: &str, listing: &Path) -> Result<Command> {
    let file = dir.join(format!("{t}.rs"));
    std::fs::write(&file, rust_seed(c, items, symbol)).into_diagnostic()?;
    let features = t.rust_features().split(',').fold(String::new(), |mut s, f| {
        let _ = write!(s, "{}+{f}", if s.is_empty() { "" } else { "," });
        s
    });
    let mut cmd = Tool::Rustc.command();
    cmd.args(["--crate-type=lib", "--edition=2024", "--emit=asm", "-C", "opt-level=3", "-C", "panic=abort"])
        .args(["-C", "llvm-args=-x86-asm-syntax=intel", "--target", seed_abi(t.arch()).triple(), "-C"])
        .arg(format!("target-feature={features}"))
        .arg("-o")
        .arg(listing)
        .arg(&file);
    Ok(cmd)
}
