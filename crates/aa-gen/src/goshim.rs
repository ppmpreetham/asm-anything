use std::fmt::Write;

use aa_core::{Arch, Contract, ParamKind};

use super::go::{go_frame, go_visible};

const SYSV_INTS: [&str; 6] = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
const GO_INTS_X86: [&str; 9] = ["rax", "rbx", "rcx", "rdi", "rsi", "r8", "r9", "r10", "r11"];
const FP_BASE: i64 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shim {
    pub prologue: String,
    pub epilogue: String,
}

#[derive(Debug, Clone, Copy)]
struct Part {
    source: usize,
    float: bool,
    size: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoShims {
    pub kernel: Shim,
    pub seed: Shim,
    pub fp: i64,
}

fn classes(c: &Contract) -> Vec<(bool, usize)> {
    let (mut ints, mut floats) = (0, 0);
    c.params
        .iter()
        .map(|p| {
            let float = c.kernel_type(p).is_float();
            let slot = if float { &mut floats } else { &mut ints };
            *slot += 1;
            (float, *slot - 1)
        })
        .collect()
}

fn parts(c: &Contract) -> Vec<Part> {
    let class = classes(c);
    let len_of = |i: usize| c.params.iter().position(|p| matches!(p.kind, ParamKind::SliceLen { of } if of == i));
    go_visible(c)
        .flat_map(|(i, p)| match (c.is_slice_data(i), len_of(i)) {
            (true, Some(j)) => vec![
                Part { source: class[i].1, float: false, size: 8 },
                Part { source: class[j].1, float: false, size: 8 },
                Part { source: class[j].1, float: false, size: 8 },
            ],
            _ => vec![Part { source: class[i].1, float: class[i].0, size: c.kernel_type(p).size() }],
        })
        .collect()
}

fn offsets(c: &Contract) -> (Vec<i64>, Option<i64>, i64) {
    let (slots, size) = go_frame(c);
    let off = |s: &String| s.rsplit_once('+').and_then(|(_, r)| r.trim_end_matches("(FP)").parse::<i64>().ok());
    let mut all: Vec<i64> = slots.iter().filter_map(off).collect();
    let ret = c.ret.and_then(|_| all.pop());
    let frame = i64::try_from(size).unwrap_or(0) + FP_BASE;
    (all, ret, (frame + 15) / 16 * 16)
}

fn x86_store(p: Part, at: i64) -> String {
    match (p.float, p.size) {
        (true, 4) => format!("    movss dword ptr [rsp + {at}], xmm{}", p.source),
        (true, _) => format!("    movsd qword ptr [rsp + {at}], xmm{}", p.source),
        _ => format!("    mov qword ptr [rsp + {at}], {}", SYSV_INTS[p.source]),
    }
}

fn a64_store(p: Part, at: i64) -> String {
    match (p.float, p.size) {
        (true, 4) => format!("    str s{}, [sp, #{at}]", p.source),
        (true, _) => format!("    str d{}, [sp, #{at}]", p.source),
        _ => format!("    str x{}, [sp, #{at}]", p.source),
    }
}

fn result(c: &Contract, arch: Arch, at: i64) -> String {
    let float = c.ret.is_some_and(aa_core::Scalar::is_float);
    let size = c.ret.map_or(8, aa_core::Scalar::size);
    match (arch, float, size) {
        (Arch::X86_64, true, 4) => format!("    movss xmm0, dword ptr [rsp + {at}]"),
        (Arch::X86_64, true, _) => format!("    movsd xmm0, qword ptr [rsp + {at}]"),
        (Arch::X86_64, false, _) => format!("    mov rax, qword ptr [rsp + {at}]"),
        (Arch::Aarch64, true, 4) => format!("    ldr s0, [sp, #{at}]"),
        (Arch::Aarch64, true, _) => format!("    ldr d0, [sp, #{at}]"),
        (Arch::Aarch64, false, _) => format!("    ldr x0, [sp, #{at}]"),
    }
}

fn seed_loads(out: &mut String, arch: Arch, parts: &[Part], offs: &[i64]) {
    let (mut ints, mut floats) = (0usize, 0usize);
    for (p, &off) in parts.iter().zip(offs) {
        let at = FP_BASE + off;
        let slot = if p.float { &mut floats } else { &mut ints };
        let n = *slot;
        *slot += 1;
        let _ = match (arch, p.float, p.size) {
            (Arch::X86_64, true, 4) => writeln!(out, "    movss xmm{n}, dword ptr [rsp + {at}]"),
            (Arch::X86_64, true, _) => writeln!(out, "    movsd xmm{n}, qword ptr [rsp + {at}]"),
            (Arch::X86_64, false, _) => writeln!(out, "    mov {}, qword ptr [rsp + {at}]", GO_INTS_X86[n]),
            (Arch::Aarch64, true, 4) => writeln!(out, "    ldr s{n}, [sp, #{at}]"),
            (Arch::Aarch64, true, _) => writeln!(out, "    ldr d{n}, [sp, #{at}]"),
            (Arch::Aarch64, false, _) => writeln!(out, "    ldr x{n}, [sp, #{at}]"),
        };
    }
}

pub fn go_shims(c: &Contract, arch: Arch) -> GoShims {
    let parts = parts(c);
    let (offs, ret, frame) = offsets(c);
    let store = |p: Part, at: i64| if arch == Arch::X86_64 { x86_store(p, at) } else { a64_store(p, at) };
    let (mut kernel, leave) = match arch {
        Arch::X86_64 => (format!("    sub rsp, {frame}\n"), format!("    add rsp, {frame}\n    ret")),
        Arch::Aarch64 => (format!("    sub sp, sp, #{frame}\n"), format!("    add sp, sp, #{frame}\n    ret")),
    };
    for (&p, &off) in parts.iter().zip(&offs) {
        let _ = writeln!(kernel, "{}", store(p, FP_BASE + off));
    }
    let mut seed = String::with_capacity(2 * kernel.len());
    seed.push_str(&kernel);
    seed_loads(&mut seed, arch, &parts, &offs);
    if arch == Arch::X86_64 {
        seed.push_str("    pxor xmm15, xmm15\n");
    }
    let fetch = ret.map(|r| result(c, arch, FP_BASE + r) + "\n").unwrap_or_default();
    GoShims {
        kernel: Shim { prologue: kernel, epilogue: fetch + &leave },
        seed: Shim { prologue: seed, epilogue: leave },
        fp: FP_BASE,
    }
}
