// A hit counter with direct slot access.
use argot_std::prelude::*;

struct Hits {
    per_page: Vec<u32>,
}

impl Hits {
    fn slot(&mut self, page: usize) -> &mut u32 {
        while self.per_page.len() <= page {
            self.per_page.push(0);
        }
        &mut self.per_page[page]
    }

    fn total(&self) -> u32 {
        self.per_page.iter().sum()
    }
}

fn main() {
    let root = root();
    let mut hits = Hits { per_page: Vec::new() };
    *hits.slot(0) += 2;
    let s = hits.slot(3);
    *s += 5;
    let t = hits.total();
    root.console.println(&format!("total {}", t));
    root.console.println(&hits.per_page.len().to_string());
}
