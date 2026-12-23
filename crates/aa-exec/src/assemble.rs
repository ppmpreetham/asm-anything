use std::path::PathBuf;

use aa_asm::{Output, expand, lint};
use aa_core::{Abi, Arch, Contract, Lang, NO_CONTRACT, UnitPaths, Variant};
use aa_gen::{RUNTIME, feature_defines, go_stub};
use miette::{IntoDiagnostic, Result};

use super::files::write_if_changed;
use super::parallel::each;
use super::tool::{Tool, run};

#[derive(Debug)]
pub struct AbiText {
    pub variant: Variant,
    pub abi: Abi,
    pub text: String,
    pub path: PathBuf,
}

pub fn unfinished(c: &Contract, paths: &UnitPaths) -> Vec<String> {
    let ext = if c.lang == Lang::Rust { "rs" } else { "c" };
    let asm = c.targets.iter().map(|&t| match c.lang {
        Lang::Go => paths.dir.join("go").join(go_stub(c, t).name),
        _ => paths.asm_source(t),
    });
    let intr = c.intrinsics.iter().filter(|_| c.lang != Lang::Go).map(|&t| paths.intrinsics_source(t, ext));
    asm.chain(intr)
        .filter(|p| std::fs::read_to_string(p).map_or(true, |s| s.contains("AA_TODO")))
        .map(|p| format!("{}: missing or still a stub (AA_TODO)", p.display()))
        .collect()
}

pub fn expand_all(c: &Contract, paths: &UnitPaths) -> Result<(Vec<AbiText>, Vec<String>)> {
    let mut problems = unfinished(c, paths);
    if c.lang == Lang::Go || !problems.is_empty() {
        return Ok((Vec::new(), problems));
    }
    let mut texts = Vec::new();
    for &t in &c.targets {
        let variant = Variant::Asm(t);
        let src = std::fs::read_to_string(paths.asm_source(t)).into_diagnostic()?;
        for abi in t.arch().abis() {
            match expand(&src, abi, &variant.symbol(&c.name), Output::Asm) {
                Ok(text) => {
                    problems.extend(lint(&text, abi, t).iter().map(|f| format!("{} {abi}: {f}", variant.label())));
                    let path = paths.generated(variant, abi);
                    std::fs::create_dir_all(path.parent().unwrap_or(&paths.dir)).into_diagnostic()?;
                    write_if_changed(&path, &text)?;
                    texts.push(AbiText { variant, abi, text, path });
                }
                Err(e) => problems.push(format!("{} {abi}: {e}", variant.label())),
            }
        }
    }
    problems.dedup();
    Ok((texts, problems))
}

pub fn assemble_all(texts: &[AbiText]) -> Result<Vec<String>> {
    each(texts, |t| {
        let obj = t.path.with_extension("o");
        let mut cmd = Tool::Clang.command();
        cmd.arg(format!("--target={}", t.abi.triple())).arg("-c").arg(&t.path).arg("-o").arg(&obj);
        if t.abi.arch() == Arch::Aarch64 {
            cmd.arg(t.variant.target().march());
        }
        let out = run(Tool::Clang, &mut cmd)?;
        Ok((!out.status.success()).then(|| {
            format!("{} {}: does not assemble\n{}", t.variant.label(), t.abi, String::from_utf8_lossy(&out.stderr))
        }))
    })
    .into_iter()
    .filter_map(Result::transpose)
    .collect()
}

pub fn compile_intrinsics(c: &Contract, paths: &UnitPaths) -> Result<Vec<String>> {
    if !matches!(c.lang, Lang::C | Lang::Cpp) {
        return Ok(Vec::new());
    }
    let dir = paths.build().join("intrinsics");
    std::fs::create_dir_all(&dir).into_diagnostic()?;
    write_if_changed(&dir.join("aa_runtime.h"), &(feature_defines() + RUNTIME))?;
    each(&c.intrinsics, |&t| {
        let abi = t.arch().abis()[0];
        let mut cmd = Tool::Clang.command();
        cmd.arg(format!("--target={}", abi.triple()))
            .args(["-O2", "-c", "-ffreestanding", "-w", "-DAA_NO_DETECT", NO_CONTRACT])
            .arg("-I")
            .arg(&dir)
            .arg(paths.intrinsics_source(t, "c"))
            .arg("-o")
            .arg(dir.join(format!("{t}.o")));
        let out = run(Tool::Clang, &mut cmd)?;
        Ok((!out.status.success())
            .then(|| format!("intr:{t}: does not compile for {abi}\n{}", String::from_utf8_lossy(&out.stderr))))
    })
    .into_iter()
    .filter_map(Result::transpose)
    .collect()
}
