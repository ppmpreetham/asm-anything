use super::plan9::{Plan9, fp_offset, label};

const CONDITIONS: [&str; 16] =
    ["EQ", "NE", "CS", "HS", "CC", "LO", "MI", "PL", "VS", "VC", "HI", "LS", "GE", "LT", "GT", "LE"];

const ARITH: [&str; 18] = [
    "ADD", "ADDS", "SUB", "SUBS", "AND", "ANDS", "ORR", "EOR", "BIC", "LSL", "LSR", "ASR", "ROR", "MUL", "UDIV",
    "SDIV", "ORN", "EON",
];

const OTHER: [&str; 16] = [
    "NEG", "MVN", "CMP", "CMN", "TST", "CSEL", "CSINC", "CSINV", "CSNEG", "CSET", "CSETM", "CINC", "CINV", "CNEG",
    "MADD", "MSUB",
];

fn arrangement(t: &str) -> Option<&'static str> {
    Some(match t {
        "B8" => "8b",
        "B16" => "16b",
        "H4" => "4h",
        "H8" => "8h",
        "S2" => "2s",
        "S4" => "4s",
        "D1" => "1d",
        "D2" => "2d",
        _ => return None,
    })
}

fn gpr(name: &str, wide: bool) -> Option<String> {
    let prefix = if wide { 'x' } else { 'w' };
    match name {
        "ZR" => Some(format!("{prefix}zr")),
        "RSP" => Some("sp".to_owned()),
        "g" => Some(format!("{prefix}28")),
        _ => name.strip_prefix('R')?.parse::<u8>().ok().filter(|n| *n <= 30).map(|n| format!("{prefix}{n}")),
    }
}

fn freg(name: &str, double: bool) -> Option<String> {
    let n: u8 = name.strip_prefix('F')?.parse().ok()?;
    Some(format!("{}{n}", if double { 'd' } else { 's' }))
}

fn vreg(name: &str) -> Option<String> {
    let rest = name.strip_prefix('V')?;
    let (n, kind) = rest.split_once('.')?;
    n.parse::<u8>().ok()?;
    if let Some((size, idx)) = kind.split_once('[') {
        return Some(format!("v{n}.{}[{}", size.to_ascii_lowercase(), idx));
    }
    Some(format!("v{n}.{}", arrangement(kind)?))
}

fn shifted(op: &str, wide: bool) -> Option<String> {
    for (sym, name) in [("<<", "lsl"), (">>", "lsr"), ("->", "asr"), ("@>", "ror")] {
        if let Some((r, n)) = op.split_once(sym) {
            return Some(format!("{}, {name} #{n}", gpr(r, wide)?));
        }
    }
    let (r, ext) = op.split_once('.')?;
    Some(format!("{}, {}", gpr(r, false)?, ext.to_ascii_lowercase()))
}

fn memory(op: &str, cx: Plan9<'_>, post: bool, pre: bool) -> Option<String> {
    if let Some(off) = fp_offset(op) {
        return Some(format!("[sp, #{}]", cx.fp + off));
    }
    let open = op.find('(')?;
    let disp: i64 = if open == 0 { 0 } else { op[..open].parse().ok()? };
    let parts: Vec<&str> = op[open..].split(['(', ')']).filter(|p| !p.is_empty()).collect();
    let base = gpr(parts.first()?, true)?;
    if let Some(index) = parts.get(1) {
        let idx = match index.split_once("<<") {
            Some((r, n)) => format!("{}, lsl #{n}", gpr(r, true)?),
            None => gpr(index, true)?,
        };
        return Some(format!("[{base}, {idx}]"));
    }
    Some(match (post, pre, disp) {
        (true, _, d) => format!("[{base}], #{d}"),
        (_, true, d) => format!("[{base}, #{d}]!"),
        (_, _, 0) => format!("[{base}]"),
        (_, _, d) => format!("[{base}, #{d}]"),
    })
}

fn value(op: &str, wide: bool) -> Option<String> {
    op.strip_prefix('$')
        .map(|i| format!("#{i}"))
        .or_else(|| gpr(op, wide))
        .or_else(|| vreg(op))
        .or_else(|| shifted(op, wide))
}

fn line(m: &str, ops: &[String]) -> Vec<String> {
    vec![format!("    {m} {}", ops.join(", ")).trim_end().to_owned()]
}

