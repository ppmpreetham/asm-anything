use std::path::Path;

use aa_core::Repo;
use miette::Result;

use super::gate::GateRecord;

pub fn run() -> Result<()> {
    let repo = Repo::discover(Path::new("."))?;
    let units = repo.units()?;
    if units.is_empty() {
        println!("no units yet: asm-anything analyze, then asm-anything extract <file> <function>");
    }
    for name in units {
        let (paths, c) = repo.load(&name)?;
        let gate: Option<GateRecord> =
            std::fs::read_to_string(paths.gate()).ok().and_then(|t| serde_json::from_str(&t).ok());
        let status = match &gate {
            Some(g) if g.passed => "gate passed",
            Some(_) => "gate failed",
            None if paths.cases().exists() => "recorded",
            None => "extracted",
        };
        let best = gate.and_then(|g| g.speedups.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)));
        println!(
            "{name:<20} {:<5} {}::{} | {} variants | verify {:?} | {status}{}",
            format!("{:?}", c.lang).to_lowercase(),
            c.source.display(),
            c.function,
            c.variants().count(),
            c.verify.mode,
            best.map(|(v, x)| format!(" | best {v} {x:.2}x")).unwrap_or_default()
        );
    }
    Ok(())
}
