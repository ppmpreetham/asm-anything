use aa_core::Arch;

#[derive(Debug, Clone, Copy)]
pub struct Insn<'a> {
    pub line: usize,
    pub mnemonic: &'a str,
    pub operands: &'a str,
}

impl<'a> Insn<'a> {
    pub fn operands(&self) -> impl Iterator<Item = &'a str> {
        let mut depth = 0i32;
        self.operands
            .split(move |c: char| {
                depth += i32::from(matches!(c, '[' | '{' | '(')) - i32::from(matches!(c, ']' | '}' | ')'));
                c == ',' && depth == 0
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn registers(&self) -> impl Iterator<Item = &'a str> {
        self.operands.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| !w.is_empty())
    }

    pub fn dest(&self, arch: Arch) -> Option<&'a str> {
        (!no_dest(self.mnemonic, arch)).then(|| self.operands().next()).flatten()
    }
}

pub fn instructions(text: &str) -> impl Iterator<Item = Insn<'_>> {
    text.lines().enumerate().filter_map(|(i, l)| {
        let l = l.trim();
        let skip = l.is_empty() || l.starts_with(['.', '#', '/']) || l.ends_with(':');
        (!skip).then(|| {
            let (mnemonic, operands) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
            Insn { line: i + 1, mnemonic, operands: operands.trim() }
        })
    })
}

fn no_dest(m: &str, arch: Arch) -> bool {
    match arch {
        Arch::X86_64 => {
            matches!(
                m,
                "cmp" | "test" | "ptest" | "vptest" | "bt" | "push" | "call" | "ret" | "jmp" | "nop" | "vzeroupper"
            ) || m.starts_with('j')
                || m.starts_with("prefetch")
                || m.ends_with("comiss")
                || m.ends_with("comisd")
                || m.starts_with("kortest")
                || m.starts_with("ktest")
        }
        Arch::Aarch64 => {
            m.starts_with("st")
                || m.starts_with("b.")
                || matches!(
                    m,
                    "cmp"
                        | "cmn"
                        | "tst"
                        | "b"
                        | "bl"
                        | "br"
                        | "blr"
                        | "ret"
                        | "cbz"
                        | "cbnz"
                        | "tbz"
                        | "tbnz"
                        | "fcmp"
                        | "prfm"
                        | "nop"
                )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reg {
    Gpr(u8),
    Vec(u8),
}

impl Reg {
    pub fn name(self, arch: Arch) -> String {
        match (self, arch) {
            (Self::Gpr(n), Arch::X86_64) => {
                X86_GPRS.get(usize::from(n)).map_or_else(|| format!("r{n}"), |g| g[0].to_owned())
            }
            (Self::Vec(n), Arch::X86_64) => format!("xmm{n}"),
            (Self::Gpr(n), Arch::Aarch64) => format!("x{n}"),
            (Self::Vec(n), Arch::Aarch64) => format!("v{n}"),
        }
    }
}

const X86_GPRS: [[&str; 5]; 8] = [
    ["rax", "eax", "ax", "al", "ah"],
    ["rcx", "ecx", "cx", "cl", "ch"],
    ["rdx", "edx", "dx", "dl", "dh"],
    ["rbx", "ebx", "bx", "bl", "bh"],
    ["rsp", "esp", "sp", "spl", "spl"],
    ["rbp", "ebp", "bp", "bpl", "bpl"],
    ["rsi", "esi", "si", "sil", "sil"],
    ["rdi", "edi", "di", "dil", "dil"],
];

pub fn family(reg: &str, arch: Arch) -> Option<Reg> {
    let mut buf = [0u8; 16];
    let lower = buf.get_mut(..reg.len())?;
    lower.copy_from_slice(reg.as_bytes());
    lower.make_ascii_lowercase();
    let r = std::str::from_utf8(lower).ok()?;
    match arch {
        Arch::X86_64 => x86_family(r),
        Arch::Aarch64 => a64_family(r),
    }
}

fn x86_family(r: &str) -> Option<Reg> {
    let legacy = X86_GPRS.iter().zip(0u8..).find_map(|(names, n)| names.contains(&r).then_some(Reg::Gpr(n)));
    let numbered = || {
        r.strip_prefix('r')
            .map(|s| s.trim_end_matches(['d', 'w', 'b']))
            .and_then(|n| n.parse::<u8>().ok())
            .filter(|n| (8..16).contains(n))
            .map(Reg::Gpr)
    };
    let vector = || {
        ["xmm", "ymm", "zmm"].iter().find_map(|p| r.strip_prefix(p)).and_then(|n| n.parse::<u8>().ok()).map(Reg::Vec)
    };
    legacy.or_else(numbered).or_else(vector)
}

fn a64_family(r: &str) -> Option<Reg> {
    let base = r.split('.').next().unwrap_or(r);
    let (kind, n) = base.split_at(1.min(base.len()));
    n.parse::<u8>().ok().and_then(|n| match kind {
        "x" | "w" => Some(Reg::Gpr(n)),
        "v" | "q" | "d" | "s" | "h" | "b" => Some(Reg::Vec(n)),
        _ => None,
    })
}
