use argot_std::prelude::*;

struct Offer {
    vendor: String,
    price: u64,
    shipping: u64,
}

fn landed(o: &Offer) -> u64 {
    o.price + o.shipping
}

fn cheapest(offers: &[Offer]) -> Option<(u64, String)> {
    let mut best: Option<(u64, String)> = None;
    let costs = par_map(offers, |o| { if best.is_none() { best = Some((landed(o), o.vendor.clone())); } landed(o) });
    for (c, o) in costs.iter().zip(offers.iter()) {
        if best.as_ref().map(|b| *c < b.0).unwrap_or(true) {
            best = Some((*c, o.vendor.clone()));
        }
    }
    best
}

fn main() {
    let root = root();
    let offers = vec![
        Offer { vendor: "acme".to_string(), price: 900, shipping: 150 },
        Offer { vendor: "bolt".to_string(), price: 980, shipping: 0 },
        Offer { vendor: "cog".to_string(), price: 700, shipping: 400 },
    ];
    match cheapest(&offers) {
        Some((c, v)) => root.console.println(&format!("{} at {}", v, c)),
        None => root.console.println("no offers"),
    }
}
