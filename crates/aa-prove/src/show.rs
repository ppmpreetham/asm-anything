use std::fmt::Write;

use super::term::{Node, T, Terms};

impl Terms {
    fn write(&self, out: &mut String, t: T, depth: usize) {
        let w = self.width(t);
        let node = self.node(t);
        let _ = match node {
            _ if depth == 0 => write!(out, "#{}", t.id()),
            Node::Const(v) => write!(out, "{v:#x}:{w}"),
            Node::Var(id) => write!(out, "v{id}:{w}"),
            Node::Add(_) => write!(out, "add{w}("),
            Node::Bits(op, _) => write!(out, "{op:?}{w}("),
            Node::Float(op, _) => write!(out, "f{op:?}{w}("),
            Node::Mul(..) => write!(out, "mul{w}("),
            Node::Not(_) => write!(out, "not{w}("),
            Node::Shift(op, ..) => write!(out, "{op:?}{w}("),
            Node::Extract(_, lo) => write!(out, "ext[{lo}+{w}]("),
            Node::Concat(..) => write!(out, "cat("),
            Node::Zext(_) => write!(out, "zext{w}("),
            Node::Sext(_) => write!(out, "sext{w}("),
            Node::Ite(..) => write!(out, "ite("),
            Node::Cmp(op, ..) => write!(out, "{op:?}("),
        };
        if depth == 0 || matches!(node, Node::Const(_) | Node::Var(_)) {
            return;
        }
        self.children(t).enumerate().for_each(|(i, x)| {
            out.push_str(if i == 0 { "" } else { ", " });
            self.write(out, x, depth - 1);
        });
        out.push(')');
    }

    pub fn show(&self, t: T, depth: usize) -> String {
        let mut out = String::new();
        self.write(&mut out, t, depth);
        out
    }
}
