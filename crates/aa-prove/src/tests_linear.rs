#[test]
fn a_capped_chunk_divided_by_16_is_at_least_one() {
    use super::linear::{Scratch, entails};
    use super::term::{Cmp, Shift, Terms};
    let mut t = Terms::default();
    let x11 = t.var(64);
    let sixteen = t.c(16, 64);
    let lt = t.cmp(Cmp::Ult, x11, sixteen);
    let pre = t.not(lt);
    let cap = t.c(4095, 64);
    let small = t.cmp(Cmp::Ult, x11, cap);
    let x11c = t.ite(small, x11, cap);
    let four = t.c(4, 64);
    let x12 = t.shift(Shift::Lshr, x11c, four);
    let one = t.c(1, 64);
    let below = t.cmp(Cmp::Ult, x12, one);
    let goal = t.not(below);
    let direct = t.shift(Shift::Lshr, x11, four);
    let below2 = t.cmp(Cmp::Ult, direct, one);
    let goal2 = t.not(below2);
    let mut s = Scratch::default();
    assert!(entails(&t, &mut s, pre, goal) && entails(&t, &mut s, pre, goal2));
}

#[test]
fn a_countdown_that_continues_stays_positive() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let x = t.var(64);
    let one = t.c(1, 64);
    let lt = t.cmp(Cmp::Ult, x, one);
    let above = t.not(lt);
    let z = t.eq(x, one);
    let nz = t.not(z);
    let pre = t.bits(Bit::And, above, nz);
    let dec = t.sub(x, one);
    let lt2 = t.cmp(Cmp::Ult, dec, one);
    let goal = t.not(lt2);
    let mut s = Scratch::default();
    assert!(entails(&t, &mut s, pre, goal));
}

#[test]
fn a_pointer_and_its_countdown_keep_their_sum() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let ule = |t: &mut Terms, a, b| {
        let g = t.cmp(Cmp::Ult, b, a);
        t.not(g)
    };
    let (x0, x9, x11, x12, x13, len) = (t.var(64), t.var(64), t.var(64), t.var(64), t.var(64), t.var(64));
    let (one, c255, lo, hi, lim) = (t.c(1, 64), t.c(255, 64), t.c(1 << 32, 64), t.c(1 << 44, 64), t.c(1 << 40, 64));
    let c4095 = t.c(4095, 64);
    let s12 = t.shl_c(x12, 4);
    let lhs = t.add(x13, s12);
    let rhs = t.add_n(&[x0, x9, x11]);
    let done = t.add(x9, x11);
    let facts = [
        ule(&mut t, one, x12),
        ule(&mut t, x12, c255),
        ule(&mut t, lo, x0),
        ule(&mut t, x0, hi),
        ule(&mut t, len, lim),
        ule(&mut t, done, len),
        ule(&mut t, x9, len),
        ule(&mut t, x11, c4095),
        ule(&mut t, lhs, rhs),
        ule(&mut t, x13, rhs),
    ];
    let z = t.eq(x12, one);
    let nz = t.not(z);
    let pre = facts.into_iter().fold(nz, |a, f| t.bits(Bit::And, a, f));
    let sixteen = t.c(16, 64);
    let x13n = t.add(x13, sixteen);
    let x12n = t.sub(x12, one);
    let s12n = t.shl_c(x12n, 4);
    let lhsn = t.add(x13n, s12n);
    let goal = ule(&mut t, lhsn, rhs);
    let mut s = Scratch::default();
    assert!(entails(&t, &mut s, pre, goal));
}

#[test]
fn an_aligned_countdown_steps_by_whole_blocks() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let x = t.var(64);
    let q = t.lshr_c(x, 5);
    let back = t.shl_c(q, 5);
    let aligned = t.eq(back, x);
    let c32 = t.c(32, 64);
    let lt = t.cmp(Cmp::Ult, x, c32);
    let above = t.not(lt);
    let z = t.eq(x, c32);
    let nz = t.not(z);
    let pre = [aligned, above, nz].into_iter().fold(t.c(1, 1), |a, f| t.bits(Bit::And, a, f));
    let dec = t.sub(x, c32);
    let lt2 = t.cmp(Cmp::Ult, dec, c32);
    let goal = t.not(lt2);
    let mut s = Scratch::default();
    assert!(entails(&t, &mut s, pre, goal));
}

#[test]
fn an_aligned_count_down_by_four_stays_at_least_four() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let r9 = t.var(64);
    let four = t.c(4, 64);
    let q = t.lshr_c(r9, 2);
    let back = t.shl_c(q, 2);
    let aligned = t.eq(r9, back);
    let lt = t.cmp(Cmp::Ult, r9, four);
    let above = t.not(lt);
    let minus4 = t.c(4u64.wrapping_neg(), 64);
    let next = t.add(r9, minus4);
    let zero = t.c(0, 64);
    let z = t.eq(next, zero);
    let nz = t.not(z);
    let pre = [aligned, above, nz].into_iter().fold(t.c(1, 1), |a, f| t.bits(Bit::And, a, f));
    let lt2 = t.cmp(Cmp::Ult, next, four);
    let goal = t.not(lt2);
    let mut s = Scratch::default();
    assert!(entails(&t, &mut s, pre, goal), "{} => {}", t.show(pre, 6), t.show(goal, 6));
}

