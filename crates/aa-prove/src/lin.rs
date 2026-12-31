use std::cmp::Ordering;

use arrayvec::ArrayVec;

use super::simplex::refuted;
use super::term::T;

pub const TOP: i128 = (1 << 64) - 1;
const ROW_LIMIT: usize = 600;
pub const FUEL: usize = 1_000_000;
pub const DEEP_FUEL: usize = 30_000_000;
const VARS: usize = 64;
pub const CORE: usize = 128;
const SLOTS: usize = 12;
const EMPTY: (T, i128) = (T::from_id(0), 0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lin {
    len: u8,
    slots: [(T, i128); SLOTS],
    pub k: i128,
}

impl Lin {
    pub const fn konst(k: i128) -> Self {
        Self { len: 0, slots: [EMPTY; SLOTS], k }
    }

    pub const fn atom(x: T) -> Self {
        let mut slots = [EMPTY; SLOTS];
        slots[0] = (x, 1);
        Self { len: 1, slots, k: 0 }
    }

    pub fn terms(&self) -> &[(T, i128)] {
        &self.slots[..usize::from(self.len)]
    }

    pub fn vars(&self) -> impl Iterator<Item = T> + '_ {
        self.terms().iter().map(|&(x, _)| x)
    }

    pub const fn is_const(&self) -> bool {
        self.len == 0
    }

    pub fn coeff(&self, x: T) -> i128 {
        self.terms().iter().find(|&&(y, _)| y == x).map_or(0, |&(_, c)| c)
    }

    fn build(parts: impl Iterator<Item = (T, i128)>, k: i128) -> Option<Self> {
        let mut out = Self::konst(k);
        for (x, c) in parts.filter(|&(_, c)| c != 0) {
            *out.slots.get_mut(usize::from(out.len))? = (x, c);
            out.len += 1;
        }
        Some(out)
    }

    pub fn scale(&self, f: i128) -> Option<Self> {
        let parts: ArrayVec<(T, i128), SLOTS> =
            self.terms().iter().map(|&(x, c)| c.checked_mul(f).map(|c| (x, c))).collect::<Option<_>>()?;
        Self::build(parts.into_iter(), self.k.checked_mul(f)?)
    }

    pub fn plus(&self, o: &Self) -> Option<Self> {
        let (mut a, mut b) = (self.terms().iter().copied().peekable(), o.terms().iter().copied().peekable());
        let mut merged: ArrayVec<(T, i128), { 2 * SLOTS }> = ArrayVec::new();
        while let Some(next) = match (a.peek().copied(), b.peek().copied()) {
            (Some((x, c)), Some((y, d))) => match x.cmp(&y) {
                Ordering::Less => a.next(),
                Ordering::Greater => b.next(),
                Ordering::Equal => {
                    a.next();
                    b.next();
                    Some((x, c.checked_add(d)?))
                }
            },
            (Some(_), None) => a.next(),
            (None, _) => b.next(),
        } {
            merged.push(next);
        }
        Self::build(merged.into_iter(), self.k.checked_add(o.k)?)
    }

    pub fn minus(&self, o: &Self) -> Option<Self> {
        self.plus(&o.scale(-1)?)
    }

    pub fn shifted(&self, k: i128) -> Option<Self> {
        Some(Self { k: self.k.checked_add(k)?, ..*self })
    }

    pub fn modular(&self) -> Self {
        let wrap = |c: i128| c.rem_euclid(TOP + 1);
        Self::build(self.terms().iter().map(|&(x, c)| (x, wrap(c))), wrap(self.k)).unwrap_or(*self)
    }

    pub fn solved(&self) -> impl Iterator<Item = (T, Self)> + '_ {
        self.terms().iter().filter(|(_, c)| c.abs() == 1).filter_map(|&(x, c)| {
            let rest = self.minus(&Self::atom(x).scale(c)?)?;
            Some((x, if c == 1 { rest.scale(-1)? } else { rest }))
        })
    }
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn tighten(row: &Lin) -> Option<Lin> {
    let g = row.terms().iter().fold(0i128, |g, &(_, c)| gcd(g, c.abs()));
    if g > 1 {
        return Lin::build(row.terms().iter().map(|&(x, c)| (x, c / g)), row.k.div_euclid(g));
    }
    Some(*row)
}

fn combine(p: &Lin, n: &Lin, x: T) -> Option<Lin> {
    let (cp, cn) = (p.coeff(x), -n.coeff(x));
    tighten(&p.scale(cn)?.plus(&n.scale(cp)?)?)
}

fn pivot(rows: &[Lin]) -> Option<(Lin, T, i128)> {
    rows.iter().find_map(|r| {
        rows.binary_search(&r.scale(-1)?).ok()?;
        r.terms().iter().find(|(_, c)| c.abs() == 1).map(|&(x, c)| (*r, x, c))
    })
}

fn substitute(rows: &mut Vec<Lin>, fresh: &mut Vec<Lin>) {
    fresh.clear();
    fresh.extend(rows.iter().filter_map(tighten));
    std::mem::swap(rows, fresh);
    rows.sort_unstable();
    rows.dedup();
    while let Some((r, x, c)) = pivot(rows) {
        fresh.clear();
        fresh.extend(rows.iter().filter_map(|q| match q.coeff(x) {
            0 => Some(*q),
            f => tighten(&q.minus(&r.scale(f * c)?)?),
        }));
        std::mem::swap(rows, fresh);
        rows.sort_unstable();
        rows.dedup();
    }
}

