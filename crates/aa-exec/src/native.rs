use std::ffi::OsString;
use std::path::{Path, PathBuf};

use aa_asm::{Output, expand};
use aa_core::{Abi, Arch, Lang, NO_CONTRACT, Variant, exe, host_abi};
use aa_gen::{CHECK_A64, CHECK_X86, HARNESS, MODES, RUNTIME, c_reference, feature_defines, harness_c, rust_reference};
use miette::{IntoDiagnostic, Result, miette};

use super::context::Context;
use super::files::write_if_changed;
use super::tool::{Tool, run_ok};

pub fn build(s: &Context<'_>, with_variants: bool) -> Result<PathBuf> {
    let abi = host_abi().ok_or_else(|| miette!("this host is neither x86_64 nor aarch64"))?;
    let (c, dir) = (s.contract, s.paths.build());
    let runtime = feature_defines() + RUNTIME;
    for (name, text) in [("aa_runtime.h", runtime.as_str()), ("aa_harness.h", HARNESS), ("aa_modes.h", MODES)] {
        write_if_changed(&dir.join(name), text)?;
    }
    let check = if abi.arch() == Arch::X86_64 { CHECK_X86 } else { CHECK_A64 };
    let mut inputs: Vec<OsString> = vec![
        write(&dir, "harness.c", &harness_c(c, abi, with_variants))?,
        write(&dir, "aa_check.s", &expand(check, abi, "aa_checked_call", Output::Asm)?)?,
    ];
    for &t in c.targets.iter().filter(|t| with_variants && t.arch() == abi.arch()) {
        let v = Variant::Asm(t);
        let src = std::fs::read_to_string(s.paths.asm_source(t)).into_diagnostic()?;
        let text = expand(&src, abi, &v.symbol(&c.name), Output::Asm).map_err(|e| miette!("{}: {e}", v.label()))?;
        inputs.push(write(&dir, &format!("{t}.s"), &text)?);
    }
    let mut cmd = match c.lang {
        Lang::Cpp => {
            let obj = dir.join("reference.o");
            run_ok(
                Tool::ClangXx,
                Tool::ClangXx
                    .command()
                    .args(flags(s))
                    .arg("-c")
                    .arg(write(&dir, "reference.cpp", &c_reference(c, s.original.source))?)
                    .arg("-o")
                    .arg(&obj),
            )?;
            let mut cmd = Tool::ClangXx.command();
            cmd.arg("-x").arg("c").arg(inputs.remove(0)).arg("-x").arg("none").arg(obj);
            cmd
        }
        Lang::C => {
            inputs.push(write(&dir, "reference.c", &c_reference(c, s.original.source))?);
            Tool::Clang.command()
        }
        Lang::Rust => {
            inputs.extend(rust_staticlib(s, abi, &dir)?);
            Tool::Clang.command()
        }
        Lang::Go => return Err(miette!("Go units use the Go backend")),
    };
    if c.lang != Lang::Rust && with_variants {
        let intr = c.intrinsics.iter().filter(|t| t.arch() == abi.arch());
        inputs.extend(intr.map(|&t| s.paths.intrinsics_source(t, "c").into_os_string()));
    }
    let out = dir.join(exe("harness"));
    run_ok(Tool::Clang, cmd.args(flags(s)).args(&inputs).arg("-o").arg(&out))?;
    Ok(out)
}

fn write(dir: &Path, name: &str, text: &str) -> Result<OsString> {
    let path = dir.join(name);
    write_if_changed(&path, text)?;
    Ok(path.into_os_string())
}

fn flags(s: &Context<'_>) -> Vec<OsString> {
    let c = s.contract;
    let src_dir = s.original.source.parent().unwrap_or(s.root);
    ["-O2", "-w", "-g0", NO_CONTRACT]
        .into_iter()
        .map(OsString::from)
        .chain(
            [s.paths.build(), src_dir.to_path_buf()]
                .into_iter()
                .flat_map(|d| [OsString::from("-I"), d.into_os_string()]),
        )
        .chain(c.include.iter().flat_map(|d| [OsString::from("-I"), s.root.join(d).into_os_string()]))
        .chain(c.defines.iter().map(|d| OsString::from(format!("-D{d}"))))
        .collect()
}

fn rust_staticlib(s: &Context<'_>, abi: Abi, dir: &Path) -> Result<Vec<OsString>> {
    let c = s.contract;
    let intr = c
        .intrinsics
        .iter()
        .map(|&t| std::fs::read_to_string(s.paths.intrinsics_source(t, "rs")).into_diagnostic().map(|src| (t, src)))
        .collect::<Result<Vec<_>>>()?;
    let (manifest, lib) = rust_reference(c, s.original.rust_items.unwrap_or_default(), &intr);
    let crate_dir = dir.join("rsref");
    std::fs::create_dir_all(&crate_dir).into_diagnostic()?;
    write(&crate_dir, "Cargo.toml", &manifest)?;
    write(&crate_dir, "lib.rs", &lib)?;
    let target_dir = crate_dir.join("target");
    let out = Tool::Cargo
        .command()
        .args(["rustc", "--release", "--quiet", "--color", "never", "--manifest-path"])
        .arg(crate_dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target_dir)
        .args(["--", "--print", "native-static-libs"])
        .output()
        .into_diagnostic()?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(miette!("the Rust reference crate does not build:\n{stderr}"));
    }
    let name = if abi.is_coff() { format!("aa_ref_{}.lib", c.name) } else { format!("libaa_ref_{}.a", c.name) };
    let libs = stderr
        .lines()
        .find_map(|l| l.split_once("native-static-libs:").map(|(_, r)| r.trim().to_owned()))
        .unwrap_or_default();
    Ok(std::iter::once(target_dir.join("release").join(name).into_os_string())
        .chain(
            libs.split_whitespace().filter(|l| !l.starts_with('/')).map(|l| {
                OsString::from(l.strip_suffix(".lib").map_or_else(|| l.to_owned(), |stem| format!("-l{stem}")))
            }),
        )
        .collect())
}
