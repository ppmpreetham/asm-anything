use std::path::{Path, PathBuf};

use aa_core::Arch;
use aa_gen::{dist_go, go_arch, go_harness, go_unit};
use miette::{IntoDiagnostic, Result, miette};

use super::backend::Backend;
use super::context::Context;
use super::parallel::each;
use super::tool::{Tool, run_ok};

pub fn kernel_dir(s: &Context<'_>) -> PathBuf {
    s.paths.dir.join("go")
}

pub fn import_path(dir: &Path) -> Result<String> {
    let module_dir = dir
        .ancestors()
        .find(|d| d.join("go.mod").is_file())
        .ok_or_else(|| miette!("no go.mod above {}", dir.display()))?;
    let module = std::fs::read_to_string(module_dir.join("go.mod"))
        .into_diagnostic()?
        .lines()
        .find_map(|l| l.strip_prefix("module ").map(|m| m.trim().to_owned()))
        .ok_or_else(|| miette!("go.mod has no module line"))?;
    let rel = dir.strip_prefix(module_dir).into_diagnostic()?;
    Ok(rel.components().fold(module, |acc, c| format!("{acc}/{}", c.as_os_str().to_string_lossy())))
}

pub fn build(s: &Context<'_>) -> Result<Backend> {
    let c = s.contract;
    let dir = kernel_dir(s);
    std::fs::create_dir_all(&dir).into_diagnostic()?;
    for f in dist_go(c, &c.targets) {
        std::fs::write(dir.join(&f.name), f.text).into_diagnostic()?;
    }
    let pkg_dir = s.original.source.parent().ok_or_else(|| miette!("source has no directory"))?;
    let package =
        s.original.go_package.ok_or_else(|| miette!("no package clause in {}", s.original.source.display()))?;
    let test = go_harness(c, package, &import_path(&dir)?);
    std::fs::write(pkg_dir.join(&test.name), test.text).into_diagnostic()?;
    run_ok(Tool::Gofmt, Tool::Gofmt.command().arg("-w").arg(pkg_dir.join(&test.name)).arg(&dir))?;
    let vets = [(dir.as_path(), Some(Arch::X86_64)), (dir.as_path(), Some(Arch::Aarch64)), (pkg_dir, None)];
    each(&vets, |&(at, arch)| {
        let mut cmd = Tool::Go.command();
        cmd.current_dir(at).args(["vet", "."]);
        if let Some(arch) = arch {
            cmd.env("GOARCH", go_arch(arch));
        }
        run_ok(Tool::Go, &mut cmd)
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    Ok(Backend::Go { dir: pkg_dir.to_path_buf(), test: format!("TestAsmAnything{}", go_unit(c)) })
}
