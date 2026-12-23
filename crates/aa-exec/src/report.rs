#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pass {
    pub variant: String,
    pub ok: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail {
    pub case: usize,
    pub variant: String,
    pub what: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bench {
    pub variant: String,
    pub ns: f64,
}

#[derive(Debug, Default)]
pub struct Report {
    pub passes: Vec<Pass>,
    pub fails: Vec<Fail>,
    pub skipped: Vec<String>,
    pub bench: Vec<Bench>,
    pub records: Vec<String>,
    pub crash: Option<String>,
}

impl Report {
    pub fn parse(stdout: &str, stderr: &str, exited_ok: bool) -> Self {
        let mut r = stdout.lines().fold(Self::default(), |mut r, line| {
            let mut f = line.split_whitespace();
            match (f.next(), f.next(), f.next(), f.next()) {
                (Some("PASS"), Some(v), Some(ok), Some(total)) => r.passes.push(Pass {
                    variant: v.to_owned(),
                    ok: ok.parse().unwrap_or(0),
                    total: total.parse().unwrap_or(0),
                }),
                (Some("FAIL"), Some(case), Some(v), Some(kind)) => r.fails.push(Fail {
                    case: case.parse().unwrap_or(0),
                    variant: v.to_owned(),
                    what: named(&std::iter::once(kind).chain(f).collect::<Vec<_>>().join(" ")),
                }),
                (Some("SKIP"), Some(v), ..) => r.skipped.push(v.to_owned()),
                (Some("BENCH"), Some(v), Some(ns), _) => {
                    r.bench.push(Bench { variant: v.to_owned(), ns: ns.parse().unwrap_or(f64::NAN) });
                }
                (Some("E"), ..) => r.records.push(line.to_owned()),
                _ => {}
            }
            r
        });
        if !exited_ok {
            let at = stderr.lines().rev().find(|l| l.starts_with("AT "));
            r.crash = Some(at.map_or_else(
                || format!("harness failed: {}", stderr.lines().rev().take(5).collect::<Vec<_>>().join(" | ")),
                |l| {
                    let mut p = l.split_whitespace().skip(1);
                    let (case, variant, mode) =
                        (p.next().unwrap_or("?"), p.next().unwrap_or("?"), p.next().unwrap_or("?"));
                    let side = if mode == "1" { "past the end" } else { "before the start" };
                    format!("{variant} crashed on case {case}: likely an access {side} of a buffer (guard page)")
                },
            ));
        }
        r
    }

    pub fn clean(&self) -> bool {
        self.crash.is_none() && self.fails.is_empty() && self.passes.iter().all(|p| p.ok == p.total)
    }

    pub fn ns(&self, variant: &str) -> Option<f64> {
        self.bench.iter().find(|b| b.variant == variant).map(|b| b.ns)
    }
}

const X86_SAVED: [&str; 18] = [
    "rbx", "rbp", "rdi", "rsi", "r12", "r13", "r14", "r15", "xmm6", "xmm7", "xmm8", "xmm9", "xmm10", "xmm11", "xmm12",
    "xmm13", "xmm14", "xmm15",
];
const A64_SAVED: [&str; 19] = [
    "x19", "x20", "x21", "x22", "x23", "x24", "x25", "x26", "x27", "x28", "d8", "d9", "d10", "d11", "d12", "d13",
    "d14", "d15", "x29",
];

fn named(what: &str) -> String {
    let Some(mask) =
        what.strip_prefix("abi clobbered-callee-saved-mask=").and_then(|m| u64::from_str_radix(m, 16).ok())
    else {
        return what.to_owned();
    };
    let names: &[&str] = match aa_core::host_abi().map(aa_core::Abi::arch) {
        Some(aa_core::Arch::Aarch64) => &A64_SAVED,
        _ => &X86_SAVED,
    };
    let regs: Vec<&str> = names.iter().enumerate().filter(|(i, _)| mask >> i & 1 == 1).map(|(_, n)| *n).collect();
    format!("abi: clobbered callee-saved {}", regs.join(", "))
}
