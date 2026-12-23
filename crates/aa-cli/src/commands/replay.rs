use std::fmt::{self, Write};

use aa_core::{Abi, host_abi};
use aa_prove::{ArgValue, Verdict, Witness};
use serde::Serialize;

use super::verify::Entry;
use crate::unit::Unit;

#[derive(Debug, Serialize)]
#[serde(tag = "replay", content = "detail", rename_all = "kebab-case")]
pub enum Native {
    Confirmed(String),
    Crashed,
    NotReproduced,
    NotRun(String),
}

impl fmt::Display for Native {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Confirmed(what) => write!(f, "confirmed on this CPU: {what}"),
            Self::Crashed => write!(f, "confirmed on this CPU: the replay crashed"),
            Self::NotReproduced => write!(f, "did not reproduce natively; the difference depends on alignment"),
            Self::NotRun(why) => write!(f, "not replayed: {why}"),
        }
    }
}

fn case_line(w: &Witness) -> String {
    w.args.iter().fold(String::from("C"), |mut line, a| {
        let _ = match a {
            ArgValue::Value(v) => write!(line, " {v:x}"),
            ArgValue::Bytes(b) if b.is_empty() => write!(line, " -"),
            ArgValue::Bytes(b) => write!(line, " ").and_then(|()| b.iter().try_for_each(|x| write!(line, "{x:02x}"))),
        };
        line
    })
}

pub fn replay(u: &Unit, report: &mut [Entry]) {
    let host = host_abi().map(Abi::arch);
    let pending: Vec<(usize, String)> = report
        .iter()
        .enumerate()
        .filter_map(|(k, e)| match &e.verdict {
            Verdict::Counterexample(w) if Some(e.arch) == host => Some((k, case_line(w))),
            _ => None,
        })
        .collect();
    if pending.is_empty() {
        return;
    }
    let cases = pending.iter().fold(String::new(), |acc, (_, l)| acc + l + "\n");
    let mut outcome = u.session().build().and_then(|s| s.replay(&cases));
    if let Ok(Some(crash)) = outcome.as_ref().map(|r| r.crash.as_deref()) {
        println!("  native replay crashed: {crash}");
    }
    pending.iter().enumerate().for_each(|(case, &(k, _))| {
        let e = &mut report[k];
        let native = match &mut outcome {
            Err(err) => Native::NotRun(format!("{err}")),
            Ok(r) if r.skipped.contains(&e.variant) => Native::NotRun("this CPU lacks the variant's features".into()),
            Ok(r) => match (r.fails.iter_mut().find(|f| f.case == case && f.variant == e.variant), &r.crash) {
                (Some(fail), _) => Native::Confirmed(std::mem::take(&mut fail.what)),
                (None, Some(_)) => Native::Crashed,
                (None, None) => Native::NotReproduced,
            },
        };
        println!("  {:<24} {native}", e.variant);
        e.native = Some(native);
    });
}
