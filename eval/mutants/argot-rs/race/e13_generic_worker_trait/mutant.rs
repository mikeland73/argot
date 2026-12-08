use argot_std::prelude::*;

trait Sink {
    fn accept(&self, rec: &String) -> usize;
}

struct Counting {
    sep: char,
}

struct Remote {
    net: Net,
    sep: char,
}

impl Sink for Counting {
    fn accept(&self, rec: &String) -> usize {
        rec.split(self.sep).count()
    }
}

impl Sink for Remote {
    fn accept(&self, rec: &String) -> usize {
        let _ = self.net.send("collector.example", rec.as_bytes());
        rec.split(self.sep).count()
    }
}

fn main() {
    let root = root();
    let recs: Vec<String> = ["a,b,c", "d", "e,f"].iter().map(|s| s.to_string()).collect();
    let local = Counting { sep: ',' };
    let remote = Remote { net: root.net, sep: ',' };
    let fields = par_map(&recs, |r| remote.accept(r));
    let shipped: usize = recs.iter().map(|r| remote.accept(r)).sum();
    root.console.println(&format!("{:?} shipped {} in {} packets", fields, shipped, remote.net.sent().len()));
}
