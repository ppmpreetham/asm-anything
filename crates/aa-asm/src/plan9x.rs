use super::plan9::{Plan9, fp_offset, label};

const GPRS: [(&str, [&str; 4]); 16] = [
    ("AX", ["rax", "eax", "ax", "al"]),
    ("CX", ["rcx", "ecx", "cx", "cl"]),
    ("DX", ["rdx", "edx", "dx", "dl"]),
    ("BX", ["rbx", "ebx", "bx", "bl"]),
    ("SP", ["rsp", "esp", "sp", "spl"]),
    ("BP", ["rbp", "ebp", "bp", "bpl"]),
    ("SI", ["rsi", "esi", "si", "sil"]),
    ("DI", ["rdi", "edi", "di", "dil"]),
    ("R8", ["r8", "r8d", "r8w", "r8b"]),
    ("R9", ["r9", "r9d", "r9w", "r9b"]),
    ("R10", ["r10", "r10d", "r10w", "r10b"]),
    ("R11", ["r11", "r11d", "r11w", "r11b"]),
    ("R12", ["r12", "r12d", "r12w", "r12b"]),
    ("R13", ["r13", "r13d", "r13w", "r13b"]),
    ("R14", ["r14", "r14d", "r14w", "r14b"]),
    ("R15", ["r15", "r15d", "r15w", "r15b"]),
];

const SCALAR: [&str; 30] = [
    "MOV", "ADD", "SUB", "AND", "OR", "XOR", "CMP", "TEST", "INC", "DEC", "NEG", "NOT", "SHL", "SHR", "SAR", "LEA",
    "IMUL", "POPCNT", "TZCNT", "LZCNT", "BSF", "BSR", "ADC", "SBB", "ROL", "ROR", "BT", "BSWAP", "BZHI", "XCHG",
];

const CONDITIONS: [(&str, &str); 20] = [
    ("BE", "be"),
    ("A", "a"),
    ("EQ", "e"),
    ("NE", "ne"),
    ("Z", "e"),
    ("NZ", "ne"),
    ("CS", "b"),
    ("CC", "ae"),
    ("LO", "b"),
    ("HS", "ae"),
    ("LT", "l"),
    ("GE", "ge"),
    ("LE", "le"),
    ("GT", "g"),
    ("LS", "be"),
    ("HI", "a"),
    ("MI", "s"),
    ("PL", "ns"),
    ("B", "b"),
    ("AE", "ae"),
];

fn width_index(bits: u8) -> usize {
    match bits {
        64 => 0,
        32 => 1,
        16 => 2,
        _ => 3,
    }
}

fn gpr(name: &str, bits: u8) -> Option<String> {
    let low = ["AL", "CL", "DL", "BL"].iter().position(|l| *l == name).map(|i| (GPRS[i].0, 8));
    let (base, bits) = match (low, name.strip_suffix('B')) {
        (Some(found), _) => found,
        (None, Some(b)) if GPRS.iter().any(|(n, _)| *n == b) => (b, 8),
        _ => (name, bits),
    };
    GPRS.iter().find(|(n, _)| *n == base).map(|(_, w)| w[width_index(bits)].to_owned())
}

fn vector(name: &str) -> Option<String> {
    let (kind, n) = name.split_at(1);
    n.parse::<u8>().ok()?;
    Some(match kind {
        "X" => format!("xmm{n}"),
        "Y" => format!("ymm{n}"),
        "Z" => format!("zmm{n}"),
        "K" => format!("k{n}"),
        _ => return None,
    })
}

fn size_name(bits: u8) -> &'static str {
    match bits {
        8 => "byte",
        16 => "word",
        32 => "dword",
        _ => "qword",
    }
}

fn memory(op: &str, bits: Option<u8>, cx: Plan9<'_>) -> Option<String> {
    let sized =
        |inner: String| bits.map_or_else(|| format!("[{inner}]"), |b| format!("{} ptr [{inner}]", size_name(b)));
    if let Some(off) = fp_offset(op) {
        return Some(sized(format!("rsp + {}", cx.fp + off)));
    }
    let open = op.find('(')?;
    let disp = &op[..open];
    let parts: Vec<&str> = op[open..].split(['(', ')']).filter(|p| !p.is_empty()).collect();
    let mut terms = Vec::new();
    for p in parts {
        match p.split_once('*') {
            Some((r, s)) => terms.push(format!("{}*{s}", gpr(r, 64)?)),
            None => terms.push(gpr(p, 64)?),
        }
    }
    if !disp.is_empty() {
        let d: i64 = disp.parse().ok()?;
        terms.push(d.to_string());
    }
    Some(sized(terms.join(" + ").replace("+ -", "- ")))
}

fn operand(op: &str, bits: u8, mem_bits: Option<u8>, cx: Plan9<'_>) -> Option<String> {
    if let Some(imm) = op.strip_prefix('$') {
        return Some(imm.to_owned());
    }
    gpr(op, bits).or_else(|| vector(op)).or_else(|| memory(op, mem_bits, cx))
}

