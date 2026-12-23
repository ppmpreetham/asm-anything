use std::path::PathBuf;

use miette::{Result, bail, miette};
use serde::{Deserialize, Serialize};

use super::config::{DEFAULT_MAX_LEN, DEFAULT_PROOF_BOUND, DEFAULT_SPEEDUP};
use super::scalar::Scalar;
use super::target::{Target, Variant};
use super::ty::{Access, LenExpr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    C,
    Cpp,
    Rust,
    Go,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VerifyMode {
    #[default]
    Off,
    On,
    Required,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MemoryProof {
    #[default]
    Bounded,
    Unbounded,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Verify {
    pub mode: VerifyMode,
    pub bound: usize,
    pub lean: usize,
    pub memory: MemoryProof,
}

impl Default for Verify {
    fn default() -> Self {
        Self { mode: VerifyMode::Off, bound: DEFAULT_PROOF_BOUND, lean: 0, memory: MemoryProof::Bounded }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawParam {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawContract {
    pub name: String,
    pub lang: Lang,
    pub source: PathBuf,
    pub function: String,
    pub returns: String,
    #[serde(default, rename = "param")]
    pub params: Vec<RawParam>,
    #[serde(default)]
    pub targets: Vec<Target>,
    #[serde(default)]
    pub intrinsics: Vec<Target>,
    #[serde(default = "speedup")]
    pub min_speedup: f64,
    #[serde(default)]
    pub float_ulps: u32,
    #[serde(default = "max_len")]
    pub max_len: usize,
    #[serde(default)]
    pub include: Vec<PathBuf>,
    #[serde(default)]
    pub defines: Vec<String>,
    #[serde(default)]
    pub verify: Verify,
}

const fn speedup() -> f64 {
    DEFAULT_SPEEDUP
}

const fn max_len() -> usize {
    DEFAULT_MAX_LEN
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    Scalar(Scalar),
    Buffer { elem: Scalar, access: Access, len: LenExpr },
    SliceLen { of: usize },
}

#[derive(Debug)]
pub struct Param {
    pub name: String,
    pub kind: ParamKind,
    pub orig: Option<String>,
}

#[derive(Debug)]
pub struct Contract {
    pub name: String,
    pub lang: Lang,
    pub source: PathBuf,
    pub function: String,
    pub ret: Option<Scalar>,
    pub params: Vec<Param>,
    pub targets: Vec<Target>,
    pub intrinsics: Vec<Target>,
    pub min_speedup: f64,
    pub float_ulps: u32,
    pub max_len: usize,
    pub include: Vec<PathBuf>,
    pub defines: Vec<String>,
    pub verify: Verify,
}

impl TryFrom<RawContract> for Contract {
    type Error = miette::Report;

    fn try_from(raw: RawContract) -> Result<Self> {
        if raw.name.is_empty() || !raw.name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            bail!("unit name `{}` must match [A-Za-z0-9_]+", raw.name);
        }
        let ret = match raw.returns.as_str() {
            "void" => None,
            other => Some(scalar(other)?),
        };
        let kinds = raw.params.iter().map(|p| kind(p, &raw.params)).collect::<Result<Vec<_>>>()?;
        let params =
            raw.params.into_iter().zip(kinds).map(|(p, kind)| Param { name: p.name, kind, orig: p.orig }).collect();
        Ok(Self {
            name: raw.name,
            lang: raw.lang,
            source: raw.source,
            function: raw.function,
            ret,
            params,
            targets: raw.targets,
            intrinsics: raw.intrinsics,
            min_speedup: raw.min_speedup,
            float_ulps: raw.float_ulps,
            max_len: raw.max_len,
            include: raw.include,
            defines: raw.defines,
            verify: raw.verify,
        })
    }
}

fn scalar(s: &str) -> Result<Scalar> {
    s.parse().map_err(|_| miette!("unknown type `{s}`"))
}

fn kind(p: &RawParam, all: &[RawParam]) -> Result<ParamKind> {
    let index_of = |name: &str| all.iter().position(|q| q.name == name);
    Ok(match (p.ty.strip_prefix("ptr<").and_then(|r| r.strip_suffix('>')), &p.len_of) {
        (Some(elem), _) => {
            let len = p.len.as_deref().ok_or_else(|| miette!("buffer `{}` needs `len`", p.name))?;
            let len =
                LenExpr::parse(len, |n| index_of(n).filter(|&i| scalar(&all[i].ty).is_ok_and(Scalar::is_integer)))?;
            ParamKind::Buffer { elem: scalar(elem)?, access: p.access.unwrap_or_default(), len }
        }
        (None, Some(of)) => {
            ParamKind::SliceLen { of: index_of(of).ok_or_else(|| miette!("`len_of = {of}` names no parameter"))? }
        }
        (None, None) => ParamKind::Scalar(scalar(&p.ty)?),
    })
}

impl Contract {
    pub fn variants(&self) -> impl Iterator<Item = Variant> + '_ {
        self.targets.iter().map(|&t| Variant::Asm(t)).chain(self.intrinsics.iter().map(|&t| Variant::Intrinsics(t)))
    }

    pub fn ref_symbol(&self) -> String {
        format!("aa_{}_ref", self.name)
    }

    pub fn kernel_type(&self, param: &Param) -> Scalar {
        match param.kind {
            ParamKind::Scalar(s) | ParamKind::Buffer { elem: s, .. } => s,
            ParamKind::SliceLen { .. } => Scalar::Usize,
        }
    }

    pub fn len_text(&self, len: LenExpr) -> String {
        len.render(|i| &self.params[i].name)
    }

    pub fn ret_text(&self) -> &'static str {
        self.ret.map_or("void", Scalar::c)
    }

    pub fn is_slice_data(&self, index: usize) -> bool {
        self.params.iter().any(|p| matches!(p.kind, ParamKind::SliceLen { of } if of == index))
    }
}
