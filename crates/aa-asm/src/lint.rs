use std::fmt;

use aa_core::{Abi, Arch, Feature, Target};
use strum::Display;

use super::cfg;
use super::insn::{Insn, Reg, family, instructions};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display)]
#[strum(serialize_all = "kebab-case")]
pub enum Rule {
    CalleeSaved,
    PlatformRegister,
    Vzeroupper,
    Isa,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub line: usize,
    pub rule: Rule,
    pub detail: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: [{}] {}", self.line, self.rule, self.detail)
    }
}

pub fn lint(text: &str, abi: Abi, target: Target) -> Vec<Finding> {
    let arch = abi.arch();
    let insns: Vec<Insn<'_>> = instructions(text).collect();
    let saved: Vec<Reg> = insns.iter().flat_map(|i| saves(i, abi)).collect();
    let protected: Vec<Reg> = abi.callee_saved().iter().filter_map(|r| family(r, arch)).collect();
    let mut findings: Vec<Finding> = insns
        .iter()
        .flat_map(|i| writes(i, arch).map(move |r| (i, r)))
        .filter_map(|(i, r)| register_finding(i, r, arch, &protected, &saved))
        .collect();
    findings.extend(vzeroupper_findings(text, &insns, arch));
    findings.extend(isa_findings(&insns, arch, target));
    findings.sort_by_key(|f| f.line);
    findings.dedup();
    findings
}

fn writes<'a>(i: &'a Insn<'a>, arch: Arch) -> impl Iterator<Item = Reg> + 'a {
    let second = matches!(i.mnemonic, "xchg" | "ldp" | "ldnp").then(|| i.operands().nth(1)).flatten();
    let implicit = (i.mnemonic == "cpuid").then_some(Reg::Gpr(3));
    let list = (arch == Arch::Aarch64 && i.mnemonic.starts_with("ld") && i.operands.starts_with('{'))
        .then(|| i.operands().next())
        .flatten()
        .into_iter()
        .flat_map(|l| l.trim_matches(['{', '}']).split(','));
    i.dest(arch).into_iter().chain(second).chain(list).filter_map(move |op| family(op.trim(), arch)).chain(implicit)
}

fn saves(i: &Insn<'_>, abi: Abi) -> Vec<Reg> {
    let arch = abi.arch();
    match (abi, i.mnemonic) {
        (Abi::SysvElf | Abi::SysvMacho | Abi::SysvCoff, "push") => {
            i.operands().filter_map(|o| family(o, arch)).collect()
        }
        (Abi::A64Elf | Abi::A64Macho | Abi::A64Coff, "stp" | "str") if i.operands.contains("[sp") => {
            i.operands().take_while(|o| !o.starts_with('[')).filter_map(|o| family(o, arch)).collect()
        }
        _ => Vec::new(),
    }
}

fn register_finding(i: &Insn<'_>, r: Reg, arch: Arch, protected: &[Reg], saved: &[Reg]) -> Option<Finding> {
    let platform = arch == Arch::Aarch64 && r == Reg::Gpr(18);
    let (rule, why) = match (platform, protected.contains(&r) && !saved.contains(&r)) {
        (true, _) => (Rule::PlatformRegister, "reserved by Apple and Windows"),
        (false, true) => (Rule::CalleeSaved, "callee-saved and never saved here"),
        (false, false) => return None,
    };
    Some(Finding {
        line: i.line,
        rule,
        detail: format!("`{} {}` writes {}, {why}", i.mnemonic, i.operands, r.name(arch)),
    })
}

fn vzeroupper_findings(text: &str, insns: &[Insn<'_>], arch: Arch) -> Vec<Finding> {
    if arch != Arch::X86_64 {
        return Vec::new();
    }
    let upper = |i: &Insn<'_>| {
        i.registers().any(|r| {
            ["ymm", "zmm"].iter().any(|p| r.strip_prefix(p).and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| n < 16))
        })
    };
    let graph = cfg::build(text, insns, arch);
    let dirty = cfg::forward(&graph, false, |i, d| insns[i].mnemonic != "vzeroupper" && (d || upper(&insns[i])));
    insns
        .iter()
        .zip(dirty)
        .filter(|(i, d)| i.mnemonic == "ret" && *d == Some(true))
        .map(|(i, _)| Finding {
            line: i.line,
            rule: Rule::Vzeroupper,
            detail: "a path that touched ymm/zmm0-15 reaches ret without vzeroupper".into(),
        })
        .collect()
}

