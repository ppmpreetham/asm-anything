use aa_core::{BEGIN_MARK, END_MARK, Lang};
use miette::{Result, miette};

use super::function::Function;

#[derive(Debug, Clone, Copy)]
pub struct Markers<'a> {
    pub unit: &'a str,
    pub before: &'a str,
    pub body: &'a str,
}

const fn indent(lang: Lang) -> &'static str {
    match lang {
        Lang::Go => "\t",
        Lang::C | Lang::Cpp | Lang::Rust => "    ",
    }
}

fn wrap(lang: Lang, unit: &str, text: &str, pad: &str) -> String {
    match lang {
        Lang::Rust => format!("{pad}// {BEGIN_MARK} {unit}\n{text}\n{pad}// {END_MARK} {unit}\n"),
        Lang::C | Lang::Cpp | Lang::Go => {
            format!("{pad}/* {BEGIN_MARK} {unit} */\n{text}\n{pad}/* {END_MARK} {unit} */\n")
        }
    }
}

pub fn inject(f: &Function<'_>, m: Markers<'_>) -> Result<String> {
    let (text, lang) = (f.source(), f.lang());
    let body = f.body().ok_or_else(|| miette!("`{}` has no body", f.name))?;
    let open = body.start_byte() + 1;
    let start = f.start();
    let before = if m.before.is_empty() { String::new() } else { wrap(lang, m.unit, m.before, "") };
    let newline = text[open..].find('\n').filter(|&i| text[open..open + i].trim().is_empty());
    let (at, lead) = newline.map_or((open, "\n"), |i| (open + i + 1, ""));
    let inner = wrap(lang, m.unit, m.body, indent(lang));
    Ok([&text[..start], &before, &text[start..at], lead, &inner, &text[at..]].concat())
}

pub fn strip(text: &str, unit: &str) -> String {
    let begin = format!("{BEGIN_MARK} {unit}");
    let end = format!("{END_MARK} {unit}");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(b) = rest.find(&begin) {
        let line_start = rest[..b].rfind('\n').map_or(0, |i| i + 1);
        let Some(e) = rest[b..].find(&end).map(|e| b + e) else { break };
        let line_end = rest[e..].find('\n').map_or(rest.len(), |i| e + i + 1);
        out.push_str(&rest[..line_start]);
        rest = &rest[line_end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use aa_core::Lang;

    use super::{Markers, inject, strip};
    use crate::Source;

    #[test]
    fn inject_then_strip_round_trips() {
        let text = "#include <stddef.h>\nsize_t f(const unsigned char *p, size_t n) {\n    return n;\n}\n";
        let src = Source::parse(Lang::C, text.to_owned()).expect("parses");
        let f = src.function("f").expect("found");
        let m = Markers { unit: "f", before: "#include \"aa_f.h\"", body: "    return 0;" };
        let out = inject(&f, m).expect("injects");
        insta::assert_snapshot!(out);
        assert_eq!(strip(&out, "f"), text);
    }
}
