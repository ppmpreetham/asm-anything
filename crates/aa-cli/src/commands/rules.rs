use std::io::Write;
use std::path::Path;

use aa_core::Repo;
use miette::{IntoDiagnostic, Result};

pub fn run(add: Option<&str>) -> Result<()> {
    let path = Repo::discover(Path::new("."))?.rules();
    if let Some(rule) = add {
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).into_diagnostic()?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).into_diagnostic()?;
        writeln!(f, "- {rule}").into_diagnostic()?;
    }
    print!("{}", std::fs::read_to_string(&path).unwrap_or_default());
    Ok(())
}
