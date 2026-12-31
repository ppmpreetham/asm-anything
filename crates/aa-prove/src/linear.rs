use arrayvec::ArrayVec;

use super::lin::{CORE, Lin, TOP, Work, contradicts, refutes};
use super::literals::{Literal, Literals, Side, literals, side};
use super::term::{T, Terms};
use super::translate::{Derived, OPEN, Translate, WRAP};

const SPLITS: usize = 4;
const ATOMS: usize = 256;
const GOALS: usize = 8;

#[derive(Debug, Default)]
struct Base {
    rows: Vec<Lin>,
    pending: Vec<Side>,
    derived: Vec<Derived>,
    congruences: Vec<Lin>,
    open: ArrayVec<T, OPEN>,
    fixed: Vec<(T, Lin)>,
    absurd: bool,
}

#[derive(Debug, Default)]
pub struct Scratch {
    rows: Vec<Lin>,
    work: Work,
    base: Base,
    key: Option<T>,
    pending: Vec<Side>,
    derived: Vec<Derived>,
    wrap: bool,
    used: u32,
    core: ArrayVec<T, CORE>,
    fixed: Vec<(T, Lin)>,
}

impl Scratch {
    pub fn wrapping(wrap: bool) -> Self {
        Self { wrap, ..Self::default() }
    }

    pub fn fueled(mut self, fuel: usize) -> Self {
        self.work.limit(fuel);
        self
    }

    pub const fn starved(&self) -> bool {
        self.work.starved()
    }

    fn entails(&mut self, row: &Lin) -> bool {
        row.scale(-1)
            .and_then(|r| r.shifted(-1))
            .is_some_and(|negated| refutes(&self.rows, &negated, &mut self.work, &self.core))
    }

    fn in_range(&mut self, l: &Lin) -> bool {
        self.entails(l) && Lin::konst(TOP).minus(l).is_some_and(|r| self.entails(&r))
    }
}

fn window(s: &mut Scratch, l: &Lin) -> Option<Lin> {
    let shifts = if s.wrap { &[0, WRAP, -WRAP][..] } else { &[0][..] };
    shifts.iter().filter_map(|&j| l.shifted(j)).find(|w| s.in_range(w))
}

fn wrapped(s: &mut Scratch, x: T, l: &Lin) -> Lin {
    s.used += 1;
    let wraps = Lin::atom(T::from_id(u32::MAX - s.used));
    let value = wraps.scale(WRAP).and_then(|w| l.minus(&w)).unwrap_or_else(|| Lin::atom(x));
    s.rows.extend([Some(value), Lin::konst(TOP).minus(&value)].into_iter().flatten());
    value
}

fn ranged(s: &mut Scratch, side: &Side, fallback: bool) -> Option<Side> {
    let (Literal::Le(x, y) | Literal::Lt(x, y) | Literal::Eq(x, y) | Literal::Ne(x, y)) = side.l;
    let fit = |s: &mut Scratch, l: &Lin, x: T| {
        if let Some(&(_, known)) = s.fixed.iter().find(|&&(y, _)| y == x) {
            return Some(known);
        }
        let found = window(s, l).or_else(|| fallback.then(|| wrapped(s, x, l)))?;
        s.fixed.push((x, found));
        Some(found)
    };
    let a = fit(s, &side.a, x)?;
    Some(Side { a, b: fit(s, &side.b, y)?, ..*side })
}

fn admit(s: &mut Scratch, side: &Side, last: bool) -> bool {
    let fallback = last && !matches!(side.l, Literal::Eq(..));
    match (side.l, ranged(s, side, fallback)) {
        (Literal::Ne(..), Some(r)) => {
            let strict = [r.b.minus(&r.a), r.a.minus(&r.b)].into_iter().flatten().find(|d| s.entails(d));
            strict.and_then(|d| d.shifted(-1)).map(|row| s.rows.push(row)).is_some()
        }
        (_, Some(r)) => {
            s.rows.extend(r.rows().into_iter().flatten());
            true
        }
        (Literal::Eq(..), None) => {
            let diff = side.a.minus(&side.b);
            let solution = diff.as_ref().and_then(|d| d.solved().find(|(_, r)| s.in_range(r)));
            let rows = solution.and_then(|(x, r)| Some([Lin::atom(x).minus(&r)?, r.minus(&Lin::atom(x))?]));
            rows.map(|rows| s.rows.extend(rows)).is_some()
                || last
                    && ranged(s, side, true).is_some_and(|r| {
                        s.rows.extend(r.rows().into_iter().flatten());
                        true
                    })
        }
        _ => false,
    }
}

