use miette::{IntoDiagnostic, Result, miette};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    #[default]
    Ro,
    Rw,
    Wo,
}

impl Access {
    pub const fn writes(self) -> bool {
        matches!(self, Self::Rw | Self::Wo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LenExpr {
    Const(usize),
    Param { index: usize, mul: usize, div: usize },
}

impl LenExpr {
    pub fn parse(expr: &str, index_of: impl Fn(&str) -> Option<usize>) -> Result<Self> {
        let expr = expr.trim();
        if let Ok(n) = expr.parse() {
            return Ok(Self::Const(n));
        }
        let (name, mul, div) = match (expr.split_once('*'), expr.split_once('/')) {
            (Some((name, k)), _) => (name, k.trim().parse().into_diagnostic()?, 1),
            (_, Some((name, k))) => (name, 1, k.trim().parse().into_diagnostic()?),
            _ => (expr, 1, 1),
        };
        let index = index_of(name.trim()).ok_or_else(|| miette!("length `{expr}` names no integer parameter"))?;
        Ok(Self::Param { index, mul, div })
    }

    pub fn eval(self, values: &[u64]) -> usize {
        match self {
            Self::Const(n) => n,
            Self::Param { index, mul, div } => {
                values.get(index).and_then(|&v| usize::try_from(v).ok()).map_or(0, |v| v.saturating_mul(mul) / div)
            }
        }
    }

    pub fn param_value(self, elements: usize) -> Option<(usize, u64)> {
        match self {
            Self::Const(_) => None,
            Self::Param { index, mul, div } => u64::try_from(elements * div / mul).ok().map(|v| (index, v)),
        }
    }

    pub fn render<'a>(self, name_of: impl Fn(usize) -> &'a str) -> String {
        match self {
            Self::Const(n) => n.to_string(),
            Self::Param { index, mul: 1, div: 1 } => name_of(index).to_owned(),
            Self::Param { index, mul, div: 1 } => format!("{}*{mul}", name_of(index)),
            Self::Param { index, div, .. } => format!("{}/{div}", name_of(index)),
        }
    }
}
