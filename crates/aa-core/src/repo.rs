use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, Result, WrapErr, bail};

use super::config::{ASM_DIR, CASES_FILE, GATE_FILE, RULES_FILE, UNIT_FILE};
use super::contract::{Contract, RawContract};
use super::target::{Abi, Target, Variant};

#[derive(Debug)]
pub struct Repo {
    pub root: PathBuf,
}

impl Repo {
    pub fn discover(start: &Path) -> Result<Self> {
        let start =
            std::path::absolute(if start.as_os_str().is_empty() { Path::new(".") } else { start }).into_diagnostic()?;
        let root = start
            .ancestors()
            .find(|d| [ASM_DIR, ".git", "Cargo.toml", "go.mod"].iter().any(|m| d.join(m).exists()))
            .unwrap_or(&start)
            .to_path_buf();
        Ok(Self { root })
    }

    pub fn unit(&self, name: &str) -> UnitPaths {
        UnitPaths { dir: self.root.join(ASM_DIR).join(name) }
    }

    pub fn units(&self) -> Result<Vec<String>> {
        let dir = self.root.join(ASM_DIR);
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .into_diagnostic()?
            .filter_map(Result::ok)
            .filter(|e| e.path().join(UNIT_FILE).is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort_unstable();
        Ok(names)
    }

    pub fn rules(&self) -> PathBuf {
        self.root.join(ASM_DIR).join(RULES_FILE)
    }

    pub fn load(&self, name: &str) -> Result<(UnitPaths, Contract)> {
        let paths = self.unit(name);
        if !paths.contract().is_file() {
            bail!("no unit `{name}` at {} (run `asm-anything extract`)", paths.dir.display());
        }
        let contract = paths.read()?;
        Ok((paths, contract))
    }
}

#[derive(Debug)]
pub struct UnitPaths {
    pub dir: PathBuf,
}

impl UnitPaths {
    pub fn contract(&self) -> PathBuf {
        self.dir.join(UNIT_FILE)
    }

    pub fn read(&self) -> Result<Contract> {
        let text = std::fs::read_to_string(self.contract()).into_diagnostic()?;
        toml::from_str::<RawContract>(&text)
            .into_diagnostic()
            .and_then(Contract::try_from)
            .wrap_err_with(|| format!("in {}", self.contract().display()))
    }

    pub fn write(&self, raw: &RawContract) -> Result<()> {
        std::fs::create_dir_all(&self.dir).into_diagnostic()?;
        let text = toml::to_string_pretty(raw).into_diagnostic()?;
        std::fs::write(self.contract(), text).into_diagnostic()
    }

    pub fn asm_source(&self, target: Target) -> PathBuf {
        self.dir.join("asm").join(format!("{target}.S"))
    }

    pub fn intrinsics_source(&self, target: Target, ext: &str) -> PathBuf {
        self.dir.join("intrinsics").join(format!("{target}.{ext}"))
    }

    pub fn generated(&self, variant: Variant, abi: Abi) -> PathBuf {
        self.build().join("gen").join(format!("{}.{abi}.s", variant.target()))
    }

    pub fn typed(&self, target: Target) -> PathBuf {
        self.dir.join("verify").join(format!("{target}.typed.s"))
    }

    pub fn seed(&self, target: Target) -> PathBuf {
        self.dir.join("seed").join(format!("{target}.s"))
    }

    pub fn cases(&self) -> PathBuf {
        self.dir.join(CASES_FILE)
    }

    pub fn gate(&self) -> PathBuf {
        self.dir.join(GATE_FILE)
    }

    pub fn build(&self) -> PathBuf {
        self.dir.join("build")
    }

    pub fn dist(&self) -> PathBuf {
        self.dir.join("dist")
    }

    pub fn verify_dir(&self) -> PathBuf {
        self.dir.join("verify")
    }
}
