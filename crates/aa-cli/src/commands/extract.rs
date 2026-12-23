use std::path::Path;

use aa_core::{Contract, Repo, VerifyMode};
use aa_source::{Source, extract};
use miette::{IntoDiagnostic, Result, WrapErr};

pub fn run(file: &Path, function: &str, unit: Option<&str>, verify: VerifyMode) -> Result<()> {
    let repo = Repo::discover(file.parent().unwrap_or(Path::new(".")))?;
    let abs = std::path::absolute(file).into_diagnostic()?;
    let rel = abs.strip_prefix(&repo.root).unwrap_or(&abs);
    let src = Source::read(&abs)?;
    let f = src.function(function)?;
    let name = unit.unwrap_or(function).replace("::", "_");
    let rel = std::path::PathBuf::from(rel.to_string_lossy().replace('\\', "/"));
    let mut raw = extract(&f, &rel, &name)?;
    raw.verify.mode = verify;
    let paths = repo.unit(&name);
    paths.write(&raw)?;
    Contract::try_from(raw).wrap_err("the extracted contract needs editing: fill each `len` marked TODO")?;
    println!("wrote {}", paths.contract().display());
    println!("next: review it, then asm-anything scaffold {name}");
    Ok(())
}
