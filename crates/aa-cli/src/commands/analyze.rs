use std::path::Path;

use aa_source::analyze;
use miette::Result;

pub fn run(path: &Path, top: usize) -> Result<()> {
    let found = analyze(path);
    if found.is_empty() {
        println!("no functions with loops found under {}", path.display());
        return Ok(());
    }
    println!("{:>5}  {:<40} {:<28} {:<24} risks", "score", "function", "file", "shapes");
    for c in found.iter().take(top) {
        let join = |v: &[String]| if v.is_empty() { "-".to_owned() } else { v.join(",") };
        println!(
            "{:>5}  {:<40} {:<28} {:<24} {}",
            c.score,
            c.function,
            format!("{}:{}", c.file.display(), c.line),
            join(&c.shapes.iter().map(ToString::to_string).collect::<Vec<_>>()),
            join(&c.risks.iter().map(ToString::to_string).collect::<Vec<_>>()),
        );
    }
    println!("\nnext: asm-anything extract <file> <function>");
    Ok(())
}