struct Seen {
    x: T,
    pos: usize,
    neg: usize,
    unit_pos: bool,
    unit_neg: bool,
}

fn pick(rows: &[Lin]) -> Option<(T, usize)> {
    let mut seen: ArrayVec<Seen, VARS> = ArrayVec::new();
    for (x, c) in rows.iter().flat_map(|r| r.terms().iter().copied()) {
        let at = match seen.iter().position(|e| e.x == x) {
            Some(i) => i,
            None if seen.try_push(Seen { x, pos: 0, neg: 0, unit_pos: true, unit_neg: true }).is_ok() => seen.len() - 1,
            None => continue,
        };
        let e = &mut seen[at];
        if c > 0 {
            (e.pos, e.unit_pos) = (e.pos + 1, e.unit_pos && c == 1);
        } else {
            (e.neg, e.unit_neg) = (e.neg + 1, e.unit_neg && c == -1);
        }
    }
    let weight = |e: &Seen| match (e.unit_pos, e.unit_neg) {
        (true, true) => e.pos * e.neg,
        (true, false) | (false, true) => 4 * e.pos * e.neg + 1,
        (false, false) => 16 * e.pos * e.neg + 2,
    };
    seen.iter().min_by_key(|e| weight(e)).map(|e| (e.x, e.pos * e.neg))
}

fn infeasible(rows: &mut Vec<Lin>, fresh: &mut Vec<Lin>, fuel: &mut usize) -> bool {
    substitute(rows, fresh);
    while let Some((x, pairs)) = pick(rows) {
        let Some(left) = fuel.checked_sub(pairs.max(1)) else {
            *fuel = usize::MAX;
            return rows.iter().any(|r| r.is_const() && r.k < 0);
        };
        *fuel = left;
        fresh.clear();
        let negative = |r: &&Lin| r.coeff(x) < 0;
        let pos = rows.iter().filter(|r| r.coeff(x) > 0);
        fresh.extend(pos.flat_map(|p| rows.iter().filter(negative).filter_map(move |n| combine(p, n, x))));
        if fresh.iter().any(|r| r.is_const() && r.k < 0) {
            return true;
        }
        rows.retain(|r| r.coeff(x) == 0 && !(r.is_const() && r.k >= 0));
        rows.append(fresh);
        rows.sort_unstable();
        rows.dedup();
        rows.truncate(ROW_LIMIT);
    }
    rows.iter().any(|r| r.is_const() && r.k < 0)
}

#[derive(Debug, Default)]
pub struct Work {
    rows: Vec<Lin>,
    fresh: Vec<Lin>,
    fuel: usize,
    limit: usize,
    starved: bool,
}

impl Work {
    pub fn refuel(&mut self) {
        self.fuel = if self.limit == 0 { FUEL } else { self.limit };
    }

    pub const fn limit(&mut self, fuel: usize) {
        self.limit = fuel;
    }

    pub const fn starved(&self) -> bool {
        self.starved
    }

    fn infeasible(&mut self) -> bool {
        let found = infeasible(&mut self.rows, &mut self.fresh, &mut self.fuel);
        if self.fuel == usize::MAX {
            (self.fuel, self.starved) = (0, true);
        }
        found
    }
}

pub fn contradicts(rows: &[Lin], work: &mut Work) -> bool {
    work.rows.clear();
    work.rows.extend_from_slice(rows);
    work.infeasible()
}

pub fn refutes(rows: &[Lin], negated: &Lin, work: &mut Work, core: &[T]) -> bool {
    if negated.is_const() {
        return negated.k < 0 || contradicts(rows, work);
    }
    let mut vars: ArrayVec<T, CORE> = negated.vars().collect();
    work.rows.clear();
    work.rows.extend(rows.iter().filter(|r| r.vars().all(|v| vars.contains(&v))).copied());
    work.rows.push(*negated);
    if work.infeasible() {
        return true;
    }
    for v in core.iter().copied() {
        if !vars.contains(&v) && vars.try_push(v).is_err() {
            break;
        }
    }
    loop {
        work.rows.clear();
        work.rows.extend(rows.iter().filter(|r| r.vars().all(|v| vars.contains(&v))).copied());
        work.rows.push(*negated);
        if work.infeasible() {
            return true;
        }
        let before = vars.len();
        let mut grown: ArrayVec<T, CORE> = ArrayVec::new();
        for v in rows.iter().filter(|r| r.vars().any(|v| vars.contains(&v))).flat_map(Lin::vars) {
            if !vars.contains(&v) && !grown.contains(&v) && grown.try_push(v).is_err() {
                break;
            }
        }
        for v in grown {
            if vars.try_push(v).is_err() {
                break;
            }
        }
        if vars.len() == before || work.fuel == 0 {
            break;
        }
    }
    work.rows.clear();
    work.rows.extend_from_slice(rows);
    work.rows.push(*negated);
    refuted(&work.rows)
}
