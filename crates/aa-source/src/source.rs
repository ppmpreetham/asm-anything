use std::collections::BTreeSet;
use std::path::Path;

use aa_core::Lang;
use miette::{IntoDiagnostic, Result, miette};
use tree_sitter::{Language, Node, Parser, Tree};

use super::function::Function;
use super::tree::descendants;

#[derive(Debug)]
pub struct Source {
    pub lang: Lang,
    text: String,
    tree: Tree,
}

pub fn lang_of(path: &Path) -> Option<Lang> {
    match path.extension()?.to_str()? {
        "c" => Some(Lang::C),
        "cc" | "cpp" | "cxx" | "hpp" | "hh" => Some(Lang::Cpp),
        "rs" => Some(Lang::Rust),
        "go" => Some(Lang::Go),
        _ => None,
    }
}

fn language(lang: Lang) -> Language {
    match lang {
        Lang::C => tree_sitter_c::LANGUAGE.into(),
        Lang::Cpp => tree_sitter_cpp::LANGUAGE.into(),
        Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
        Lang::Go => tree_sitter_go::LANGUAGE.into(),
    }
}

impl Source {
    pub fn parse(lang: Lang, text: String) -> Result<Self> {
        let mut parser = Parser::new();
        parser.set_language(&language(lang)).into_diagnostic()?;
        let tree = parser.parse(&text, None).ok_or_else(|| miette!("tree-sitter could not parse"))?;
        Ok(Self { lang, text, tree })
    }

    pub fn read(path: &Path) -> Result<Self> {
        let lang = lang_of(path).ok_or_else(|| miette!("{} is not C, C++, Rust or Go", path.display()))?;
        Self::parse(lang, std::fs::read_to_string(path).into_diagnostic()?)
    }

    pub fn root(&self) -> Node<'_> {
        self.tree.root_node()
    }

    pub fn functions(&self) -> impl Iterator<Item = Function<'_>> {
        let kind = match self.lang {
            Lang::C | Lang::Cpp => "function_definition",
            Lang::Rust => "function_item",
            Lang::Go => "function_declaration",
        };
        descendants(self.root())
            .filter(move |n| n.kind() == kind)
            .filter_map(|n| Function::new(n, &self.text, self.lang))
    }

    pub fn function(&self, name: &str) -> Result<Function<'_>> {
        self.functions().find(|f| f.name == name).ok_or_else(|| miette!("no function `{name}` in this file"))
    }

    pub fn rust_items(&self, function: &str) -> String {
        let mut cursor = self.root().walk();
        let items: Vec<(&str, &str)> = self
            .root()
            .named_children(&mut cursor)
            .filter(|n| ITEM_KINDS.contains(&n.kind()))
            .filter_map(|n| {
                n.child_by_field_name("name").map(|name| (&self.text[name.byte_range()], &self.text[n.byte_range()]))
            })
            .collect();
        let mut keep: BTreeSet<usize> = items.iter().position(|(n, _)| *n == function).into_iter().collect();
        loop {
            let grown: BTreeSet<usize> = items
                .iter()
                .enumerate()
                .filter(|(i, (name, _))| !keep.contains(i) && keep.iter().any(|&k| mentions(items[k].1, name)))
                .map(|(i, _)| i)
                .collect();
            if grown.is_empty() {
                break;
            }
            keep.extend(grown);
        }
        let mut cursor = self.root().walk();
        let uses = self
            .root()
            .named_children(&mut cursor)
            .filter(|n| n.kind() == "use_declaration")
            .map(|n| &self.text[n.byte_range()])
            .filter(|u| u.starts_with("use std") || u.starts_with("use core"));
        uses.chain(keep.iter().map(|&i| items[i].1)).collect::<Vec<_>>().join("\n\n")
    }

    pub fn go_package(&self) -> Option<&str> {
        descendants(self.root()).find(|n| n.kind() == "package_identifier").map(|n| &self.text[n.byte_range()])
    }
}

pub fn fingerprint(text: &str) -> String {
    let hash = text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{hash:016x}")
}

const ITEM_KINDS: &[&str] = &["function_item", "const_item", "static_item", "struct_item", "enum_item", "type_item"];

fn mentions(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        let after = text[at + name.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        before && after
    })
}
