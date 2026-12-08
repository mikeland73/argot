struct Node {
    label: char,
    weight: u32,
}

fn rebalance(heavy: &mut Node, light: Option<&mut Node>) -> u32 {
    match light {
        Some(l) => {
            let moved = (heavy.weight - l.weight) / 2;
            heavy.weight -= moved;
            l.weight += moved;
            moved
        }
        None => 0,
    }
}

fn main() {
    let mut a = Node { label: 'a', weight: 90 };
    let mut b = Node { label: 'b', weight: 10 };
    let moved = rebalance(&mut a, Some(&mut b));
    println!("moved {}", moved);
    let none = rebalance(&mut a, None);
    println!("moved {}", none);
    let again = rebalance(&mut b, Some(&mut a));
    println!("moved {}", again);
    for n in [&a, &b] {
        println!("{} {}", n.label, n.weight);
    }
}
