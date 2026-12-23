use tree_sitter::Node;

pub fn descendants(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = vec![root];
    std::iter::from_fn(move || {
        let node = stack.pop()?;
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor).collect::<Vec<_>>().into_iter().rev());
        Some(node)
    })
}
