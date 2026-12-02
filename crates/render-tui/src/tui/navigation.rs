use spec_viewer_protocol::DocNode;

pub(super) fn children(node: &DocNode) -> &[DocNode] {
    node.children.as_deref().unwrap_or_default()
}

pub(super) fn family_root(node: &DocNode) -> bool {
    node.path.is_some() && !children(node).is_empty()
}

pub(super) fn find<'a>(nodes: &'a [DocNode], path: &str) -> Option<&'a DocNode> {
    for node in nodes {
        if node.path.as_deref() == Some(path) {
            return Some(node);
        }
        if let Some(found) = find(children(node), path) {
            return Some(found);
        }
    }
    None
}

pub(super) fn contains(node: &DocNode, path: &str) -> bool {
    node.path.as_deref() == Some(path) || children(node).iter().any(|child| contains(child, path))
}

/// An umbrella's leaves, with their companions, are reached through the umbrella.
fn umbrella_leaf(parent: &DocNode, child: &DocNode) -> bool {
    parent.kind == "umbrella" && child.kind != "umbrella" && !child.companion
}

fn listed(node: &DocNode) -> Vec<DocNode> {
    children(node).iter().filter(|child| !umbrella_leaf(node, child)).cloned().collect()
}

fn touches(node: &DocNode, changed: &[String]) -> bool {
    node.path.as_ref().is_some_and(|path| changed.contains(path)) || children(node).iter().any(|child| touches(child, changed))
}

/// The nearest family containing `path`, owner first.
pub(super) fn family(nodes: &[DocNode], path: &str) -> Option<Vec<DocNode>> {
    fn members(nodes: &[DocNode], result: &mut Vec<DocNode>) {
        for node in nodes {
            if node.path.is_some() {
                result.push(node.clone());
            }
            if !family_root(node) {
                members(children(node), result);
            }
        }
    }
    for node in nodes {
        if let Some(nested) = family(children(node), path) {
            return Some(nested);
        }
        if family_root(node) && contains(node, path) {
            let mut result = vec![node.clone()];
            members(children(node), &mut result);
            return Some(result);
        }
    }
    None
}

#[derive(Clone, Debug)]
pub struct Row {
    pub node: DocNode,
    pub current: bool,
}

/// Every listed document, or under `Diff` the changed ones and the umbrellas of changed leaves.
pub(super) fn rows(nodes: &[DocNode], active: Option<&str>, changed: Option<&[String]>) -> Vec<Row> {
    fn collect(nodes: &[DocNode], active: Option<&str>, changed: &[String], result: &mut Vec<Row>) {
        for node in nodes {
            let matches = node.path.as_ref().is_some_and(|path| {
                changed.contains(path)
                    || children(node)
                        .iter()
                        .any(|child| umbrella_leaf(node, child) && touches(child, changed))
            });
            if matches {
                result.push(Row {
                    node: node.clone(),
                    current: active.is_some_and(|active| node.path.as_deref() == Some(active)),
                });
            }
            let descendants: Vec<_> = listed(node)
                .into_iter()
                .filter(|child| !(node.path.is_some() && child.companion))
                .collect();
            collect(&descendants, active, changed, result);
        }
    }
    let Some(changed) = changed else {
        return nodes
            .iter()
            .map(|node| Row {
                node: node.clone(),
                current: active.is_some_and(|active| contains(node, active)),
            })
            .collect();
    };
    let mut result = Vec::new();
    collect(nodes, active, changed, &mut result);
    result
}