fn isa_findings(insns: &[Insn<'_>], arch: Arch, target: Target) -> Vec<Finding> {
    let mut seen = 0u64;
    insns
        .iter()
        .filter_map(|i| required(i, arch).map(|f| (i, f)))
        .filter(|(_, f)| !target.features().contains(f))
        .filter(|(_, f)| {
            let fresh = seen & f.bit() == 0;
            seen |= f.bit();
            fresh
        })
        .map(|(i, f)| Finding {
            line: i.line,
            rule: Rule::Isa,
            detail: format!("`{}` needs {f}, which {target} does not guarantee", i.mnemonic),
        })
        .collect()
}

fn required(i: &Insn<'_>, arch: Arch) -> Option<Feature> {
    let m = i.mnemonic;
    let has = |p: &str| i.registers().any(|r| r.starts_with(p) && r[p.len()..].parse::<u8>().is_ok());
    match arch {
        Arch::X86_64 if has("zmm") || has("k") || i.operands.contains("{k") => Some(Feature::Avx512f),
        Arch::X86_64 if has("ymm") && m.starts_with("vp") => Some(Feature::Avx2),
        Arch::X86_64 if m.starts_with("vfm") || m.starts_with("vfnm") => Some(Feature::Fma),
        Arch::X86_64 if has("ymm") || (m.starts_with('v') && m != "vzeroupper") => Some(Feature::Avx),
        Arch::X86_64 => x86_scalar(m),
        Arch::Aarch64 if matches!(m, "sdot" | "udot") => Some(Feature::Dotprod),
        Arch::Aarch64 if has("z") || has("p") || m.starts_with("while") || m == "ptrue" => Some(Feature::Sve),
        Arch::Aarch64 => None,
    }
}

fn x86_scalar(m: &str) -> Option<Feature> {
    let ssse3 = ["pshufb", "palignr", "pabs", "phadd", "phsub", "pmaddubsw", "pmulhrsw", "psign"];
    let sse41 = [
        "ptest", "pminud", "pmaxud", "pminsb", "pmaxsb", "pcmpeqq", "pblendvb", "blendv", "pmovzx", "pmovsx", "pextr",
        "pinsr", "pmulld", "round", "packusdw", "pminuw", "pmaxuw",
    ];
    let sse42 = ["pcmpgtq", "crc32", "pcmpestr", "pcmpistr"];
    let bmi1 = ["tzcnt", "andn", "blsr", "blsi", "blsmsk", "bextr"];
    let bmi2 = ["pdep", "pext", "shlx", "shrx", "sarx", "rorx", "bzhi", "mulx"];
    let starts = |set: &[&str]| set.iter().any(|p| m.starts_with(p));
    [
        (starts(&ssse3), Feature::Ssse3),
        (starts(&sse41), Feature::Sse41),
        (starts(&sse42), Feature::Sse42),
        (m == "popcnt", Feature::Popcnt),
        (m == "lzcnt", Feature::Lzcnt),
        (starts(&bmi1), Feature::Bmi1),
        (starts(&bmi2), Feature::Bmi2),
    ]
    .into_iter()
    .find_map(|(hit, f)| hit.then_some(f))
}

#[cfg(test)]
mod tests {
    use aa_core::{Abi, Target};

    use crate::snap_lint;

    #[test]
    fn coff_follows_sysv_callee_saved_rules() {
        let src = indoc::indoc! {"
            mov rsi, rcx
            movdqa xmm6, xmm0
            mov rbx, rdi
            push r12
            mov r12, rdi
            pop r12
            ret
        "};
        snap_lint!("coff", src, Abi::SysvCoff, Target::X86V1);
    }

    #[test]
    fn sysv_push_pop_is_fine_but_isa_and_vzeroupper_are_not() {
        let src = indoc::indoc! {"
            push rbx
            mov rbx, rdi
            vpcmpeqb ymm0, ymm1, ymm2
            pdep rax, rbx, rcx
            pop rbx
            ret
        "};
        snap_lint!("sysv", src, Abi::SysvElf, Target::X86V2);
    }

    #[test]
    fn aarch64_saved_pair_and_x18() {
        let src = indoc::indoc! {"
            stp x19, x20, [sp, #-16]!
            mov x19, x0
            mov x21, x1
            mov x18, #1
            sdot v0.4s, v1.16b, v2.16b
            ldp x19, x20, [sp], #16
            ret
        "};
        snap_lint!("a64", src, Abi::A64Elf, Target::A64Neon);
    }
}
