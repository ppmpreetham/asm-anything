use aa_core::Lang;
use tree_sitter::Node;

use super::tree::descendants;

#[derive(Debug, Clone, Copy)]
pub struct Function<'a> {
    pub name: &'a str,
    node: Node<'a>,
    text: &'a str,
    lang: Lang,
}

#[derive(Debug, Clone, Copy)]
pub struct RawParam<'a> {
    pub name: &'a str,
    pub ty: &'a str,
}

impl<'a> Function<'a> {
    pub fn new(node: Node<'a>, text: &'a str, lang: Lang) -> Option<Self> {
        let name_node = match lang {
            Lang::C | Lang::Cpp => declarator(node)?.child_by_field_name("declarator")?,
            Lang::Rust | Lang::Go => node.child_by_field_name("name")?,
        };
        Some(Self { name: &text[name_node.byte_range()], node, text, lang })
    }

    fn text_of(&self, n: Node<'_>) -> &'a str {
        &self.text[n.byte_range()]
    }

    pub fn text(&self) -> &'a str {
        self.text_of(self.node)
    }

    pub const fn source(&self) -> &'a str {
        self.text
    }

    pub const fn lang(&self) -> Lang {
        self.lang
    }

    pub fn body_text(&self) -> &'a str {
        self.body().map_or("", |b| self.text_of(b))
    }

    pub fn start(&self) -> usize {
        self.node.start_byte()
    }

    pub fn line(&self) -> usize {
        self.node.start_position().row + 1
    }

    pub fn body(&self) -> Option<Node<'a>> {
        self.node.child_by_field_name("body")
    }

    pub fn returns(&self) -> Option<&'a str> {
        let field = match self.lang {
            Lang::C | Lang::Cpp => "type",
            Lang::Rust => "return_type",
            Lang::Go => "result",
        };
        self.node.child_by_field_name(field).map(|n| self.text_of(n)).filter(|t| *t != "void")
    }

    pub fn params(&self) -> Vec<RawParam<'a>> {
        let list = match self.lang {
            Lang::C | Lang::Cpp => declarator(self.node).and_then(|d| d.child_by_field_name("parameters")),
            Lang::Rust | Lang::Go => self.node.child_by_field_name("parameters"),
        };
        let Some(list) = list else { return Vec::new() };
        let mut cursor = list.walk();
        list.named_children(&mut cursor).flat_map(|p| self.param(p)).collect()
    }

    fn param(&self, p: Node<'a>) -> Vec<RawParam<'a>> {
        match self.lang {
            Lang::C | Lang::Cpp => {
                let Some(name) = p.child_by_field_name("declarator").and_then(innermost_identifier) else {
                    return Vec::new();
                };
                let full = self.text_of(p);
                let cut = name.start_byte() - p.start_byte();
                vec![RawParam { name: self.text_of(name), ty: full[..cut].trim() }]
            }
            Lang::Rust => p
                .child_by_field_name("pattern")
                .zip(p.child_by_field_name("type"))
                .map(|(n, t)| RawParam { name: self.text_of(n).trim_start_matches("mut ").trim(), ty: self.text_of(t) })
                .into_iter()
                .collect(),
            Lang::Go => {
                let ty = p.child_by_field_name("type").map_or("", |t| self.text_of(t));
                let mut cursor = p.walk();
                p.children_by_field_name("name", &mut cursor).map(|n| RawParam { name: self.text_of(n), ty }).collect()
            }
        }
    }

    pub fn loops(&self) -> impl Iterator<Item = Node<'a>> {
        let lang = self.lang;
        descendants(self.node).filter(move |n| {
            matches!(
                (lang, n.kind()),
                (Lang::C | Lang::Cpp | Lang::Go, "for_statement")
                    | (Lang::C | Lang::Cpp, "while_statement" | "do_statement")
                    | (Lang::Cpp, "for_range_loop")
                    | (Lang::Rust, "for_expression" | "while_expression" | "loop_expression")
            )
        })
    }

    pub fn calls_in(&self, scope: Node<'a>) -> impl Iterator<Item = &'a str> {
        descendants(scope)
            .filter(|n| matches!(n.kind(), "call_expression" | "macro_invocation"))
            .filter_map(|n| n.child_by_field_name("function").or_else(|| n.child_by_field_name("macro")))
            .map(|n| self.text_of(n))
    }
}

fn declarator(node: Node<'_>) -> Option<Node<'_>> {
    descendants(node.child_by_field_name("declarator")?).find(|n| n.kind() == "function_declarator")
}

fn innermost_identifier(node: Node<'_>) -> Option<Node<'_>> {
    descendants(node).filter(|n| n.kind() == "identifier").last()
}