#[test]
fn stepping_down_by_a_multiple_keeps_alignment() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, Terms};
    let mut t = Terms::default();
    let aligned = |t: &mut Terms, x| {
        let q = t.lshr_c(x, 2);
        let back = t.shl_c(q, 2);
        t.eq(x, back)
    };
    let r9 = t.var(64);
    let four = t.c(4, 64);
    let a = aligned(&mut t, r9);
    let lt = t.cmp(Cmp::Ult, r9, four);
    let above = t.not(lt);
    let pre = t.bits(Bit::And, a, above);
    let minus4 = t.c(4u64.wrapping_neg(), 64);
    let next = t.add(r9, minus4);
    let goal = aligned(&mut t, next);
    let mut s = Scratch::default();
    assert!(entails(&t, &mut s, pre, goal), "{} => {}", t.show(pre, 6), t.show(goal, 6));
}

#[test]
fn a_capped_block_count_masked_to_fours_is_at_least_four() {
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
    let m = t.c(0xfc, 32);
    let masked = t.bits(Bit::And, low, m);
    let r9 = t.zext(masked, 64);
    let facts = [ule(&mut t, rcx, rsi), ule(&mut t, rsi, lim), ule(&mut t, three, r10)];
    let gt = t.cmp(Cmp::Ult, c31, left);
    let pre = facts.into_iter().fold(gt, |a, f| t.bits(Bit::And, a, f));
    let four = t.c(4, 64);
    let goal = ule(&mut t, four, r9);
    let mut s = Scratch::wrapping(true);
    assert!(entails(&t, &mut s, pre, goal), "{} => {}", t.show(pre, 7), t.show(goal, 7));
}

#[test]
fn a_wrapping_sum_entails_itself() {
    use super::linear::{Scratch, entails};
    use super::term::{Cmp, Terms};
    let mut t = Terms::default();
    let (x, y) = (t.var(64), t.var(64));
    let one = t.c(1, 64);
    let next = t.add(x, one);
    let above = t.cmp(Cmp::Ult, y, next);
    let fact = t.not(above);
    assert!([false, true].into_iter().all(|wrap| entails(&t, &mut Scratch::wrapping(wrap), fact, fact)));
}

#[test]
fn a_pointer_pair_step_keeps_its_bound() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Cmp, T, Terms};
    let mut t = Terms::default();
    let (rax, rdi, rbx, r10, r11) = (t.var(64), t.var(64), t.var(64), t.var(64), t.var(64));
    let ule = |t: &mut Terms, a: T, b: T| {
        let above = t.cmp(Cmp::Ult, b, a);
        t.not(above)
    };
    let end = t.add(rax, rdi);
    let block = t.shl_c(r11, 5);
    let reach = t.add(rbx, block);
    let (two, cap, base) = (t.c(2, 64), t.c(1 << 40, 64), t.c(1 << 47, 64));
    let facts = [
        (reach, end),
        (rbx, end),
        (block, end),
        (rbx, r10),
        (r10, rbx),
        (two, r11),
        (r11, rdi),
        (rdi, cap),
        (rax, base),
        (rbx, base),
    ];
    let one = t.c(1, 1);
    let pre = facts.iter().fold(one, |acc, &(a, b)| {
        let f = ule(&mut t, a, b);
        t.bits(Bit::And, acc, f)
    });
    let (sixty_four, minus_two) = (t.c(64, 64), t.c(u64::MAX - 1, 64));
    let next = t.add(sixty_four, r10);
    let left = t.add(minus_two, r11);
    let shifted = t.shl_c(left, 5);
    let after = t.add(next, shifted);
    let goals = [ule(&mut t, after, end), ule(&mut t, next, end), ule(&mut t, shifted, end)];
    let mut s = Scratch::wrapping(true);
    assert!(goals.into_iter().all(|g| entails(&t, &mut s, pre, g)));
}

#[test]
fn a_nonzero_masked_length_picks_the_buffer_pointer() {
    use super::linear::{Scratch, entails};
    use super::term::{Bit, Terms};
    let mut t = Terms::default();
    let (len, ptr) = (t.var(64), t.var(64));
    let (zero, one) = (t.c(0, 64), t.c(1, 64));
    let mask = t.c(0x7fff_ffff_ffff_ffe0, 64);
    let blocks = t.bits(Bit::And, len, mask);
    let none = t.eq(blocks, zero);
    let pre = t.not(none);
    let empty = t.eq(len, zero);
    let base = t.ite(empty, one, ptr);
    let picked = t.eq(base, ptr);
    let nonzero = t.not(empty);
    let mut s = Scratch::wrapping(true);
    assert!(entails(&t, &mut s, pre, picked) && entails(&t, &mut s, pre, nonzero));
}

#[test]
fn simplex_refutes_only_infeasible_rows() {
    use super::lin::Lin;
    use super::simplex::refuted;
    use super::term::Terms;
    let mut t = Terms::default();
    let (x, y) = (Lin::atom(t.var(64)), Lin::atom(t.var(64)));
    let bounded = |l: &Lin, k: i128| Lin::konst(k).minus(l);
    let sum = x.plus(&y).and_then(|s| s.shifted(-10));
    let rows = [bounded(&x, 4), bounded(&y, 5), sum];
    let rows: Vec<Lin> = rows.into_iter().flatten().collect();
    assert!(refuted(&rows));
    let loose = [bounded(&x, 6), bounded(&y, 5), x.plus(&y).and_then(|s| s.shifted(-10))];
    let loose: Vec<Lin> = loose.into_iter().flatten().collect();
    assert!(!refuted(&loose));
}
