#[test]
fn a_middle_mask_of_a_small_value_is_exact() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let ule = |t: &mut Terms, a, b| {
        let g = t.cmp(Cmp::Ult, b, a);
        t.not(g)
    };
    let x = t.var(64);
    let (four, cap, m) = (t.c(4, 64), t.c(255, 64), t.c(0xfc, 64));
    let lo = ule(&mut t, four, x);
    let hi = ule(&mut t, x, cap);
    let pre = t.bits(Bit::And, lo, hi);
    let y = t.bits(Bit::And, x, m);
    let goal = ule(&mut t, four, y);
    let mut s = Scratch::default();
    assert!(entails(&t, &mut s, pre, goal), "{}", t.show(y, 4));
}

#[test]
fn a_middle_mask_is_bounded_by_its_operand_and_mask() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let ule = |t: &mut Terms, a, b| {
        let g = t.cmp(Cmp::Ult, b, a);
        t.not(g)
    };
    let x = t.var(64);
    let (four, cap, m, c0) = (t.c(4, 64), t.c(255, 64), t.c(0xfc, 64), t.c(0, 64));
    let lo = ule(&mut t, four, x);
    let hi = ule(&mut t, x, cap);
    let pre = t.bits(Bit::And, lo, hi);
    let y = t.bits(Bit::And, x, m);
    let goals = [ule(&mut t, y, m), ule(&mut t, y, x), ule(&mut t, c0, y), ule(&mut t, four, y)];
    for g in goals {
        let mut s = Scratch::default();
        assert!(entails(&t, &mut s, pre, g), "{}", t.show(g, 4));
    }
}

#[test]
fn integer_elimination_refutes_a_gap_between_multiples() {
    use super::lin::{Lin, Work, refutes};
    use super::term::T;
    let (x, a, r, v) =
        (Lin::atom(T::from_id(0)), Lin::atom(T::from_id(9)), Lin::atom(T::from_id(100)), Lin::atom(T::from_id(101)));
    let k = Lin::konst;
    let whole = r.plus(&v.scale(256).unwrap()).unwrap();
    let rows = [
        x.shifted(-4).unwrap(),
        k(255).minus(&x).unwrap(),
        k(252).minus(&a.scale(4).unwrap()).unwrap(),
        x.minus(&a.scale(4).unwrap()).unwrap(),
        x.minus(&whole).unwrap(),
        whole.minus(&x).unwrap(),
        k(255).minus(&r).unwrap(),
        r.minus(&a.scale(4).unwrap()).unwrap(),
        a.scale(4).unwrap().shifted(3).unwrap().minus(&r).unwrap(),
        a,
        r,
        v,
        x,
    ];
    let negated = a.scale(-4).unwrap().shifted(3).unwrap();
    let mut w = Work::default();
    w.refuel();
    assert!(refutes(&rows, &negated, &mut w, &[]));
}

#[test]
fn split_block_counts_stay_inside_the_chunk() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let ule = |t: &mut Terms, a, b| {
        let g = t.cmp(Cmp::Ult, b, a);
        t.not(g)
    };
    let (rsi, rcx) = (t.var(64), t.var(64));
    let lim = t.c(1 << 40, 64);
    let c31 = t.c(31, 64);
    let left = t.sub(rsi, rcx);
    let blocks = t.lshr_c(left, 5);
    let cap = t.c(255, 64);
    let under = t.cmp(Cmp::Ult, blocks, cap);
    let r9p = t.ite(under, blocks, cap);
    let one = t.c(1, 64);
    let r10 = t.sub(r9p, one);
    let three = t.c(3, 64);
    let low = t.extract(r9p, 0, 32);
    let (m3, m252) = (t.c(3, 32), t.c(252, 32));
    let (a8, a9) = (t.bits(Bit::And, low, m3), t.bits(Bit::And, low, m252));
    let (r8, r9) = (t.zext(a8, 64), t.zext(a9, 64));
    let q = t.lshr_c(rcx, 5);
    let back = t.shl_c(q, 5);
    let aligned = t.eq(rcx, back);
    let other = t.var(64);
    let wide = t.add(rsi, other);
    let noise = ule(&mut t, rcx, wide);
    let rdi = t.var(64);
    let (o5, o8) = (t.shl_c(other, 5), t.shl_c(other, 8));
    let extra = [
        ule(&mut t, o5, rsi),
        ule(&mut t, other, rsi),
        ule(&mut t, o8, rdi),
        ule(&mut t, other, rdi),
        ule(&mut t, rcx, rdi),
    ];
    let base = [ule(&mut t, rcx, rsi), ule(&mut t, rsi, lim), ule(&mut t, three, r10), aligned, noise];
    let gt = t.cmp(Cmp::Ult, c31, left);
    let facts = base.into_iter().chain(extra);
    let pre = facts.into_iter().fold(gt, |a, f| t.bits(Bit::And, a, f));
    let (s8, s9) = (t.shl_c(r8, 5), t.shl_c(r9, 5));
    let end = t.add_n(&[rcx, s8, s9]);
    let total = ule(&mut t, end, rsi);
    let leads = [ule(&mut t, s8, rsi), ule(&mut t, s9, rsi), ule(&mut t, rcx, rsi)];
    let goal = leads.into_iter().fold(total, |a, f| t.bits(Bit::And, a, f));
    let mut s = Scratch::wrapping(true);
    assert!(entails(&t, &mut s, pre, goal), "{}", t.show(goal, 6));
}
