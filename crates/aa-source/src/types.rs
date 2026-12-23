use aa_core::{Lang, Scalar};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Scalar(Scalar),
    Pointer { elem: Scalar, writable: bool },
    Slice { elem: Scalar, writable: bool },
}

pub fn kind(lang: Lang, ty: &str) -> Option<Kind> {
    match lang {
        Lang::C | Lang::Cpp => c_kind(ty),
        Lang::Rust => rust_kind(ty),
        Lang::Go => go_kind(ty),
    }
}

fn c_kind(ty: &str) -> Option<Kind> {
    let writable = !ty.contains("const");
    let base = ty
        .split(|c: char| c.is_whitespace() || c == '*' || c == '&')
        .filter(|w| !matches!(*w, "" | "const" | "volatile" | "restrict" | "__restrict" | "__restrict__" | "struct"))
        .collect::<Vec<_>>()
        .join(" ");
    let elem = c_scalar(base.trim_start_matches("std::"))?;
    match ty.matches('*').count() {
        0 => Some(Kind::Scalar(elem)),
        1 => Some(Kind::Pointer { elem, writable }),
        _ => None,
    }
}

fn c_scalar(t: &str) -> Option<Scalar> {
    Some(match t {
        "uint8_t" | "unsigned char" | "char" | "char8_t" => Scalar::U8,
        "int8_t" | "signed char" => Scalar::I8,
        "uint16_t" | "unsigned short" | "unsigned short int" => Scalar::U16,
        "int16_t" | "short" | "short int" | "signed short" => Scalar::I16,
        "uint32_t" | "unsigned" | "unsigned int" => Scalar::U32,
        "int32_t" | "int" | "signed" | "signed int" => Scalar::I32,
        "uint64_t" | "unsigned long long" | "unsigned long long int" => Scalar::U64,
        "int64_t" | "long long" | "long long int" | "signed long long" => Scalar::I64,
        "size_t" | "uintptr_t" => Scalar::Usize,
        "ptrdiff_t" | "ssize_t" | "intptr_t" => Scalar::Isize,
        "float" => Scalar::F32,
        "double" => Scalar::F64,
        "bool" | "_Bool" => Scalar::Bool,
        _ => return None,
    })
}

fn rust_kind(ty: &str) -> Option<Kind> {
    let ty = ty.trim();
    let inner =
        |s: &str| s.trim().strip_prefix('[').and_then(|r| r.strip_suffix(']')).and_then(|e| rust_scalar(e.trim()));
    if let Some(rest) = ty.strip_prefix("&mut") {
        return inner(rest).map(|elem| Kind::Slice { elem, writable: true });
    }
    if let Some(rest) = ty.strip_prefix('&') {
        return inner(rest).map(|elem| Kind::Slice { elem, writable: false });
    }
    if let Some(rest) = ty.strip_prefix("*const") {
        return rust_scalar(rest.trim()).map(|elem| Kind::Pointer { elem, writable: false });
    }
    if let Some(rest) = ty.strip_prefix("*mut") {
        return rust_scalar(rest.trim()).map(|elem| Kind::Pointer { elem, writable: true });
    }
    rust_scalar(ty).map(Kind::Scalar)
}

fn rust_scalar(t: &str) -> Option<Scalar> {
    t.parse().ok()
}

fn go_kind(ty: &str) -> Option<Kind> {
    match ty.trim().strip_prefix("[]") {
        Some(e) => go_scalar(e).map(|elem| Kind::Slice { elem, writable: true }),
        None => go_scalar(ty.trim()).map(Kind::Scalar),
    }
}

fn go_scalar(t: &str) -> Option<Scalar> {
    Some(match t {
        "byte" | "uint8" => Scalar::U8,
        "int8" => Scalar::I8,
        "uint16" => Scalar::U16,
        "int16" => Scalar::I16,
        "uint32" => Scalar::U32,
        "int32" | "rune" => Scalar::I32,
        "uint64" => Scalar::U64,
        "int64" => Scalar::I64,
        "int" => Scalar::Isize,
        "uint" => Scalar::Usize,
        "float32" => Scalar::F32,
        "float64" => Scalar::F64,
        "bool" => Scalar::Bool,
        _ => return None,
    })
}
