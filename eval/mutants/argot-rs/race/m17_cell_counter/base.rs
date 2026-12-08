use argot_std::prelude::*;

fn valid(isbn: &String) -> bool {
    let digits: Vec<u32> = isbn.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() != 13 {
        return false;
    }
    let mut sum = 0;
    for (i, d) in digits.iter().enumerate() {
        sum += if i % 2 == 0 { *d } else { *d * 3 };
    }
    sum % 10 == 0
}

fn rejected(isbns: &[String]) -> u32 {
    let ok = par_map(isbns, |s| valid(s));
    let mut bad = 0u32;
    for v in ok.iter() {
        if !*v {
            bad += 1;
        }
    }
    bad
}

fn main() {
    let root = root();
    let isbns: Vec<String> = ["978-0-306-40615-7", "978-0-306-40615-8", "12345"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    root.console.println(&format!("rejected {}", rejected(&isbns)));
}
