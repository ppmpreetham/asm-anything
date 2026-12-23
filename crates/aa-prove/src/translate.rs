use arrayvec::ArrayVec;

use super::lin::Lin;
use super::term::{Bit, Node, Shift, Span, T, Terms};

pub const OPEN: usize = 8;
pub const WRAP: i128 = 1 << 64;

#[derive(Debug, Clone, Copy)]
pub struct Derived {
    pub rows: [Option<Lin>; 2],
    pub needs: Option<Lin>,
    pub requires: Option<Lin>,
}

pub struct Translate<'a> {
    pub wrap: bool,
    pub t: &'a Terms,
    pub cases: &'a [(T, bool)],
    pub open: ArrayVec<T, OPEN>,
    pub derived: Vec<Derived>,
    pub used: u32,
}

impl Translate<'_> {
    fn derive(&mut self, x: T, rows: &[Option<Lin>; 2], needs: Option<&Lin>) -> Lin {
        if rows.iter().any(Option::is_some) {
            self.derived.push(Derived { rows: *rows, needs: needs.copied(), requires: None });
        }
        Lin::atom(x)
    }

    fn windowed(&mut self, x: T, la: &Lin, build: impl Fn(&Lin) -> Option<[Option<Lin>; 2]>) -> Lin {
        let shifted = if self.wrap { la.shifted(WRAP) } else { None };
        for l in [Some(*la), shifted].into_iter().flatten() {
            if let Some(rows) = build(&l) {
                self.derive(x, &rows, Some(&l));
            }
        }
        Lin::atom(x)
    }

    fn masked(&mut self, x: T, a: T, m: u64) -> Lin {
        let (k, h) = (m.trailing_zeros(), 64 - m.leading_zeros());
        let span = |n: u32| if n >= 64 { u64::MAX } else { (1u64 << n) - 1 };
        let unit = 1i128 << k;
        let y = if m != 0 && m == span(h) & !span(k) { Lin::atom(x).scale(unit) } else { None };
        let y = y.unwrap_or_else(|| Lin::atom(x));
        self.derive(x, &[Lin::konst(i128::from(m)).minus(&y), None], None);
        let w = self.t.width(a);
        let la = if w < 64 && m >> w == 0 { self.low_form(a) } else { self.linear(a) };
        let Some(la) = la else {
            return y;
        };
        self.windowed(x, &la, |l| Some([l.minus(&y), None]));
        if m == span(h) & !span(k) && m != 0 {
            self.run(&la, &y, (k, h));
        }
        y
    }

    fn low_form(&mut self, a: T) -> Option<Lin> {
        let t = self.t;
        match t.node(a) {
            Node::Const(v) => Some(Lin::konst(i128::from(v))),
            Node::Extract(inner, 0) | Node::Zext(inner) => self.low_form(inner),
            Node::Add(s) => t.kids(s).iter().try_fold(Lin::konst(0), |acc, &y| acc.plus(&self.low_form(y)?)),
            Node::Mul(x, k) | Node::Mul(k, x) if t.konst(k).is_some() => {
                let k = t.konst(k)?;
                let signed = if k >> (t.width(a) - 1) & 1 == 1 && t.width(a) < 64 {
                    i128::from(k) - (1i128 << t.width(a))
                } else {
                    i128::from(k.cast_signed())
                };
                self.low_form(x)?.scale(signed)
            }
            _ => self.linear(a),
        }
    }

    fn virtual_atom(&mut self) -> Lin {
        self.used += 1;
        Lin::atom(T::from_id(u32::MAX - self.used))
    }

    fn run(&mut self, la: &Lin, y: &Lin, (k, h): (u32, u32)) {
        let unit = 1i128 << k;
        let r = if h < 64 {
            let (v, r) = (self.virtual_atom(), self.virtual_atom());
            let top = Lin::konst((1i128 << h) - 1).minus(&r);
            let whole = v.scale(1i128 << h).and_then(|v| v.plus(&r));
            let rows = whole.map_or([None, None], |w| [la.minus(&w), w.minus(la)]);
            self.derived.push(Derived { rows, needs: Some(*la), requires: None });
            self.derived.push(Derived { rows: [top, None], needs: None, requires: None });
            r
        } else {
            *la
        };
        let below = y.shifted(unit - 1).and_then(|w| w.minus(&r));
        self.derived.push(Derived { rows: [r.minus(y), below], needs: Some(*la), requires: None });
    }

    fn quotient(&mut self, x: T, a: T, s: u64) -> Option<Lin> {
        let Some(la) = self.linear(a) else {
            return Some(Lin::atom(x));
        };
        let unit = 1i128 << s;
        let q = Lin::atom(x).scale(unit)?;
        Some(self.windowed(x, &la, |l| Some([l.minus(&q), q.shifted(unit - 1)?.minus(l)])))
    }

    fn low_bits(&mut self, x: T, inner: T, w: u8) -> Option<Lin> {
        let top = (1i128 << w) - 1;
        let y = Lin::atom(x);
        self.derive(x, &[Lin::konst(top).minus(&y), None], None);
        if let Some(li) = self.linear(inner) {
            self.derived.push(Derived {
                rows: [y.minus(&li), li.minus(&y)],
                needs: Some(li),
                requires: Lin::konst(top).minus(&li),
            });
        }
        Some(y)
    }

    fn slice(&mut self, x: T, inner: T, lo: u8, w: u8) -> Lin {
        let y = self.capped(x);
        let Some(la) = self.linear(inner) else {
            return y;
        };
        let unit = 1i128 << lo;
        let Some(q) = y.scale(unit) else {
            return y;
        };
        let rows = [la.minus(&q), q.shifted(unit - 1).and_then(|h| h.minus(&la))];
        let requires = Lin::konst((1i128 << (lo + w)) - 1).minus(&la);
        self.derived.push(Derived { rows, needs: Some(la), requires });
        y
    }

    fn choose(&mut self, x: T, c: T, a: T, b: T) -> Option<Lin> {
        if let Some(&(_, yes)) = self.cases.iter().find(|&&(k, _)| k == c) {
            self.linear(if yes { a } else { b })
        } else {
            if !self.open.contains(&c) {
                let _ = self.open.try_push(c);
            }
            Some(self.capped(x))
        }
    }

    fn and_mask(&mut self, x: T, s: Span) -> Lin {
        let t = self.t;
        let (a, m) = match (t.konst(t.kid(s, 0)), t.konst(t.kid(s, 1))) {
            (Some(m), None) => (t.kid(s, 1), m),
            (None, Some(m)) => (t.kid(s, 0), m),
            _ => return self.capped(x),
        };
        let wide = match t.node(a) {
            Node::Extract(inner, 0) if m >> t.width(a) == 0 => inner,
            _ => a,
        };
        self.masked(x, wide, m)
    }

    fn capped(&mut self, x: T) -> Lin {
        match self.t.width(x) {
            w @ 1..64 => self.derive(x, &[Lin::konst((1i128 << w) - 1).minus(&Lin::atom(x)), None], None),
            _ => Lin::atom(x),
        }
    }

    fn narrow(&mut self, x: T, w: u8) -> Option<Lin> {
        let t = self.t;
        Some(match t.node(x) {
            Node::Const(v) => Lin::konst(i128::from(v)),
            Node::Extract(inner, lo) if t.width(inner) == 64 && w + lo == 64 => {
                self.quotient(x, inner, u64::from(lo))?
            }
            Node::Extract(inner, 0) if t.width(inner) == 64 => self.low_bits(x, inner, w)?,
            Node::Extract(inner, lo) if t.width(inner) == 64 => self.slice(x, inner, lo, w),
            Node::Ite(c, a, b) => self.choose(x, c, a, b)?,
            Node::Bits(Bit::And, s) if s.len() == 2 => self.and_mask(x, s),
            _ => self.capped(x),
        })
    }

    pub fn linear(&mut self, x: T) -> Option<Lin> {
        let t = self.t;
        match t.width(x) {
            64 => {}
            w @ 1..64 => return self.narrow(x, w),
            _ => return None,
        }
        Some(match t.node(x) {
            Node::Const(v) => Lin::konst(i128::from(v.cast_signed())),
            Node::Add(s) => t.kids(s).iter().try_fold(Lin::konst(0), |acc, &y| acc.plus(&self.linear(y)?))?,
            Node::Mul(a, b) => match (t.konst(a), t.konst(b)) {
                (Some(k), None) => self.linear(b)?.scale(i128::from(k.cast_signed()))?,
                (None, Some(k)) => self.linear(a)?.scale(i128::from(k.cast_signed()))?,
                _ => Lin::atom(x),
            },
            Node::Shift(Shift::Shl, a, s) => match t.konst(s) {
                Some(s) if s < 64 => self.linear(a)?.scale(1i128 << s)?,
                _ => Lin::atom(x),
            },
            Node::Shift(Shift::Lshr, a, s) => match t.konst(s) {
                Some(s) if s < 64 => self.quotient(x, a, s)?,
                _ => Lin::atom(x),
            },
            Node::Bits(Bit::And, s) if s.len() == 2 => self.and_mask(x, s),
            Node::Zext(a) => self.linear(a)?,
            Node::Ite(c, a, b) => self.choose(x, c, a, b)?,
            _ => Lin::atom(x),
        })
    }

    pub fn value(&mut self, x: T) -> Option<Lin> {
        match self.t.konst(x) {
            Some(v) if self.t.width(x) == 64 => Some(Lin::konst(i128::from(v))),
            _ => self.linear(x),
        }
    }
}