fn implied(diff: &Lin, congruences: &[Lin]) -> bool {
    let d = diff.modular();
    let neg = diff.scale(-1).map(|n| n.modular());
    (d.is_const() && d.k == 0) || congruences.iter().any(|c| *c == d || Some(c) == neg.as_ref())
}

fn usable(s: &mut Scratch, d: &Derived) -> bool {
    let ok = d.needs.is_none_or(|n| s.in_range(&n)) && d.requires.is_none_or(|r| s.entails(&r));
    if ok {
        s.rows.extend(d.rows.into_iter().flatten());
    }
    ok
}

fn seed_atoms(rows: &mut Vec<Lin>, sides: &[Side], derived: &[Derived]) {
    let mut atoms: ArrayVec<T, ATOMS> = ArrayVec::new();
    let from_sides = sides.iter().flat_map(|side| side.a.vars().chain(side.b.vars()));
    let from_derived = derived.iter().flat_map(|d| d.rows.iter().flatten().flat_map(Lin::vars));
    for x in from_sides.chain(from_derived) {
        if !atoms.contains(&x) && atoms.try_push(x).is_err() {
            break;
        }
    }
    rows.extend(atoms.iter().flat_map(|&x| [Some(Lin::atom(x)), Lin::konst(TOP).minus(&Lin::atom(x))]).flatten());
}

fn settle(s: &mut Scratch, pending: &mut Vec<Side>, derived: &mut Vec<Derived>) {
    loop {
        let before = pending.len() + derived.len();
        derived.retain(|d| !usable(s, d));
        pending.retain(|side| !admit(s, side, false));
        if pending.len() + derived.len() == before {
            break;
        }
    }
    pending.retain(|side| !admit(s, side, true));
}

fn prepare(t: &Terms, s: &mut Scratch, given: &[Literal], cases: &[(T, bool)], b: &mut Base) {
    let mut tr = Translate { wrap: s.wrap, t, cases, open: ArrayVec::new(), derived: Vec::new(), used: s.used };
    b.pending.clear();
    b.pending.extend(given.iter().filter_map(|&l| side(&mut tr, l)));
    let Translate { open, derived, used, .. } = tr;
    s.used = used;
    (b.open, b.derived) = (open, derived);
    s.rows.clear();
    s.fixed.clear();
    s.core.clear();
    seed_atoms(&mut s.rows, &b.pending, &b.derived);
    b.congruences.clear();
    let equal = b.pending.iter().filter(|side| matches!(side.l, Literal::Eq(..)));
    b.congruences.extend(equal.filter_map(|side| side.a.minus(&side.b).map(|d| d.modular())));
    settle(s, &mut b.pending, &mut b.derived);
    b.rows.clear();
    b.rows.extend_from_slice(&s.rows);
    b.fixed.clear();
    b.fixed.extend_from_slice(&s.fixed);
    b.absurd = contradicts(&s.rows, &mut s.work);
}

