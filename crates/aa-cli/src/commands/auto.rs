use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use aa_core::{Repo, VerifyMode};
use miette::{IntoDiagnostic, Result, bail, miette};

use super::{extract, gate, pipeline, scaffold};

pub fn run(file: &Path, function: &str, agent: &str, rounds: usize, verify: VerifyMode) -> Result<()> {
    let name = function.replace("::", "_");
    let repo = Repo::discover(file.parent().unwrap_or(Path::new(".")))?;
    let paths = repo.unit(&name);
    if !paths.contract().exists() {
        extract::run(file, function, Some(&name), verify)?;
    }
    scaffold::run(&name)?;
    if !paths.cases().exists() {
        pipeline::record(&name, 400, 1)?;
    }
    let base = std::fs::read_to_string(paths.dir.join("PROMPT.md")).into_diagnostic()?;
    let rules = std::fs::read_to_string(repo.rules()).unwrap_or_default();
    let mut feedback = String::new();
    for round in 1..=rounds {
        println!("== round {round}/{rounds}: {agent}");
        let prompt = format!(
            "{base}\n{rules}\n{feedback}\nWork in {}. Edit only the kernel files listed above, then stop.",
            repo.root.display()
        );
        ask(agent, &prompt, &repo.root)?;
        match gate::run(&name, true) {
            Ok(_) => return Ok(()),
            Err(e) => {
                let record = std::fs::read_to_string(paths.gate()).unwrap_or_default();
                feedback = format!("## The last gate failed\n\n{e}\n\n```json\n{record}\n```\n");
            }
        }
    }
    Err(miette!("`{name}` did not pass the gate in {rounds} round(s); the original stays in use"))
}

fn ask(agent: &str, prompt: &str, dir: &Path) -> Result<()> {
    let mut words = agent.split_whitespace();
    let program = words.next().ok_or_else(|| miette!("--agent is empty"))?;
    let mut child =
        Command::new(program).args(words).current_dir(dir).stdin(Stdio::piped()).spawn().into_diagnostic()?;
    child.stdin.take().ok_or_else(|| miette!("agent has no stdin"))?.write_all(prompt.as_bytes()).into_diagnostic()?;
    let status = child.wait().into_diagnostic()?;
    if !status.success() {
        bail!("the agent exited with {status}");
    }
    Ok(())
}