fn transfer(m: &str, ops: &[&str], cx: Plan9<'_>) -> Option<Vec<String>> {
    let (base, post, pre) = match m.split_once('.') {
        Some((b, "P")) => (b, true, false),
        Some((b, "W")) => (b, false, true),
        Some(_) => return None,
        None => (m, false, false),
    };
    let (load, store, reg, wide): (&str, &str, Option<&str>, bool) = match base {
        "MOVD" => ("ldr", "str", Some("mov"), true),
        "MOVW" => ("ldrsw", "str", Some("sxtw"), true),
        "MOVWU" => ("ldr", "str", Some("mov"), false),
        "MOVH" => ("ldrsh", "strh", Some("sxth"), true),
        "MOVHU" => ("ldrh", "strh", Some("uxth"), false),
        "MOVB" => ("ldrsb", "strb", Some("sxtb"), true),
        "MOVBU" => ("ldrb", "strb", Some("uxtb"), false),
        "FMOVD" | "FMOVS" | "FMOVQ" => ("ldr", "str", Some("fmov"), true),
        _ => return None,
    };
    let fp = |o: &str| match base {
        "FMOVD" => freg(o, true),
        "FMOVS" => freg(o, false),
        "FMOVQ" => o.strip_prefix('F').map(|n| format!("q{n}")),
        _ => None,
    };
    let reg_of = |o: &str, w: bool| fp(o).or_else(|| gpr(o, w));
    let (src, dst) = (ops.first()?, ops.get(1)?);
    if src.contains('(') {
        let wide_dst = wide && !matches!(base, "MOVWU" | "MOVHU" | "MOVBU");
        return Some(line(load, &[reg_of(dst, wide_dst)?, memory(src, cx, post, pre)?]));
    }
    if dst.contains('(') {
        let w = base == "MOVD";
        return Some(line(store, &[reg_of(src, w)?, memory(dst, cx, post, pre)?]));
    }
    let reg = reg?;
    let narrow_src = matches!(reg, "sxtw" | "sxth" | "sxtb" | "uxth" | "uxtb");
    let s = match src.strip_prefix('$') {
        Some(i) => format!("#{i}"),
        None => reg_of(src, !narrow_src && wide)?,
    };
    Some(line(reg, &[reg_of(dst, wide)?, s]))
}

fn condition(c: &str) -> Option<String> {
    CONDITIONS.contains(&c).then(|| c.to_ascii_lowercase())
}

fn control(m: &str, ops: &[&str], cx: Plan9<'_>) -> Option<Vec<String>> {
    if m == "RET" {
        return Some(cx.epilogue.lines().map(str::to_owned).collect());
    }
    if matches!(m, "B" | "JMP") {
        return Some(line("b", &[label(ops.first()?)]));
    }
    if let Some(c) = m.strip_prefix('B').and_then(condition) {
        return Some(line(&format!("b.{c}"), &[label(ops.first()?)]));
    }
    let (name, wide) = match m {
        "CBZ" | "CBNZ" | "TBZ" | "TBNZ" => (m, true),
        "CBZW" | "CBNZW" => (&m[..m.len() - 1], false),
        _ => return None,
    };
    let mut args: Vec<String> = ops[..ops.len() - 1].iter().rev().map(|o| value(o, wide)).collect::<Option<_>>()?;
    args.push(label(ops.last()?));
    Some(line(&name.to_ascii_lowercase(), &args))
}

fn data(m: &str, ops: &[&str]) -> Option<Vec<String>> {
    let (base, wide) = match m.strip_suffix('W') {
        Some(b) if ARITH.contains(&b) || OTHER.contains(&b) => (b, false),
        _ => (m, true),
    };
    let v = |o: &str| value(o, wide);
    let low = base.to_ascii_lowercase();
    Some(match (base, ops.len()) {
        ("CMP" | "CMN" | "TST" | "NEG" | "MVN", 2) => line(&low, &[v(ops[1])?, v(ops[0])?]),
        ("CSEL" | "CSINC" | "CSINV" | "CSNEG", 4) => {
            line(&low, &[v(ops[3])?, v(ops[1])?, v(ops[2])?, condition(ops[0])?])
        }
        ("CSET" | "CSETM", 2) => line(&low, &[v(ops[1])?, condition(ops[0])?]),
        ("CINC" | "CINV" | "CNEG", 3) => line(&low, &[v(ops[2])?, v(ops[1])?, condition(ops[0])?]),
        ("MADD" | "MSUB", 4) => line(&low, &[v(ops[3])?, v(ops[2])?, v(ops[0])?, v(ops[1])?]),
        (b, 3) if ARITH.contains(&b) => line(&low, &[v(ops[2])?, v(ops[1])?, v(ops[0])?]),
        (b, 2) if ARITH.contains(&b) => line(&low, &[v(ops[1])?, v(ops[1])?, v(ops[0])?]),
        _ => return None,
    })
}

