use tree_sitter::Node;

pub fn parses<'a>(root: Node<'a>, errors: &mut Vec<(Node<'a>, String)>) -> bool {
    if root.is_error() || root.is_missing() {
        // TODO: nicer messages
        errors.push((root, root.to_string()));
        return false;
    }
    let mut p = true;
    let cursor = &mut root.walk();
    for child in root.children(cursor) {
        p = parses(child, errors) && p;
    }
    return p;
}