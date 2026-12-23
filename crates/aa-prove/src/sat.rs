use std::collections::HashMap;

use varisat::{ExtendFormula, Lit, Solver};

use super::term::{Bit, Cmp, Node, Shift, T, Terms};

pub const CLAUSE_LIMIT: usize = 4_000_000;

#[derive(Debug)]
pub enum Decision {
    Equal,
    Differ(HashMap<u32, u64>),
    Unknown(String),
}

#[derive(Debug, Clone, Copy)]
struct Bv {
    start: usize,
    w: usize,
}

struct Blaster<'a> {
    t: &'a Terms,
    solver: Solver<'static>,
    lits: Vec<Lit>,
    cache: Vec<Option<Bv>>,
    vars: HashMap<u32, Bv>,
    truth: Lit,
    clauses: usize,
}

impl Blaster<'_> {
    fn at(&self, v: Bv, i: usize) -> Lit {
        self.lits[v.start + i]
    }

    fn emit(&mut self, w: usize, mut bit: impl FnMut(&mut Self, usize) -> Lit) -> Bv {
        let start = self.lits.len();
        for i in 0..w {
            let l = bit(self, i);
            self.lits.push(l);
        }
        Bv { start, w }
    }

    fn fresh(&mut self) -> Lit {
        self.solver.new_lit()
    }

    fn clause(&mut self, lits: &[Lit]) {
        self.clauses += 1;
        self.solver.add_clause(lits);
    }

    fn and(&mut self, a: Lit, b: Lit) -> Lit {
        let f = !self.truth;
        if a == f || b == f || a == !b {
            return f;
        }
        if a == self.truth || a == b {
            return b;
        }
        if b == self.truth {
            return a;
        }
        let c = self.fresh();
        self.clause(&[!c, a]);
        self.clause(&[!c, b]);
        self.clause(&[c, !a, !b]);
        c
    }

    fn or(&mut self, a: Lit, b: Lit) -> Lit {
        !self.and(!a, !b)
    }

    fn xor(&mut self, a: Lit, b: Lit) -> Lit {
        let f = !self.truth;
        if a == f || b == f {
            return if a == f { b } else { a };
        }
        if a == self.truth || b == self.truth {
            return if a == self.truth { !b } else { !a };
        }
        if a == b || a == !b {
            return if a == b { f } else { self.truth };
        }
        let c = self.fresh();
        self.clause(&[!c, a, b]);
        self.clause(&[!c, !a, !b]);
        self.clause(&[c, !a, b]);
        self.clause(&[c, a, !b]);
        c
    }

    fn mux(&mut self, s: Lit, a: Lit, b: Lit) -> Lit {
        if s == self.truth || a == b {
            return a;
        }
        if s == !self.truth {
            return b;
        }
        let c = self.fresh();
        self.clause(&[!s, !a, c]);
        self.clause(&[!s, a, !c]);
        self.clause(&[s, !b, c]);
        self.clause(&[s, b, !c]);
        c
    }

    fn carry(&mut self, x: Lit, y: Lit, c: Lit) -> (Lit, Lit) {
        let p = self.xor(x, y);
        let g = self.and(x, y);
        let pc = self.and(p, c);
        (p, self.or(g, pc))
    }

    fn adder(&mut self, a: Bv, b: Bv) -> Bv {
        let mut carry = !self.truth;
        self.emit(a.w, |s, i| {
            let (p, next) = s.carry(s.at(a, i), s.at(b, i), carry);
            let sum = s.xor(p, carry);
            carry = next;
            sum
        })
    }

    fn konst(&mut self, v: u64, w: usize) -> Bv {
        self.emit(w, |s, i| if v >> i & 1 == 1 { s.truth } else { !s.truth })
    }

    fn ult(&mut self, a: Bv, b: Bv, signed: bool) -> Lit {
        let top = a.w - 1;
        let flip = |l: Lit, i: usize| if signed && i == top { !l } else { l };
        let borrow = (0..a.w).fold(self.truth, |c, i| {
            let (x, y) = (flip(self.at(a, i), i), !flip(self.at(b, i), i));
            self.carry(x, y, c).1
        });
        !borrow
    }

    fn equal(&mut self, a: Bv, b: Bv) -> Lit {
        (0..a.w).fold(self.truth, |acc, i| {
            let same = !self.xor(self.at(a, i), self.at(b, i));
            self.and(acc, same)
        })
    }

    fn mul(&mut self, a: Bv, b: Bv) -> Bv {
        let zero = !self.truth;
        let start = self.konst(0, a.w);
        (0..a.w).fold(start, |acc, i| {
            let row = self.emit(a.w, |s, j| if j < i { zero } else { s.and(s.at(a, j - i), s.at(b, i)) });
            self.adder(acc, row)
        })
    }

    fn shift(&mut self, op: Shift, a: Bv, s: Bv) -> Bv {
        let w = a.w;
        let fill = if op == Shift::Ashr { self.at(a, w - 1) } else { !self.truth };
        let stages = usize::try_from(usize::BITS - w.leading_zeros()).unwrap_or(7).min(s.w);
        let cur = (0..stages).fold(a, |cur, k| {
            let (d, bit) = (1usize << k, self.at(s, k));
            self.emit(w, |me, i| {
                let moved = match op {
                    Shift::Shl => i.checked_sub(d).map_or(fill, |j| me.at(cur, j)),
                    Shift::Lshr | Shift::Ashr if i + d < w => me.at(cur, i + d),
                    Shift::Lshr | Shift::Ashr => fill,
                };
                me.mux(bit, moved, me.at(cur, i))
            })
        });
        let over = (stages..s.w).fold(!self.truth, |acc, k| {
            let bit = self.at(s, k);
            self.or(acc, bit)
        });
        self.emit(w, |me, i| me.mux(over, fill, me.at(cur, i)))
    }

    fn widen(&mut self, a: Bv, w: usize, signed: bool) -> Bv {
        let fill = if signed { self.at(a, a.w - 1) } else { !self.truth };
        self.emit(w, |s, i| if i < a.w { s.at(a, i) } else { fill })
    }

    fn fold_bits(&mut self, op: Bit, kids: &[T], w: usize) -> Result<Bv, String> {
        let (first, rest) = kids.split_first().ok_or("an empty bitwise node")?;
        let start = self.bits(*first)?;
        rest.iter().try_fold(start, |acc, &y| {
            let b = self.bits(y)?;
            Ok(self.emit(w, |s, i| {
                let (l, r) = (s.at(acc, i), s.at(b, i));
                match op {
                    Bit::And => s.and(l, r),
                    Bit::Or => s.or(l, r),
                    Bit::Xor => s.xor(l, r),
                }
            }))
        })
    }

    fn bits(&mut self, x: T) -> Result<Bv, String> {
        let slot = usize::try_from(x.id()).unwrap_or(usize::MAX);
        if let Some(&Some(b)) = self.cache.get(slot) {
            return Ok(b);
        }
        if self.clauses > CLAUSE_LIMIT {
            return Err("the bit-level problem is too large".into());
        }
        let t = self.t;
        let w = usize::from(t.width(x));
        let out = match t.node(x) {
            Node::Const(v) => self.konst(v, w),
            Node::Var(id) => {
                let v = self.emit(w, |s, _| s.fresh());
                self.vars.insert(id, v);
                v
            }
            Node::Float(..) => self.emit(w, |s, _| s.fresh()),
            Node::Add(span) => {
                let Some((&first, rest)) = t.kids(span).split_first() else {
                    return Ok(self.konst(0, w));
                };
                let start = self.bits(first)?;
                rest.iter().try_fold(start, |acc, &y| self.bits(y).map(|b| self.adder(acc, b)))?
            }
            Node::Mul(a, b) => {
                let (a, b) = (self.bits(a)?, self.bits(b)?);
                self.mul(a, b)
            }
            Node::Bits(op, span) => self.fold_bits(op, t.kids(span), w)?,
            Node::Not(a) => {
                let a = self.bits(a)?;
                self.emit(w, |s, i| !s.at(a, i))
            }
            Node::Shift(op, a, s) => {
                let (a, s) = (self.bits(a)?, self.bits(s)?);
                self.shift(op, a, s)
            }
            Node::Extract(a, lo) => self.bits(a).map(|a| Bv { start: a.start + usize::from(lo), w })?,
            Node::Concat(h, l) => {
                let (h, l) = (self.bits(h)?, self.bits(l)?);
                self.emit(w, |s, i| if i < l.w { s.at(l, i) } else { s.at(h, i - l.w) })
            }
            Node::Zext(a) => self.bits(a).map(|a| self.widen(a, w, false))?,
            Node::Sext(a) => self.bits(a).map(|a| self.widen(a, w, true))?,
            Node::Ite(c, a, b) => {
                let (c, a, b) = (self.bits(c)?, self.bits(a)?, self.bits(b)?);
                let c = self.at(c, 0);
                self.emit(w, |s, i| s.mux(c, s.at(a, i), s.at(b, i)))
            }
            Node::Cmp(op, a, b) => {
                let (a, b) = (self.bits(a)?, self.bits(b)?);
                let r = if op == Cmp::Eq { self.equal(a, b) } else { self.ult(a, b, op == Cmp::Slt) };
                self.emit(1, |_, _| r)
            }
        };
        if let Some(cell) = self.cache.get_mut(slot) {
            *cell = Some(out);
        }
        Ok(out)
    }
}

