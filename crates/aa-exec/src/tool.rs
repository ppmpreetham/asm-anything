use std::process::{Command, Output};

use miette::{IntoDiagnostic, Result, miette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Clang,
    ClangXx,
    Cargo,
    Rustc,
    Go,
    Gofmt,
    Lean,
}

impl Tool {
    pub const fn program(self) -> &'static str {
        match self {
            Self::Clang => "clang",
            Self::ClangXx => "clang++",
            Self::Cargo => "cargo",
            Self::Rustc => "rustc",
            Self::Go => "go",
            Self::Gofmt => "gofmt",
            Self::Lean => "lean",
        }
    }

    pub const fn install(self) -> &'static str {
        match self {
            Self::Clang | Self::ClangXx => "install LLVM/clang (https://releases.llvm.org)",
            Self::Cargo | Self::Rustc => "install Rust with rustup (https://rustup.rs)",
            Self::Go | Self::Gofmt => "install Go (https://go.dev/dl)",
            Self::Lean => "install Lean 4 with elan (https://lean-lang.org/install)",
        }
    }

    pub fn command(self) -> Command {
        Command::new(self.program())
    }

    pub fn available(self) -> bool {
        Command::new(self.program()).arg("--version").output().is_ok_and(|o| o.status.success())
            || (matches!(self, Self::Go | Self::Gofmt) && Command::new("go").arg("version").output().is_ok())
    }
}

pub fn run(tool: Tool, cmd: &mut Command) -> Result<Output> {
    cmd.output().map_err(|e| miette!(help = tool.install(), "cannot run `{}`: {e}", tool.program()))
}

pub fn run_ok(tool: Tool, cmd: &mut Command) -> Result<String> {
    let out = run(tool, cmd)?;
    if !out.status.success() {
        return Err(miette!(
            "`{}` failed:\n{}{}",
            tool.program(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    String::from_utf8(out.stdout).into_diagnostic()
}
