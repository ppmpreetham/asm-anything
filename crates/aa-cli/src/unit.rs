use std::path::{Path, PathBuf};

use aa_core::{Contract, Lang, Repo, UnitPaths};
use aa_exec::{Fresh, Original, Session};
use aa_source::{Source, fingerprint, strip};
use miette::{IntoDiagnostic, Result};

#[derive(Debug)]
pub struct Unit {
    repo: Repo,
    paths: UnitPaths,
    contract: Contract,
    source_path: PathBuf,
    source: Source,
    fingerprint: String,
    items: Option<String>,
}

impl Unit {
    pub fn open(name: &str) -> Result<Self> {
        let repo = Repo::discover(Path::new("."))?;
        let (paths, contract) = repo.load(name)?;
        let source_path = repo.root.join(&contract.source);
        let text = std::fs::read_to_string(&source_path).into_diagnostic()?;
        let source = Source::parse(contract.lang, strip(&text, name))?;
        let function = source.function(&contract.function)?;
        let fingerprint = fingerprint(function.text());
        let items = (contract.lang == Lang::Rust).then(|| source.rust_items(&contract.function));
        Ok(Self { repo, paths, contract, source_path, source, fingerprint, items })
    }

    pub const fn paths(&self) -> &UnitPaths {
        &self.paths
    }

    pub const fn contract(&self) -> &Contract {
        &self.contract
    }

    pub fn source_path(&self) -> &Path {
        &self.source_path
    }

    pub const fn source(&self) -> &Source {
        &self.source
    }

    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    pub fn items(&self) -> Option<&str> {
        self.items.as_deref()
    }

    pub fn session(&self) -> Session<'_, Fresh> {
        let original = Original {
            source: &self.source_path,
            fingerprint: &self.fingerprint,
            rust_items: self.items.as_deref(),
            go_package: self.source.go_package(),
        };
        Session::new(&self.repo.root, &self.paths, &self.contract, original)
    }
}
