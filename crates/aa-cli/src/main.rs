mod cli;
mod commands;
mod unit;

use clap::Parser;
use miette::Result;

use cli::{Cli, Command};
use commands::{analyze, auto, doctor, enable, extract, gate, map, mcp, pipeline, rules, scaffold};

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Analyze { path, top } => analyze::run(&path, top),
        Command::Extract { file, function, unit, verify } => {
            extract::run(&file, &function, unit.as_deref(), verify.into())
        }
        Command::Scaffold { unit } => scaffold::run(&unit),
        Command::Record { unit, count, seed } => pipeline::record(&unit, count, seed),
        Command::Lint { unit } => pipeline::lint(&unit),
        Command::Expand { file, abi, symbol, typed } => pipeline::expand(&file, &abi, &symbol, typed),
        Command::Check { unit } => pipeline::check(&unit),
        Command::Fuzz { unit, count, seed } => pipeline::fuzz(&unit, count, seed),
        Command::Bench { unit, ms } => pipeline::bench(&unit, ms),
        Command::Verify { unit } => pipeline::verify(&unit),
        Command::Gate { unit, no_bench } => gate::run(&unit, !no_bench).map(|_| ()),
        Command::Enable { unit, force } => enable::enable(&unit, force),
        Command::Disable { unit } => enable::disable(&unit),
        Command::Map => map::run(),
        Command::Rules { add } => rules::run(add.as_deref()),
        Command::Doctor => doctor::run(),
        Command::Auto { file, function, agent, rounds, verify } => {
            auto::run(&file, &function, &agent, rounds, verify.into())
        }
        Command::Mcp => mcp::run(),
    }
}
