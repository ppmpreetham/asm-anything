use std::collections::BTreeSet;

use aa_core::Arch;

use super::program::Program;
use super::run::{PATH_LIMIT, step, target};
use super::state::{State, Stop};
use super::term::{Access, Bit, T, Terms};
use super::x86::Next;

const SEGMENT_STEPS: usize = 200_000;

pub struct Segment<'a> {
    pub accesses: Vec<(T, Access)>,
    pub arrivals: Vec<(T, State<'a>)>,
}

pub fn segment<'a>(
    p: &Program,
    arch: Arch,
    start: &State<'a>,
    t: &mut Terms,
    heads: &BTreeSet<usize>,
) -> Result<Segment<'a>, Stop> {
    let one = t.c(1, 1);
    let mut live = vec![(one, *start, false)];
    let mut seg = Segment { accesses: Vec::new(), arrivals: Vec::new() };
    let mut steps = 0usize;
    while let Some((path, mut s, moved)) = live.pop() {
        if moved && heads.contains(&s.pc) {
            seg.arrivals.push((path, s));
            continue;
        }
        steps += 1;
        if steps > SEGMENT_STEPS {
            return Err(Stop::Limit);
        }
        let at = p.insns.get(s.pc).map_or(0, |i| i.line);
        let mark = t.accesses.len();
        let next = step(arch, &mut s, t, p)?;
        seg.accesses.extend(t.accesses.drain(mark..).map(|a| (path, a)));
        match next {
            Next::Fall => s.pc += 1,
            Next::Jump(l) => s.pc = target(p, l, at)?,
            Next::Ret => continue,
            Next::Branch(c, l) => match t.konst(c) {
                Some(1) => s.pc = target(p, l, at)?,
                Some(_) => s.pc += 1,
                None => {
                    if live.len() + seg.arrivals.len() + 2 > PATH_LIMIT {
                        return Err(Stop::Unsupported { line: at, what: format!("more than {PATH_LIMIT} paths") });
                    }
                    let mut taken = s;
                    taken.pc = target(p, l, at)?;
                    live.push((t.bits(Bit::And, path, c), taken, true));
                    let nc = t.not(c);
                    s.pc += 1;
                    live.push((t.bits(Bit::And, path, nc), s, true));
                    continue;
                }
            },
        }
        live.push((path, s, true));
    }
    Ok(seg)
}
