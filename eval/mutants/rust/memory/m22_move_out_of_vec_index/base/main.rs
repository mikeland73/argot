fn initials(names: &[String]) -> String {
    names
        .iter()
        .filter_map(|n| n.chars().next())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn main() {
    let names = vec![
        String::from("ada"),
        String::from("barbara"),
        String::from("edsger"),
    ];
    let leader = names[0].clone();
    let mut banner = leader;
    banner.push_str(" leads");
    println!("{}", banner);
    println!("team initials {}", initials(&names));
    println!("team size {}", names.len());
}
