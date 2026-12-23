use std::collections::BTreeSet;

use aa_core::Arch;
use miette::{Result, miette};

use super::{plan9a, plan9x};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Listing,
    Source,
}

#[derive(Debug, Clone, Copy)]
pub struct Plan9<'a> {
    pub fp: i64,
    pub epilogue: &'a str,
}

const PSEUDO: [&str; 8] = ["TEXT", "FUNCDATA", "PCDATA", "NOP", "GLOBL", "DATA", "PCALIGN", "#include"];

pub fn split(rest: &str) -> Vec<&str> {
    let mut depth = 0i32;
    let mut start = 0;
    let mut out = Vec::new();
    for (i, ch) in rest.char_indices() {
        depth += i32::from(matches!(ch, '(' | '[' | '{')) - i32::from(matches!(ch, ')' | ']' | '}'));
        if ch == ',' && depth == 0 {
            out.push(rest[start..i].trim());
            start = i + 1;
        }
    }
    out.push(rest[start..].trim());
    out.into_iter().filter(|o| !o.is_empty()).collect()
}

pub fn label(target: &str) -> String {
    if target.bytes().all(|b| b.is_ascii_digit()) { format!(".Lpc{target}") } else { format!(".L{target}") }
}

pub fn fp_offset(op: &str) -> Option<i64> {
    let inner = op.strip_suffix("(FP)")?;
    Some(inner.rsplit_once('+').and_then(|(_, n)| n.parse().ok()).unwrap_or(0))
}

fn listing(text: &str) -> Vec<(Option<u32>, &str)> {
    text.lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let (addr, pc) = (words.next()?, words.next()?);
            if !addr.starts_with("0x") || pc.len() != 5 {
                return None;
            }
            let body =
                l.split_once(")\t").map_or_else(|| l.splitn(3, char::is_whitespace).nth(2).unwrap_or(""), |(_, b)| b);
            Some((pc.parse().ok(), body.trim()))
        })
        .collect()
}

fn source(text: &str) -> Vec<(Option<u32>, &str)> {
    text.lines().map(|l| (None, l.split("//").next().unwrap_or("").trim())).filter(|(_, l)| !l.is_empty()).collect()
}

fn is_branch(arch: Arch, m: &str) -> bool {
    match arch {
        Arch::X86_64 => m.starts_with('J'),
        Arch::Aarch64 => m == "JMP" || m.starts_with('B') || m.starts_with("CB") || m.starts_with("TB"),
    }
}

pub fn from_plan9(text: &str, arch: Arch, dialect: Dialect, cx: Plan9<'_>) -> Result<String> {
    let lines = match dialect {
        Dialect::Listing => listing(text),
        Dialect::Source => source(text),
    };
    let targets: BTreeSet<u32> = lines
        .iter()
        .filter_map(|(_, l)| l.split_once(char::is_whitespace))
        .filter(|(m, _)| is_branch(arch, m))
        .filter_map(|(_, rest)| split(rest).last().and_then(|t| t.parse().ok()))
        .collect();
    let mut placed = BTreeSet::new();
    let mut out = Vec::new();
    for (pc, line) in lines {
        if let Some(name) = line.strip_suffix(':') {
            out.push(format!("{}:", label(name)));
            continue;
        }
        let (m, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        if PSEUDO.contains(&m) || m.starts_with('#') {
            continue;
        }
        if let Some(pc) = pc.filter(|p| targets.contains(p) && placed.insert(*p)) {
            out.push(format!(".Lpc{pc}:"));
        }
        let ops = split(rest);
        let lines = match arch {
            Arch::X86_64 => plan9x::insn(m, &ops, cx),
            Arch::Aarch64 => plan9a::insn(m, &ops, cx),
        }
        .ok_or_else(|| miette!("cannot translate Plan 9 instruction `{line}`"))?;
        out.extend(lines);
    }
    Ok(out.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use aa_core::Arch;
    use indoc::indoc;

    use super::{Dialect, Plan9, from_plan9};

    const CX: Plan9<'static> = Plan9 { fp: 8, epilogue: "    ret" };

    #[test]
    fn amd64_source_becomes_intel_syntax() {
        let src = indoc! {"
            #include \"textflag.h\"
            TEXT ·k(SB), NOSPLIT, $0-40
            	MOVQ buf_base+0(FP), SI
            	MOVBLZX needle+24(FP), AX
            	MOVQ AX, X0
            	PUNPCKLWL X0, X0
            	PSHUFL $0, X0, X0
            	VPCMPEQB 32(SI)(CX*1), Y0, Y1
            	CMPQ CX, $16
            	JB tail
            	CMOVQEQ R8, DX
            tail:
            	CMPB BL, AL
            	SETEQ SIB
            	MOVQ DX, ret+32(FP)
            	RET
        "};
        insta::assert_snapshot!(from_plan9(src, Arch::X86_64, Dialect::Source, CX).expect("translates"));
    }

    #[test]
    fn arm64_source_becomes_gnu_syntax() {
        let src = indoc! {"
            TEXT ·k(SB), NOSPLIT, $0-40
            	MOVD buf_base+0(FP), R0
            	MOVBU needle+24(FP), R2
            	VDUP R2, V0.B16
            loop:
            	VLD1.P 16(R0), [V1.B16]
            	VCMEQ V0.B16, V1.B16, V1.B16
            	VUADDLV V1.B16, V3
            	VMOV V3.H[0], R12
            	CMP $16, R1
            	CSEL LO, R10, R11, R10
            	CINC EQ, R9, R9
            	MOVBU (R0)(R2), R5
            	SUBS $1, R10, R10
            	BNE loop
            	MOVD R9, ret+32(FP)
            	RET
        "};
        insta::assert_snapshot!(from_plan9(src, Arch::Aarch64, Dialect::Source, CX).expect("translates"));
    }

    #[test]
    fn compiler_listing_gets_pc_labels() {
        let listing = "\t0x0000 00000 (a.go:3)\tTEXT\tp.F(SB), NOSPLIT|NOFRAME|ABIInternal, $0-32\n\t0x0000 00000 (a.go:3)\tFUNCDATA\t$0, x(SB)\n\t0x0005 00005 (a.go:3)\tXORL\tCX, CX\n\t0x0009 00009 (a.go:3)\tJMP\t16\n\t0x000b 00011 (a.go:4)\tINCQ\tCX\n\t0x0010 00016 (a.go:4)\tCMPQ\tBX, CX\n\t0x0013 00019 (a.go:4)\tJGT\t11\n\t0x0015 00021 (a.go:5)\tRET\n\t0x0000 48 89 44 24 08 31 c9  H.D$.1.\n";
        insta::assert_snapshot!(from_plan9(listing, Arch::X86_64, Dialect::Listing, CX).expect("translates"));
    }

    #[test]
    fn unknown_instruction_is_refused() {
        let src = "TEXT ·k(SB), $0\n\tCALL runtime·panic(SB)\n";
        assert!(from_plan9(src, Arch::Aarch64, Dialect::Source, CX).is_err());
    }
}