fn conclude(t: &Terms, s: &mut Scratch, b: &Base, wanted: &[Literal], cases: &[(T, bool)]) -> (bool, Option<T>) {
    if b.absurd {
        return (true, None);
    }
    let open: ArrayVec<T, OPEN> = b.open.iter().copied().collect();
    let mut tr = Translate { wrap: s.wrap, t, cases, open, derived: Vec::new(), used: s.used };
    let Some(goals) = wanted.iter().map(|&l| side(&mut tr, l)).collect::<Option<ArrayVec<Side, GOALS>>>() else {
        return (false, None);
    };
    let Translate { open, derived: fresh, used, .. } = tr;
    s.used = used;
    s.rows.clear();
    s.rows.extend_from_slice(&b.rows);
    s.fixed.clear();
    s.fixed.extend_from_slice(&b.fixed);
    seed_atoms(&mut s.rows, &goals, &fresh);
    s.core.clear();
    let sides = goals.iter().flat_map(|g| g.a.vars().chain(g.b.vars()));
    let structural = b.derived.iter().chain(&fresh).flat_map(|d| d.rows.iter().flatten().flat_map(Lin::vars));
    for v in sides.chain(structural) {
        if !s.core.contains(&v) && s.core.try_push(v).is_err() {
            break;
        }
    }
    let mut touched: ArrayVec<T, ATOMS> = ArrayVec::new();
    let new_sides = goals.iter().flat_map(|g| g.a.vars().chain(g.b.vars()));
    for v in new_sides.chain(fresh.iter().flat_map(|d| d.rows.iter().flatten().flat_map(Lin::vars))) {
        if !touched.contains(&v) && touched.try_push(v).is_err() {
            break;
        }
    }
    let near = |l: &Lin| l.vars().any(|v| touched.contains(&v));
    let (mut pending, mut derived) = (std::mem::take(&mut s.pending), std::mem::take(&mut s.derived));
    pending.clear();
    pending.extend(b.pending.iter().filter(|side| near(&side.a) || near(&side.b)).copied());
    derived.clear();
    derived.extend(b.derived.iter().filter(|d| d.rows.iter().flatten().any(near)).copied().chain(fresh));
    settle(s, &mut pending, &mut derived);
    (s.pending, s.derived) = (pending, derived);
    let proved = goals.iter().all(|g| {
        let congruent = matches!(g.l, Literal::Eq(..)) && g.a.minus(&g.b).is_some_and(|d| implied(&d, &b.congruences));
        congruent
            || ranged(s, g, true).is_some_and(|r| match r.l {
                Literal::Ne(..) => [r.a.minus(&r.b), r.b.minus(&r.a)]
                    .into_iter()
                    .flatten()
                    .filter_map(|d| d.shifted(-1))
                    .any(|row| s.entails(&row)),
                Literal::Eq(..) => {
                    let rows = r.rows();
                    rows.iter().all(Option::is_some) && rows.iter().flatten().all(|row| s.entails(row))
                }
                _ => r.rows()[0].is_some_and(|row| s.entails(&row)),
            })
    });
    (proved, open.first().copied())
}

fn split(t: &Terms, s: &mut Scratch, given: &[Literal], wanted: &[Literal], cases: &[(T, bool)], c: T) -> bool {
    [true, false].into_iter().all(|yes| {
        let mut extra: Literals = given.iter().copied().collect();
        literals(t, c, yes, &mut extra);
        let mut chosen: ArrayVec<(T, bool), SPLITS> = cases.iter().copied().collect();
        chosen.push((c, yes));
        decide(t, s, &extra, wanted, &chosen)
    })
}

fn decide(t: &Terms, s: &mut Scratch, given: &[Literal], wanted: &[Literal], cases: &[(T, bool)]) -> bool {
    let mut b = Base::default();
    prepare(t, s, given, cases, &mut b);
    match conclude(t, s, &b, wanted, cases) {
        (false, Some(c)) if cases.len() < SPLITS => split(t, s, given, wanted, cases, c),
        (proved, _) => proved,
    }
}

pub fn entails(t: &Terms, s: &mut Scratch, assume: T, goal: T) -> bool {
    s.work.refuel();
    if t.konst(assume) == Some(0) || t.konst(goal) == Some(1) {
        return true;
    }
    let (mut given, mut wanted) = (Literals::new(), Literals::new());
    literals(t, assume, true, &mut given);
    if t.konst(goal) == Some(0) {
        wanted.push(Literal::Lt(goal, goal));
    } else if !literals(t, goal, true, &mut wanted) {
        return false;
    }
    if wanted.is_empty() {
        return true;
    }
    attempt(t, s, assume, &given, &wanted)
}

fn attempt(t: &Terms, s: &mut Scratch, assume: T, given: &[Literal], wanted: &[Literal]) -> bool {
    let mut b = std::mem::take(&mut s.base);
    if s.key != Some(assume) {
        prepare(t, s, given, &[], &mut b);
        s.key = Some(assume);
    }
    let mut proved = true;
    for w in wanted.chunks(1) {
        s.work.refuel();
        proved = match conclude(t, s, &b, w, &[]) {
            (false, Some(c)) => split(t, s, given, w, &[], c),
            (one, _) => one,
        };
        if !proved {
            break;
        }
    }
    s.base = b;
    proved
}
