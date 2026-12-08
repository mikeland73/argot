// Measures and flattens a small binary tree.
use argot_std::prelude::*;

enum Tree {
    Leaf,
    Node(Box<Tree>, i32, Box<Tree>),
}

fn depth(t: &Tree) -> u32 {
    match t {
        Tree::Leaf => 0,
        Tree::Node(l, _, r) => {
            let (a, b) = (depth(l), depth(r));
            1 + if a > b { a } else { b }
        }
    }
}

fn flatten(t: Tree, out: &mut Vec<i32>) {
    if let Tree::Node(l, v, r) = t {
        flatten(*l, out);
        out.push(v);
        flatten(*r, out);
    }
}

fn leaf(v: i32) -> Tree {
    Tree::Node(Box::new(Tree::Leaf), v, Box::new(Tree::Leaf))
}

fn main() {
    let root = root();
    let tree = Tree::Node(Box::new(leaf(1)), 2, Box::new(Tree::Node(Box::new(leaf(3)), 4, Box::new(Tree::Leaf))));
    let mut out: Vec<i32> = Vec::new();
    flatten(tree, &mut out);
    let d = depth(&tree);
    root.console.println(&format!("depth {}", d));
    let shown: Vec<String> = out.iter().map(|x| x.to_string()).collect();
    root.console.println(&shown.join(" "));
}
