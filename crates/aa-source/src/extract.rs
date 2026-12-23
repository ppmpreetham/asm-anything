use std::path::Path;

use aa_core::{Access, DEFAULT_MAX_LEN, DEFAULT_SPEEDUP, Lang, RawContract, RawParam, Target, Verify};
use miette::{Result, miette};

use super::function::{Function, RawParam as SrcParam};
use super::types::{Kind, kind};

pub fn extract(f: &Function<'_>, source: &Path, unit: &str) -> Result<RawContract> {
    let lang = f.lang();
    let params = f.params();
    let kinds = params
        .iter()
        .map(|p| kind(lang, p.ty).ok_or_else(|| miette!("parameter `{}: {}` has no kernel type", p.name, p.ty)))
        .collect::<Result<Vec<_>>>()?;
    let body = f.body_text();
    let raw = params
        .iter()
        .zip(&kinds)
        .enumerate()
        .flat_map(|(i, (p, k))| raw_params(lang, p, *k, &params[i + 1..], &kinds[i + 1..], body))
        .collect();
    let returns = match f.returns().map(|t| kind(lang, t)) {
        None => "void".to_owned(),
        Some(Some(Kind::Scalar(s))) => s.to_string(),
        Some(_) => return Err(miette!("`{}` returns a type a kernel cannot return", f.name)),
    };
    let intrinsics = if lang == Lang::Go { Vec::new() } else { vec![Target::X86V3, Target::A64Neon] };
    Ok(RawContract {
        name: unit.to_owned(),
        lang,
        source: source.to_path_buf(),
        function: f.name.to_owned(),
        returns,
        params: raw,
        targets: vec![Target::X86V1, Target::X86V3, Target::A64Neon],
        intrinsics,
        min_speedup: DEFAULT_SPEEDUP,
        float_ulps: 0,
        max_len: DEFAULT_MAX_LEN,
        include: Vec::new(),
        defines: Vec::new(),
        verify: Verify::default(),
    })
}

fn raw_params(
    lang: Lang,
    p: &SrcParam<'_>,
    k: Kind,
    rest: &[SrcParam<'_>],
    rest_kinds: &[Kind],
    body: &str,
) -> Vec<RawParam> {
    let orig = Some(p.ty.to_owned());
    match k {
        Kind::Scalar(s) => vec![RawParam {
            name: p.name.to_owned(),
            ty: s.to_string(),
            access: None,
            len: None,
            len_of: None,
            orig: matches!(lang, Lang::C | Lang::Cpp).then_some(p.ty.to_owned()),
        }],
        Kind::Pointer { elem, writable } => vec![RawParam {
            name: p.name.to_owned(),
            ty: format!("ptr<{elem}>"),
            access: Some(if writable { Access::Rw } else { Access::Ro }),
            len: Some(guess_len(rest, rest_kinds)),
            len_of: None,
            orig,
        }],
        Kind::Slice { elem, writable } => {
            let len = || format!("{}_len", p.name);
            let writable = writable && (lang != Lang::Go || writes_to(body, p.name));
            vec![
                RawParam {
                    name: p.name.to_owned(),
                    ty: format!("ptr<{elem}>"),
                    access: Some(if writable { Access::Rw } else { Access::Ro }),
                    len: Some(len()),
                    len_of: None,
                    orig,
                },
                RawParam {
                    name: len(),
                    ty: "usize".into(),
                    access: None,
                    len: None,
                    len_of: Some(p.name.to_owned()),
                    orig: None,
                },
            ]
        }
    }
}

fn guess_len(rest: &[SrcParam<'_>], kinds: &[Kind]) -> String {
    let ints =
        || rest.iter().zip(kinds).filter(|(_, k)| matches!(k, Kind::Scalar(s) if s.is_integer())).map(|(p, _)| p.name);
    let lenish = |n: &&str| {
        let n = n.to_ascii_lowercase();
        ["len", "n", "size", "count", "length", "num"].contains(&n.as_str())
            || ["_len", "_size", "_count", "len", "size"].iter().any(|s| n.ends_with(s))
    };
    ints().find(lenish).or_else(|| ints().next()).unwrap_or("TODO").to_owned()
}

fn writes_to(body: &str, name: &str) -> bool {
    body.match_indices(&format!("{name}[")).any(|(at, _)| {
        body[at..]
            .find(']')
            .map(|close| body[at + close + 1..].trim_start())
            .and_then(|after| after.split_once('='))
            .is_some_and(|(op, rest)| {
                op.len() <= 2 && op.chars().all(|c| "+-*/|&^<>%".contains(c)) && !rest.starts_with('=')
            })
    }) || body.contains(&format!("copy({name}"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use aa_core::Lang;

    use super::extract;
    use crate::Source;

    fn contract(lang: Lang, text: &str, function: &str) -> String {
        let src = Source::parse(lang, text.to_owned()).expect("parses");
        let f = src.function(function).expect("found");
        let raw = extract(&f, Path::new("src/x"), "k").expect("extracts");
        toml::to_string_pretty(&raw).expect("serializes")
    }

    #[test]
    fn c_pointer_gets_following_length() {
        insta::assert_snapshot!(contract(
            Lang::C,
            "void add(float *dst, const float *src, size_t n, float k) { }",
            "add"
        ));
    }

    #[test]
    fn rust_slices_become_pointer_and_length() {
        insta::assert_snapshot!(contract(Lang::Rust, "pub fn sum(xs: &[u32], out: &mut [u64]) -> u64 { 0 }", "sum"));
    }

    #[test]
    fn go_slice_is_read_only_unless_written() {
        let text = "package p\nfunc Scale(dst []float32, src []float32, k float32) { for i := range src { dst[i] = src[i] * k } }\n";
        insta::assert_snapshot!(contract(Lang::Go, text, "Scale"));
    }
}