fn suffix_bits(c: char) -> Option<u8> {
    match c {
        'Q' => Some(64),
        'L' => Some(32),
        'W' => Some(16),
        'B' => Some(8),
        _ => None,
    }
}

fn reversed(ops: &[&str], bits: u8, mem: Option<u8>, cx: Plan9<'_>) -> Option<Vec<String>> {
    ops.iter().rev().map(|o| operand(o, bits, mem, cx)).collect()
}

fn line(m: &str, ops: &[String]) -> Vec<String> {
    vec![format!("    {m} {}", ops.join(", ")).trim_end().to_owned()]
}

fn extend(m: &str, ops: &[&str], cx: Plan9<'_>) -> Option<Vec<String>> {
    let (from, to, sign) = match m {
        "MOVBLZX" => (8, 32, false),
        "MOVBQZX" => (8, 64, false),
        "MOVWLZX" => (16, 32, false),
        "MOVWQZX" => (16, 64, false),
        "MOVBLSX" => (8, 32, true),
        "MOVBQSX" => (8, 64, true),
        "MOVWLSX" => (16, 32, true),
        "MOVWQSX" => (16, 64, true),
        "MOVLQSX" => (32, 64, true),
        "MOVLQZX" => return Some(line("mov", &[operand(ops[1], 32, None, cx)?, operand(ops[0], 32, Some(32), cx)?])),
        _ => return None,
    };
    let name = if sign && from == 32 {
        "movsxd"
    } else if sign {
        "movsx"
    } else {
        "movzx"
    };
    Some(line(name, &[operand(ops[1], to, None, cx)?, operand(ops[0], from, Some(from), cx)?]))
}

fn conditional(m: &str, ops: &[&str], cx: Plan9<'_>) -> Option<Vec<String>> {
    let cc = |s: &str| CONDITIONS.iter().find(|(p, _)| *p == s).map(|(_, i)| *i);
    if m == "JMP" {
        return Some(line("jmp", &[label(ops.first()?)]));
    }
    if let Some(c) = m.strip_prefix('J').and_then(cc) {
        return Some(line(&format!("j{c}"), &[label(ops.first()?)]));
    }
    if let Some(c) = m.strip_prefix("SET").and_then(cc) {
        return Some(line(&format!("set{c}"), &[operand(ops[0], 8, Some(8), cx)?]));
    }
    let rest = m.strip_prefix("CMOV")?;
    let bits = suffix_bits(rest.chars().next()?)?;
    let c = cc(&rest[1..])?;
    Some(line(&format!("cmov{c}"), &reversed(ops, bits, Some(bits), cx)?))
}

pub fn insn(m: &str, ops: &[&str], cx: Plan9<'_>) -> Option<Vec<String>> {
    if m == "RET" {
        return Some(cx.epilogue.lines().map(str::to_owned).collect());
    }
    if let Some(out) = extend(m, ops, cx).or_else(|| conditional(m, ops, cx)) {
        return Some(out);
    }
    let touches_vector = ops.iter().any(|o| vector(o).is_some_and(|v| !v.starts_with('k')));
    if matches!(m, "MOVQ" | "MOVL") && touches_vector {
        let bits = if m == "MOVQ" { 64 } else { 32 };
        let name = if m == "MOVQ" { "movq" } else { "movd" };
        return Some(line(name, &reversed(ops, bits, Some(bits), cx)?));
    }
    let sized = SCALAR.iter().find_map(|s| {
        let rest = m.strip_prefix(s)?;
        let mut chars = rest.chars();
        let bits = suffix_bits(chars.next()?)?;
        chars.next().is_none().then_some((s.to_ascii_lowercase(), bits))
    });
    if let Some((name, bits)) = sized {
        let mem = if name == "lea" { None } else { Some(bits) };
        let operands = if name == "cmp" {
            ops.iter().map(|o| operand(o, bits, mem, cx)).collect::<Option<Vec<_>>>()
        } else {
            reversed(ops, bits, mem, cx)
        };
        return Some(line(&name, &operands?));
    }
    let name = match m {
        "MOVOU" => "movdqu".to_owned(),
        "MOVOA" => "movdqa".to_owned(),
        "PSHUFL" => "pshufd".to_owned(),
        "PSRLO" => "psrldq".to_owned(),
        "PSLLO" => "pslldq".to_owned(),
        "MOVQOZX" => "movq".to_owned(),
        "PUNPCKLWL" => "punpcklwd".to_owned(),
        "PUNPCKHWL" => "punpckhwd".to_owned(),
        "PUNPCKLLQ" => "punpckldq".to_owned(),
        "PUNPCKHLQ" => "punpckhdq".to_owned(),
        _ if m.starts_with('P') && m.ends_with('L') => format!("{}d", m[..m.len() - 1].to_ascii_lowercase()),
        _ => m.to_ascii_lowercase(),
    };
    let bits = if name.contains("movmsk") || name == "movd" { 32 } else { 64 };
    Some(line(&name, &reversed(ops, bits, None, cx)?))
}