pub fn decide(t: &Terms, pairs: &[(T, T)]) -> Decision {
    if pairs.iter().all(|(a, b)| a == b) {
        return Decision::Equal;
    }
    let mut solver = Solver::new();
    let truth = solver.new_lit();
    solver.add_clause(&[truth]);
    let mut b =
        Blaster { t, solver, lits: Vec::new(), cache: vec![None; t.len()], vars: HashMap::new(), truth, clauses: 0 };
    let mut diffs = Vec::new();
    for &(x, y) in pairs.iter().filter(|(x, y)| x != y) {
        match (b.bits(x), b.bits(y)) {
            (Ok(p), Ok(q)) => diffs.push(!b.equal(p, q)),
            (Err(e), _) | (_, Err(e)) => return Decision::Unknown(e),
        }
    }
    b.solver.add_clause(&diffs);
    match b.solver.solve() {
        Ok(false) => Decision::Equal,
        Ok(true) => {
            let model = b.solver.model().unwrap_or_default();
            let holds = |l: Lit| model.get(l.var().index()).is_some_and(|&m| m == l);
            let env = b
                .vars
                .iter()
                .map(|(&id, &v)| (id, (0..v.w).fold(0u64, |acc, i| acc | (u64::from(holds(b.at(v, i))) << i))))
                .collect();
            Decision::Differ(env)
        }
        Err(e) => Decision::Unknown(e.to_string()),
    }
}
