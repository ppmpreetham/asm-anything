use std::path::Path;

use aa_core::Lang;
use aa_exec::seeds;
use aa_gen::{asm_stub, go_stub, intrinsics_stub};
use miette::{IntoDiagnostic, Result};

use super::prompt::prompt;
use crate::unit::Unit;

fn create(path: &Path, text: &str) -> Result<bool> {
    if path.exists() {
        return Ok(false);
    }
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).into_diagnostic()?;
    std::fs::write(path, text).into_diagnostic()?;
    Ok(true)
}

pub fn run(name: &str) -> Result<()> {
    let u = Unit::open(name)?;
    let c = u.contract();
    let function = u.source().function(&c.function)?;
    let notes = if c.lang == Lang::Go { Vec::new() } else { seeds(c, u.paths(), function.text(), u.items())? };
    let mut made = Vec::new();
    for &t in &c.targets {
        let (path, text) = if c.lang == Lang::Go {
            let stub = go_stub(c, t);
            (u.paths().dir.join("go").join(stub.name), stub.text)
        } else {
            let seed = std::fs::read_to_string(u.paths().seed(t)).unwrap_or_else(|_| asm_stub(""));
            (u.paths().asm_source(t), seed)
        };
        if create(&path, &text)? {
            made.push(path);
        }
    }
    let ext = if c.lang == Lang::Rust { "rs" } else { "c" };
    for &t in c.intrinsics.iter().filter(|_| c.lang != Lang::Go) {
        let path = u.paths().intrinsics_source(t, ext);
        if create(&path, &intrinsics_stub(c, t))? {
            made.push(path);
        }
    }
    let prompt_path = u.paths().dir.join("PROMPT.md");
    std::fs::write(&prompt_path, prompt(c, u.paths())).into_diagnostic()?;
    made.iter().for_each(|p| println!("created {}", p.display()));
    notes.iter().for_each(|n| println!("note: {n}"));
    println!(
        "wrote {}\nnext: the kernels start as the compiler's -O3 output; rewrite the hot loop, then asm-anything record {name}",
        prompt_path.display()
    );
    Ok(())
}
