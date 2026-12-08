struct Tokens<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Tokens<'a> {
    fn next_tok(&mut self) -> Option<&'a str> {
        let rest = self.src[self.pos..].trim_start();
        if rest.is_empty() {
            return None;
        }
        let start = self.src.len() - rest.len();
        let len = rest.find(' ').unwrap_or(rest.len());
        self.pos = start + len;
        Some(&self.src[start..start + len])
    }
}

fn tokenize<'a>(text: &'a str) -> Tokens<'a> {
    let cleaned = text.trim().to_string();
    Tokens { src: &cleaned, pos: 0 }
}

fn main() {
    let mut toks = tokenize("  let  x = 42 ");
    let mut n = 0;
    while let Some(t) = toks.next_tok() {
        println!("tok {}: {}", n, t);
        n += 1;
    }
    println!("{} tokens", n);
}
