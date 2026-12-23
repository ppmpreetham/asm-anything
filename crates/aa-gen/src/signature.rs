use aa_core::{Abi, Access, Arch, Contract, Param, ParamKind, Scalar};

pub fn c_param(c: &Contract, p: &Param) -> String {
    match p.kind {
        ParamKind::Buffer { elem, access: Access::Ro, .. } => format!("const {} *{}", elem.c(), p.name),
        ParamKind::Buffer { elem, .. } => format!("{} *{}", elem.c(), p.name),
        ParamKind::Scalar(_) | ParamKind::SliceLen { .. } => format!("{} {}", c.kernel_type(p).c(), p.name),
    }
}

pub fn c_params(c: &Contract) -> String {
    join_or_void(c.params.iter().map(|p| c_param(c, p)))
}

pub fn prototype(c: &Contract, symbol: &str) -> String {
    format!("{} {symbol}({})", c.ret_text(), c_params(c))
}

pub fn kernel_prototype(c: &Contract, symbol: &str) -> String {
    format!("AA_KABI {} {symbol}({})", c.ret_text(), c_params(c))
}

fn join_or_void(items: impl Iterator<Item = String>) -> String {
    let joined = items.collect::<Vec<_>>().join(", ");
    if joined.is_empty() { "void".into() } else { joined }
}

const fn is_narrow(s: Scalar) -> bool {
    !s.is_float() && s.size() < 8
}

fn direct_arg(c: &Contract, i: usize, p: &Param) -> String {
    match (p.kind, c.kernel_type(p)) {
        (ParamKind::Buffer { elem, access: Access::Ro, .. }, _) => format!("(const {} *)p[{i}]", elem.c()),
        (ParamKind::Buffer { elem, .. }, _) => format!("({} *)p[{i}]", elem.c()),
        (_, Scalar::F32) => format!("aa_f32(s[{i}])"),
        (_, Scalar::F64) => format!("aa_f64(s[{i}])"),
        (_, t) => format!("({})s[{i}]", t.c()),
    }
}

fn wide_param(c: &Contract, p: &Param) -> String {
    match (p.kind, c.kernel_type(p)) {
        (ParamKind::Scalar(t), _) if is_narrow(t) => "uint64_t".into(),
        _ => c_param(c, p)
            .rsplit_once(' ')
            .map_or_else(String::new, |(t, n)| format!("{t}{}", "*".repeat(n.matches('*').count()))),
    }
}

fn wide_arg(c: &Contract, i: usize, p: &Param) -> String {
    match p.kind {
        ParamKind::Scalar(t) if is_narrow(t) && t.is_signed() => {
            format!("(0xdeadbeef00000000ull | (uint32_t)(int32_t)({})s[{i}])", t.c())
        }
        ParamKind::Scalar(t) if is_narrow(t) => format!("(0xdeadbeef00000000ull | (uint32_t)({})s[{i}])", t.c()),
        _ => direct_arg(c, i, p),
    }
}

fn ret_bits(c: &Contract) -> &'static str {
    match c.ret {
        None => "0",
        Some(Scalar::F32) => "aa_bits_f32(r)",
        Some(Scalar::F64) => "aa_bits_f64(r)",
        Some(_) => "(uint64_t)r",
    }
}

fn call(c: &Contract, abi: &str, params: &str, target: &str, args: &str) -> String {
    let call = format!("(({} ({abi}*)({params})){target})({args})", c.ret_text());
    match c.ret {
        None => format!("{call}; return 0;"),
        Some(_) => format!("{} r = {call}; return {};", c.ret_text(), ret_bits(c)),
    }
}

pub fn invoke(c: &Contract) -> String {
    let each = |f: &dyn Fn(usize, &Param) -> String| {
        c.params.iter().enumerate().map(|(i, p)| f(i, p)).collect::<Vec<_>>().join(", ")
    };
    let direct_args = each(&|i, p| direct_arg(c, i, p));
    let native = call(c, "", &c_params(c), "fn", &direct_args);
    let direct = call(c, "AA_KABI ", &c_params(c), "fn", &direct_args);
    let wide_params = join_or_void(c.params.iter().map(|p| wide_param(c, p)));
    let checked = call(c, "AA_KABI ", &wide_params, "aa_checked_call", &each(&|i, p| wide_arg(c, i, p)));
    format!(
        "static uint64_t aa_invoke(void *fn, const uint64_t *s, void *const *p, int checked, int native) {{\n    (void)s; (void)p;\n    aa_check_target = fn;\n    if (native) {{ {native} }}\n    if (checked) {{ {checked} }}\n    {direct}\n}}\n"
    )
}

pub fn checkable(c: &Contract, abi: Abi) -> bool {
    let floats =
        c.params.iter().filter(|p| c.kernel_type(p).is_float() && !matches!(p.kind, ParamKind::Buffer { .. })).count();
    let ints = c.params.len() - floats;
    match abi.arch() {
        Arch::X86_64 => ints <= 6 && floats <= 8,
        Arch::Aarch64 => ints <= 8 && floats <= 8,
    }
}

#[cfg(test)]
mod tests {
    use aa_core::{Contract, RawContract};

    use super::invoke;

    #[test]
    fn checked_call_widens_narrow_arguments_with_garbage() {
        let unit = "name = \"k\"\nlang = \"c\"\nsource = \"k.c\"\nfunction = \"k\"\nreturns = \"f32\"\n[[param]]\nname = \"p\"\ntype = \"ptr<f32>\"\nlen = \"n\"\n[[param]]\nname = \"n\"\ntype = \"u32\"\n[[param]]\nname = \"bias\"\ntype = \"i8\"\n";
        let c = Contract::try_from(toml::from_str::<RawContract>(unit).expect("parses")).expect("valid");
        insta::assert_snapshot!(invoke(&c));
    }
}
