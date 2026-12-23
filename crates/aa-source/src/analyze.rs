use std::path::{Path, PathBuf};

use strum::Display;

use super::function::Function;
use super::source::{Source, lang_of};
use super::types::{Kind, kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display)]
#[strum(serialize_all = "kebab-case")]
pub enum Shape {
    Reduction,
    Search,
    Map,
    BitTwiddle,
    Lookup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display)]
#[strum(serialize_all = "kebab-case")]
pub enum Risk {
    CallsInLoop,
    Allocates,
    FloatReorder,
    UnmappedSignature,
}

#[derive(Debug)]
pub struct Candidate {
    pub file: PathBuf,
    pub function: String,
    pub line: usize,
    pub score: i32,
    pub shapes: Vec<Shape>,
    pub risks: Vec<Risk>,
}

const SKIP_DIRS: &[&str] = &["target", ".git", "node_modules", "asm", "vendor", "build", "third_party"];
const ALLOC: &[&str] =
    &["malloc", "calloc", "realloc", "new", "Vec::new", "vec!", "Box::new", "make", "append", "String::new", "format!"];

pub fn analyze(root: &Path) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = files(root)
        .filter_map(|p| Source::read(&p).ok().map(|s| (p, s)))
        .flat_map(|(p, s)| {
            let rel = p.strip_prefix(root).unwrap_or(&p).to_path_buf();
            s.functions().filter_map(|f| candidate(&f, &rel)).collect::<Vec<_>>()
        })
        .collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.score));
    out
}

fn files(root: &Path) -> impl Iterator<Item = PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    std::iter::from_fn(move || {
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                let skip = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| SKIP_DIRS.contains(&n) || n.starts_with('.'));
                if !skip || path == root {
                    stack.extend(std::fs::read_dir(&path).into_iter().flatten().flatten().map(|e| e.path()));
                }
            } else if lang_of(&path).is_some() && !path.to_string_lossy().ends_with("_test.go") {
                return Some(path);
            }
        }
        None
    })
}

fn candidate(f: &Function<'_>, rel: &Path) -> Option<Candidate> {
    let loops: Vec<_> = f.loops().collect();
    if loops.is_empty() {
        return None;
    }
    let params = f.params();
    let kinds: Vec<Option<Kind>> = params.iter().map(|p| kind(f.lang(), p.ty)).collect();
    let buffers = kinds.iter().filter(|k| matches!(k, Some(Kind::Pointer { .. } | Kind::Slice { .. }))).count();
    let floats = kinds.iter().flatten().any(
        |k| matches!(k, Kind::Scalar(s) | Kind::Pointer { elem: s, .. } | Kind::Slice { elem: s, .. } if s.is_float()),
    );
    let body = f.body_text();
    let calls: Vec<&str> = loops.iter().flat_map(|l| f.calls_in(*l)).collect();
    let shapes = shapes(body);
    let risks: Vec<Risk> = [
        (!calls.is_empty(), Risk::CallsInLoop),
        (ALLOC.iter().any(|a| calls.contains(a) || body.contains(&format!("{a}("))), Risk::Allocates),
        (floats && shapes.contains(&Shape::Reduction), Risk::FloatReorder),
        (kinds.iter().any(Option::is_none), Risk::UnmappedSignature),
    ]
    .into_iter()
    .filter_map(|(hit, r)| hit.then_some(r))
    .collect();
    let score = i32::try_from(loops.len()).unwrap_or(i32::MAX).saturating_mul(10)
        + i32::try_from(buffers).unwrap_or(0) * 15
        + i32::try_from(shapes.len()).unwrap_or(0) * 8
        - i32::try_from(risks.len()).unwrap_or(0) * 12;
    Some(Candidate { file: rel.to_path_buf(), function: f.name.to_owned(), line: f.line(), score, shapes, risks })
}

fn shapes(body: &str) -> Vec<Shape> {
    [
        (["+=", "|=", "^=", "&="].iter().any(|o| body.contains(o)), Shape::Reduction),
        (
            (body.contains("==") || body.contains("!=")) && (body.contains("return") || body.contains("break")),
            Shape::Search,
        ),
        (body.contains("] =") || body.contains("]=") || body.contains("*out"), Shape::Map),
        (["<<", ">>", "popcount", "count_ones", "bits."].iter().any(|o| body.contains(o)), Shape::BitTwiddle),
        (body.matches('[').count() >= 3 && body.contains("[["), Shape::Lookup),
    ]
    .into_iter()
    .filter_map(|(hit, s)| hit.then_some(s))
    .collect()
}
