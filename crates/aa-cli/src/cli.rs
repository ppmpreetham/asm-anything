use std::path::PathBuf;

use aa_core::VerifyMode;
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "asm-anything",
    version,
    about = "Hot paths in hand-written asm (x86_64 + AArch64) or intrinsics, with a fallback, checked and optionally proved"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Verification {
    Off,
    On,
    Required,
}

impl From<Verification> for VerifyMode {
    fn from(v: Verification) -> Self {
        match v {
            Verification::Off => Self::Off,
            Verification::On => Self::On,
            Verification::Required => Self::Required,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Analyze {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long, default_value_t = 20)]
        top: usize,
    },
    Extract {
        file: PathBuf,
        function: String,
        #[arg(long)]
        unit: Option<String>,
        #[arg(long, value_enum, default_value_t = Verification::Off)]
        verify: Verification,
    },
    Scaffold {
        unit: String,
    },
    Record {
        unit: String,
        #[arg(long, default_value_t = 400)]
        count: usize,
        #[arg(long, default_value_t = 1)]
        seed: u64,
    },
    Lint {
        unit: String,
    },
    Expand {
        file: PathBuf,
        #[arg(long)]
        abi: String,
        #[arg(long, default_value = "aa_kernel")]
        symbol: String,
        #[arg(long)]
        typed: bool,
    },
    Check {
        unit: String,
    },
    Fuzz {
        unit: String,
        #[arg(long, default_value_t = aa_core::FUZZ_CASES)]
        count: usize,
        #[arg(long, default_value_t = 7)]
        seed: u64,
    },
    Bench {
        unit: String,
        #[arg(long, default_value_t = 300.0)]
        ms: f64,
    },
    Verify {
        unit: String,
    },
    Gate {
        unit: String,
        #[arg(long)]
        no_bench: bool,
    },
    Enable {
        unit: String,
        #[arg(long)]
        force: bool,
    },
    Disable {
        unit: String,
    },
    Map,
    Rules {
        #[arg(long)]
        add: Option<String>,
    },
    Doctor,
    Auto {
        file: PathBuf,
        function: String,
        #[arg(long, default_value = "claude -p")]
        agent: String,
        #[arg(long, default_value_t = 3)]
        rounds: usize,
        #[arg(long, value_enum, default_value_t = Verification::Off)]
        verify: Verification,
    },
    Mcp,
}
