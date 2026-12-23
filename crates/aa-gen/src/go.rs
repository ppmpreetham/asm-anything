use aa_core::{Access, Arch, Contract, Param, ParamKind, Scalar, Target};

use super::template::render;

const TEST_TEMPLATE: &str = include_str!("../templates/go_test.go.tpl");

#[derive(Debug)]
pub struct GoFile {
    pub name: String,
    pub text: String,
}

pub const fn go_arch(arch: Arch) -> &'static str {
    match arch {
        Arch::X86_64 => "amd64",
        Arch::Aarch64 => "arm64",
    }
}

pub fn go_package(c: &Contract) -> String {
    format!("aa{}", c.name.replace('_', "").to_ascii_lowercase())
}

pub fn go_unit(c: &Contract) -> String {
    c.name
        .split('_')
        .map(|w| w.get(..1).map_or_else(String::new, str::to_ascii_uppercase) + w.get(1..).unwrap_or(""))
        .collect()
}

pub fn go_symbol(t: Target) -> String {
    format!("asm_{}", t.ident())
}

fn go_type(c: &Contract, i: usize, p: &Param) -> String {
    match p.kind {
        ParamKind::Buffer { elem, .. } if c.is_slice_data(i) => format!("[]{}", elem.go()),
        _ => c.kernel_type(p).go().to_owned(),
    }
}

pub fn go_visible(c: &Contract) -> impl Iterator<Item = (usize, &Param)> {
    c.params.iter().enumerate().filter(|(_, p)| !matches!(p.kind, ParamKind::SliceLen { .. }))
}

pub fn go_signature(c: &Contract) -> String {
    let params = go_visible(c).map(|(i, p)| format!("{} {}", p.name, go_type(c, i, p))).collect::<Vec<_>>().join(", ");
    format!("func({params}){}", c.ret.map_or_else(String::new, |r| format!(" {}", r.go())))
}

pub fn go_frame(c: &Contract) -> (Vec<String>, usize) {
    let mut off = 0usize;
    let mut slots = Vec::new();
    for (i, p) in go_visible(c) {
        if c.is_slice_data(i) {
            off = off.next_multiple_of(8);
            slots.extend(
                ["base", "len", "cap"].iter().zip([0, 8, 16]).map(|(k, d)| format!("{}_{k}+{}(FP)", p.name, off + d)),
            );
            off += 24;
        } else {
            let size = c.kernel_type(p).size();
            off = off.next_multiple_of(size);
            slots.push(format!("{}+{off}(FP)", p.name));
            off += size;
        }
    }
    off = off.next_multiple_of(8);
    if let Some(r) = c.ret {
        slots.push(format!("ret+{off}(FP)"));
        off += r.size().max(8);
    }
    (slots, off.next_multiple_of(8))
}

pub fn go_stub(c: &Contract, t: Target) -> GoFile {
    let (_, frame) = go_frame(c);
    GoFile {
        name: format!("{}_{}.s", go_symbol(t), go_arch(t.arch())),
        text: format!(
            "#include \"textflag.h\"\n\nTEXT ·{}(SB), NOSPLIT, $0-{frame}\n\t// AA_TODO\n\tRET\n",
            go_symbol(t)
        ),
    }
}

fn decode(c: &Contract, i: usize, p: &Param) -> String {
    match p.kind {
        ParamKind::Buffer { elem: Scalar::U8, .. } => format!("p{i} := append([]byte(nil), c.b[{i}]...)"),
        ParamKind::Buffer { elem, .. } => format!(
            "p{i} := make([]{t}, len(c.b[{i}])/{s})\n\tbinary.Read(bytes.NewReader(c.b[{i}]), binary.LittleEndian, p{i})",
            t = elem.go(),
            s = elem.size()
        ),
        _ => match c.kernel_type(p) {
            Scalar::F32 => format!("p{i} := math.Float32frombits(uint32(c.s[{i}]))"),
            Scalar::F64 => format!("p{i} := math.Float64frombits(c.s[{i}])"),
            Scalar::Bool => format!("p{i} := c.s[{i}] != 0"),
            t => format!("p{i} := {}(c.s[{i}])", t.go()),
        },
    }
}

fn encode(i: usize, p: &Param) -> Option<String> {
    match p.kind {
        ParamKind::Buffer { access: Access::Rw | Access::Wo, .. } => Some(format!("outs[{i}] = aaBytes(p{i})")),
        _ => None,
    }
}

fn ret_bits(c: &Contract) -> &'static str {
    match c.ret {
        None => "0",
        Some(Scalar::F32) => "uint64(math.Float32bits(r))",
        Some(Scalar::F64) => "math.Float64bits(r)",
        Some(Scalar::Bool) => "aaBool(r)",
        Some(_) => "uint64(r)",
    }
}

pub fn go_harness(c: &Contract, package: &str, import: &str) -> GoFile {
    let decodes = c
        .params
        .iter()
        .enumerate()
        .filter(|(_, p)| !matches!(p.kind, ParamKind::SliceLen { .. }))
        .map(|(i, p)| decode(c, i, p))
        .collect::<Vec<_>>()
        .join("\n\t");
    let encodes = c.params.iter().enumerate().filter_map(|(i, p)| encode(i, p)).collect::<Vec<_>>().join("\n\t");
    let args = go_visible(c).map(|(i, _)| format!("p{i}")).collect::<Vec<_>>().join(", ");
    let call = if c.ret.is_some() { format!("r := fn({args})") } else { format!("fn({args})") };
    let kinds = c
        .params
        .iter()
        .map(|p| match p.kind {
            ParamKind::Buffer { access: Access::Ro, .. } => "1",
            ParamKind::Buffer { .. } => "2",
            _ => "0",
        })
        .collect::<Vec<_>>()
        .join(", ");
    GoFile {
        name: format!("aa_{}_test.go", c.name),
        text: render(
            TEST_TEMPLATE,
            &[
                ("package", package),
                ("import", import),
                ("unit", &go_unit(c)),
                ("sig", &go_signature(c)),
                ("kinds", &kinds),
                ("decode", &decodes),
                ("call", &call),
                ("encode", &encodes),
                ("retbits", ret_bits(c)),
                ("hasret", if c.ret.is_some() { "true" } else { "false" }),
                ("nparams", &c.params.len().to_string()),
                ("function", &c.function),
            ],
        ),
    }
}
