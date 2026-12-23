use arrayvec::ArrayVec;

use super::lin::Lin;
use super::term::{Bit, Cmp, Node, T, Terms};
use super::translate::Translate;

const LITERALS: usize = 512;
const ATOMS: usize = 256;

pub type Literals = ArrayVec<Literal, LITERALS>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Literal {
    Le(T, T),
    Lt(T, T),
    Eq(T, T),
    Ne(T, T),
}

fn at_most(t: &Terms, xs: &[T]) -> Option<(T, T)> {
    let [p, q] = xs else {
        return None;
    };
    match (t.node(*p), t.node(*q)) {
        (Node::Cmp(Cmp::Ult, a, b), Node::Cmp(Cmp::Eq, c, d))
        | (Node::Cmp(Cmp::Eq, c, d), Node::Cmp(Cmp::Ult, a, b))
            if (a, b) == (c, d) || (a, b) == (d, c) =>
        {
            Some((a, b))
        }
        _ => None,
    }
}

pub fn literals(t: &Terms, root: T, positive: bool, out: &mut Literals) -> bool {
    let mut stack: ArrayVec<(&[T], bool), ATOMS> = ArrayVec::new();
    stack.push((std::slice::from_ref(&root), positive));
    let mut complete = true;
    while let Some((xs, pos)) = stack.pop() {
        let Some((&first, rest)) = xs.split_first() else {
            continue;
        };
        if !rest.is_empty() {
            stack.push((rest, pos));
        }
        let (mut x, mut pos) = (first, pos);
        while let Node::Not(y) = t.node(x) {
            (x, pos) = (y, !pos);
        }
        let literal = match (t.node(x), pos) {
            (Node::Bits(Bit::And, s), true) | (Node::Bits(Bit::Or, s), false) => {
                complete &= stack.try_push((t.kids(s), pos)).is_ok();
                None
            }
            (Node::Bits(Bit::Or, s), true) => {
                let found = at_most(t, t.kids(s)).map(|(a, b)| Literal::Le(a, b));
                complete &= found.is_some();
                found
            }
            (Node::Bits(Bit::And, s), false) => {
                let flipped: ArrayVec<T, 2> = t
                    .kids(s)
                    .iter()
                    .filter_map(|&k| if let Node::Not(y) = t.node(k) { Some(y) } else { None })
                    .take(2)
                    .collect();
                let found = (s.len() == 2 && flipped.len() == 2).then(|| at_most(t, &flipped)).flatten();
                let found = found.map(|(a, b)| Literal::Le(a, b));
                complete &= found.is_some();
                found
            }
            (Node::Cmp(Cmp::Ult, a, b), true) => Some(Literal::Lt(a, b)),
            (Node::Cmp(Cmp::Ult, a, b), false) => Some(Literal::Le(b, a)),
            (Node::Cmp(Cmp::Eq, a, b), true) => Some(Literal::Eq(a, b)),
            (Node::Cmp(Cmp::Eq, a, b), false) => Some(Literal::Ne(a, b)),
            (Node::Const(v), p) if (v == 1) == p => None,
            _ => {
                complete = false;
                None
            }
        };
        complete &= literal.is_none_or(|l| out.contains(&l) || out.try_push(l).is_ok());
    }
    complete
}

#[derive(Debug, Clone, Copy)]
pub struct Side {
    pub l: Literal,
    pub a: Lin,
    pub b: Lin,
}

impl Side {
    pub fn rows(&self) -> [Option<Lin>; 2] {
        let (a, b) = (&self.a, &self.b);
        match self.l {
            Literal::Le(..) => [b.minus(a), None],
            Literal::Lt(..) => [b.minus(a).and_then(|r| r.shifted(-1)), None],
            Literal::Eq(..) => [b.minus(a), a.minus(b)],
            Literal::Ne(..) => [None, None],
        }
    }
}

pub fn side(tr: &mut Translate<'_>, l: Literal) -> Option<Side> {
    let (Literal::Le(a, b) | Literal::Lt(a, b) | Literal::Eq(a, b) | Literal::Ne(a, b)) = l;
    Some(Side { l, a: tr.value(a)?, b: tr.value(b)? })
}
