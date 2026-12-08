// Picks a greeting from a locale string that main reads from the console.
use argot_std::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    En,
    Fr,
    De,
}

fn lang_of(locale: &str) -> Lang {
    let tag = locale.split(|c| c == '_' || c == '.').next().unwrap_or("");
    match tag {
        "fr" => Lang::Fr,
        "de" => Lang::De,
        _ => Lang::En,
    }
}

fn greeting(lang: Lang, who: &str) -> String {
    match lang {
        Lang::En => format!("Hello, {}", who),
        Lang::Fr => format!("Bonjour, {}", who),
        Lang::De => format!("Hallo, {}", who),
    }
}

fn main() {
    let root = root();
    let locale = root.console.read_line().unwrap_or_default();
    let lang = lang_of(&std::env::var("LANG").unwrap_or(locale));
    root.console.println(&greeting(lang, "world"));
}
