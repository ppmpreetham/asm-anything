use std::process::Command;

use aa_core::{Arch, Feature, host_abi};
use aa_exec::{Tool, each, elf};
use miette::Result;
use strum::IntoEnumIterator;

pub fn run() -> Result<()> {
    let host = host_abi().map_or_else(|| "unsupported".to_owned(), |a| a.to_string());
    println!("host ABI: {host}");
    let tools = [
        (Tool::Clang, "compiles -O3 seeds, assembles every variant, builds the harness"),
        (Tool::Cargo, "Rust units"),
        (Tool::Go, "Go units"),
        (Tool::Lean, "checks the Lean certificates written when `verify.lean` is set"),
    ];
    let available = each(&tools, |(tool, _)| tool.available());
    for ((tool, why), ok) in tools.into_iter().zip(available) {
        let fix = if ok { String::new() } else { format!("\n        fix: {}", tool.install()) };
        println!("{} {:<11} {why}{fix}", if ok { "ok     " } else { "missing" }, tool.program());
    }
    let installed = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    for arch in [Arch::X86_64, Arch::Aarch64] {
        let triple = elf(arch).triple();
        let ok = installed.lines().any(|l| l.trim() == triple);
        let fix = if ok { String::new() } else { format!("\n        fix: rustup target add {triple}") };
        println!(
            "{} {triple:<26} Rust -O3 seeds and intrinsics proofs for {arch}{fix}",
            if ok { "ok     " } else { "missing" }
        );
    }
    println!(
        "features the dispatcher knows: {}",
        Feature::iter().map(Feature::rust_name).collect::<Vec<_>>().join(" ")
    );
    Ok(())
}