fn float(m: &str, ops: &[&str]) -> Option<Vec<String>> {
    let (stem, double) = match m.strip_suffix('D') {
        Some(s) => (s, true),
        None => (m.strip_suffix('S')?, false),
    };
    let f = |o: &str| freg(o, double);
    let low = stem.to_ascii_lowercase();
    Some(match (stem, ops.len()) {
        ("FADD" | "FSUB" | "FMUL" | "FDIV" | "FMAX" | "FMIN" | "FMAXNM" | "FMINNM", 3) => {
            line(&low, &[f(ops[2])?, f(ops[1])?, f(ops[0])?])
        }
        ("FSQRT" | "FNEG" | "FABS", 2) => line(&low, &[f(ops[1])?, f(ops[0])?]),
        ("FMADD" | "FMSUB" | "FNMADD" | "FNMSUB", 4) => line(&low, &[f(ops[3])?, f(ops[2])?, f(ops[0])?, f(ops[1])?]),
        _ => return None,
    })
}

fn list(op: &str) -> Option<String> {
    let inner = op.strip_prefix('[')?.strip_suffix(']')?;
    let regs: Option<Vec<String>> = inner.split(',').map(|r| vreg(r.trim())).collect();
    Some(format!("{{{}}}", regs?.join(", ")))
}

fn simd(m: &str, ops: &[&str], cx: Plan9<'_>) -> Option<Vec<String>> {
    let rest = m.strip_prefix('V')?;
    let (stem, post) = rest.split_once('.').map_or((rest, false), |(s, p)| (s, p == "P"));
    let low = stem.to_ascii_lowercase();
    let is_d = ops.iter().any(|o| o.contains(".D"));
    Some(match stem {
        "LD1" | "ST1" => {
            let (mem, regs) = if stem == "LD1" { (ops[0], ops[1]) } else { (ops[1], ops[0]) };
            line(&low, &[list(regs)?, memory(mem, cx, post, false)?])
        }
        "MOVI" => line("movi", &[vreg(ops[1])?, format!("#{}", ops[0].trim_start_matches('$'))]),
        "DUP" => line("dup", &[vreg(ops[1])?, vreg(ops[0]).or_else(|| gpr(ops[0], is_d))?]),
        "MOV" => match (vreg(ops[0]), vreg(ops[1])) {
            (Some(a), Some(b)) => line("mov", &[b, a]),
            (Some(a), None) => line("umov", &[gpr(ops[1], is_d)?, a]),
            (None, Some(b)) => line("mov", &[b, gpr(ops[0], is_d)?]),
            (None, None) => return None,
        },
        "UADDLV" | "ADDV" | "UMAXV" | "UMINV" | "SADDLV" => {
            let src = vreg(ops[0])?;
            let elem = src.rsplit('.').next()?.chars().last()?;
            let widen = stem.ends_with("LV");
            let size = match (elem, widen) {
                ('b', true) | ('h', false) => 'h',
                ('h', true) | ('s', false) => 's',
                ('s', true) => 'd',
                _ => 'b',
            };
            line(&low, &[format!("{size}{}", ops[1].trim_start_matches('V')), src])
        }
        _ => {
            let args: Option<Vec<String>> = ops.iter().rev().map(|o| value(o, is_d)).collect();
            let mut args = args?;
            if let Some(i) = args.iter().position(|a| a.starts_with('#')) {
                let imm = args.remove(i);
                args.push(imm);
            }
            line(&low, &args)
        }
    })
}

pub fn insn(m: &str, ops: &[&str], cx: Plan9<'_>) -> Option<Vec<String>> {
    control(m, ops, cx)
        .or_else(|| transfer(m, ops, cx))
        .or_else(|| data(m, ops))
        .or_else(|| if m.starts_with('V') { simd(m, ops, cx) } else { float(m, ops) })
}
