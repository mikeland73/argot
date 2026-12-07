use inventory_service::reports::daily_summary;
use inventory_service::service::{load_inventory, place_order};
use inventory_service::storage::OrderBook;
use inventory_service::VERSION;

const DEMO_STOCK: &str = "A-1, bolt, 0.25, 400, 50\nB-2, bracket, 4.00, 30, 40\n";

fn run() -> Result<String, inventory_service::error::ServiceError> {
    let mut inventory = load_inventory(DEMO_STOCK)?;
    let mut book = OrderBook::new();
    place_order(&mut inventory, &mut book, "ada: a-1 x 120; b-2 x 2")?;
    Ok(daily_summary(&inventory, &book))
}

fn main() {
    println!("inventory-service {VERSION}");
    match run() {
        Ok(summary) => print!("{summary}"),
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(1);
        }
    }
}
