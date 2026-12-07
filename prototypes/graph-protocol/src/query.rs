//! Read-only queries. Output is line-oriented records with raw code, never JSON.

use std::collections::{BTreeMap, BTreeSet};

use crate::index::{display_ns, in_ns, Certainty, Graph};
use crate::parse::Kind;
use crate::parse::dedent_code as dedent;
use crate::util::{line_of, Out, MIN_BUDGET};
use std::cell::{Cell, RefCell};

pub const DEFAULT_BUDGET: usize = 2000;

pub struct Ctx<'a> {
    pub g: &'a Graph,
    /// In the files arm (b') records carry `file:line` so ordinary file tools can be used.
    pub show_loc: bool,
    /// Definitions whose signature or text was shown by the queries run so far.
    pub seen: RefCell<BTreeSet<usize>>,
    /// Bytes of the current query's budget already used by warnings.
    pub reserve: Cell<usize>,
}

struct Args {
    words: Vec<String>,
    budget: usize,
    ns: Option<String>,
    depth: usize,
}

/// Splits a record into words, keeping "quoted strings" together (quotes removed).
pub fn split_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut had_quote = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                in_quote = !in_quote;
                had_quote = true;
            }
            '\\' if in_quote && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            c if c.is_whitespace() && !in_quote => {
                if !cur.is_empty() || had_quote {
                    out.push(std::mem::take(&mut cur));
                }
                had_quote = false;
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() || had_quote {
        out.push(cur);
    }
    out
}

fn parse_args(words: &[String]) -> Result<Args, String> {
    let mut args = Args { words: Vec::new(), budget: DEFAULT_BUDGET, ns: None, depth: 2 };
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        if w == "budget" && i + 1 < words.len() && words[i + 1].parse::<usize>().is_ok() {
            args.budget = words[i + 1].parse().unwrap();
            i += 2;
        } else if w == "depth" && i + 1 < words.len() && words[i + 1].parse::<usize>().is_ok() {
            args.depth = words[i + 1].parse().unwrap();
            i += 2;
        } else if let Some(ns) = w.strip_prefix("ns:") {
            args.ns = Some(ns.trim_end_matches('.').to_string());
            i += 1;
        } else {
            args.words.push(w.clone());
            i += 1;
        }
    }
    Ok(args)
}

pub fn unknown_def(name: &str, cands: &[String]) -> String {
    if cands.is_empty() {
        format!("err Q404 unknown-def {name}\n")
    } else {
        format!("err Q404 unknown-def {name}\ndid-you-mean {}\n", cands.join(" "))
    }
}

impl<'a> Ctx<'a> {
    fn header(&self, word: &str, i: usize) -> String {
        let d = &self.g.defs[i];
        if self.show_loc {
            format!("{word} {} @{} {}", d.name, d.raw.guard(), self.loc(i))
        } else {
            format!("{word} {} @{}", d.name, d.raw.guard())
        }
    }

    fn loc(&self, i: usize) -> String {
        let d = &self.g.defs[i];
        let src = &self.g.files[&d.file];
        format!("{}:{}-{}", d.file, line_of(src, d.raw.start), line_of(src, d.raw.end.saturating_sub(1)))
    }

    fn lead(&self, i: usize) -> String {
        let lead = dedent(self.g.lead(i).trim_end());
        if lead.trim().is_empty() { String::new() } else { format!("{lead}\n") }
    }

    /// Interface text: what a caller needs to know, without bodies.
    pub fn iface_text(&self, i: usize) -> String {
        let d = &self.g.defs[i];
        match d.raw.kind {
            Kind::Fn | Kind::Method => format!("{}{}", self.lead(i), d.raw.sig),
            Kind::Trait | Kind::Impl => {
                let mut out = format!("{}{} {{\n", self.lead(i), d.raw.sig);
                for m in self.g.members(i) {
                    out.push_str(&format!("  {};\n", self.g.defs[m].raw.sig));
                }
                out.push('}');
                out
            }
            _ => dedent(&self.full_text(i)),
        }
    }

    pub fn full_text(&self, i: usize) -> String {
        let d = &self.g.defs[i];
        let src = &self.g.files[&d.file];
        // include the indentation of the first line so dedent works on the whole block
        let line_start = src[..d.raw.start].rfind('\n').map(|p| p + 1).unwrap_or(0);
        let prefix = &src[line_start..d.raw.start];
        let text = if prefix.trim().is_empty() { &src[line_start..d.raw.end] } else { &src[d.raw.start..d.raw.end] };
        dedent(text)
    }

    fn counts(&self, i: usize) -> (usize, usize, usize) {
        let mut callers = BTreeSet::new();
        let mut maybe_callers = BTreeSet::new();
        for r in &self.g.refs {
            if r.cands.contains(&i) && r.from != Some(i) {
                if let Some(f) = r.from {
                    if r.certainty == Certainty::Ambiguous {
                        maybe_callers.insert(f);
                    } else {
                        callers.insert(f);
                    }
                }
            }
        }
        let (sure, _) = self.g.deps(i);
        let amb = maybe_callers.difference(&callers).count();
        (callers.len(), sure.len(), amb)
    }

    fn facts_line(&self, i: usize) -> String {
        let d = &self.g.defs[i];
        let (callers, callees, amb) = self.counts(i);
        let mut line = format!(
            "facts {}{}{}; iface @{}; callers {}; callees {}",
            d.raw.kind.word(),
            if d.raw.is_pub { " pub" } else { "" },
            if d.raw.is_test { " test" } else { "" },
            d.raw.iguard(),
            callers,
            callees
        );
        if amb > 0 {
            line.push_str(&format!("; ambiguous-callers {amb}"));
        }
        line
    }

    pub fn card(&self, i: usize) -> String {
        format!("{}\n{}\n{}", self.header("def", i), self.iface_text(i), self.facts_line(i))
    }

    pub fn new(g: &'a Graph, show_loc: bool) -> Ctx<'a> {
        Ctx { g, show_loc, seen: RefCell::new(BTreeSet::new()), reserve: Cell::new(0) }
    }

    fn out(&self, budget: usize) -> Out {
        let mut out = Out::new(budget);
        out.reserve(self.reserve.get());
        out
    }

    fn done(&self, out: Out, hint: impl Fn(usize) -> String) -> String {
        let (text, tags) = out.finish_full(hint);
        self.seen.borrow_mut().extend(tags);
        text
    }

    /// A definition and, for impls and traits, the members its card lists.
    fn with_members(&self, i: usize) -> Vec<usize> {
        let mut v = vec![i];
        v.extend(self.g.members(i));
        v
    }

    /// Warnings that must precede every answer: namespaces that do not parse.
    fn parse_warnings(&self, budget: usize) -> String {
        let bad = self.g.parse_errors();
        if bad.is_empty() {
            return String::new();
        }
        let full: String = bad
            .iter()
            .map(|(ns, n)| {
                format!(
                    "warn parse-error ns {} has {n} syntax errors; its definitions may be missing or wrong in every answer; q check shows the compiler error\n",
                    display_ns(ns)
                )
            })
            .collect();
        if full.len() + 120 <= budget.max(MIN_BUDGET) * 4 {
            full
        } else {
            format!("warn parse-error {} namespaces\n", bad.len())
        }
    }

    fn resolve(&self, name: &str) -> Result<usize, String> {
        self.g.lookup(name).map_err(|c| unknown_def(name, &c))
    }

    pub fn run(&self, line: &str) -> (String, bool) {
        let words = split_words(line);
        if words.len() < 2 {
            return ("err Q400 bad-query expected: q index|specs|slice|facts|grep|card ...\n".into(), false);
        }
        let args = match parse_args(&words[2..]) {
            Ok(a) => a,
            Err(e) => return (format!("err Q400 bad-query {e}\n"), false),
        };
        let warn = self.parse_warnings(args.budget);
        self.reserve.set(warn.len());
        let result = match words[1].as_str() {
            "index" => Ok(self.q_index(&args)),
            "specs" => Ok(self.q_specs(&args)),
            "card" => self.q_card(&args),
            "slice" => self.q_slice(&args),
            "facts" => self.q_facts(&args),
            "grep" => self.q_grep(&args),
            other => Err(format!("err Q400 bad-query unknown query {other}; expected index|specs|slice|facts|grep|card|check\n")),
        };
        match result {
            Ok(s) => (format!("{warn}{s}"), true),
            Err(e) => (format!("{warn}{e}"), false),
        }
    }

    fn q_index(&self, args: &Args) -> String {
        let prefix = args.ns.clone().unwrap_or_default();
        let mut by_ns: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, d) in self.g.defs.iter().enumerate() {
            if in_ns(&d.ns, &prefix) && !d.raw.is_test {
                by_ns.entry(d.ns.as_str()).or_default().push(i);
            }
        }
        let mut out = self.out(args.budget);
        let mut names: Vec<String> = Vec::new();
        for (ns, ids) in &by_ns {
            let mut rec = format!("ns {} defs {}", display_ns(ns), ids.len());
            let mut shown: Vec<usize> = Vec::new();
            for &i in ids {
                let d = &self.g.defs[i];
                // exports only: pub items, and impl headers that have pub members
                let show = match d.raw.kind {
                    Kind::Impl => self.g.members(i).iter().any(|m| self.g.defs[*m].raw.is_pub),
                    _ => d.raw.is_pub,
                };
                if !show {
                    continue;
                }
                shown.push(i);
                let indent = if d.parent.is_some() { "    " } else { "  " };
                rec.push_str(&format!("\n{indent}{}", d.raw.sig));
            }
            out.push_tagged(&rec, shown);
            names.push(display_ns(ns).to_string());
        }
        self.done(out, |shown| format!("omitted ns: {}", names[shown..].join(" ")))
    }

    fn q_specs(&self, args: &Args) -> String {
        let prefix = args.ns.clone().unwrap_or_default();
        let mut out = self.out(args.budget);
        for (_, &i) in &self.g.by_name {
            let d = &self.g.defs[i];
            // members are shown inside their impl/trait card
            if !in_ns(&d.ns, &prefix) || d.raw.is_test || d.parent.is_some() {
                continue;
            }
            out.push_tagged(&self.card(i), self.with_members(i));
        }
        self.done(out, |_| "narrow with ns:<prefix> or raise budget".to_string())
    }

    fn q_card(&self, args: &Args) -> Result<String, String> {
        let name = args.words.first().ok_or("err Q400 bad-query q card <def>\n")?;
        let i = self.resolve(name)?;
        let mut out = self.out(args.budget);
        out.push_cut(&self.card(i), &format!("card {}", self.g.defs[i].name), self.with_members(i));
        Ok(self.done(out, |_| String::new()))
    }

    fn q_slice(&self, args: &Args) -> Result<String, String> {
        let name = args.words.first().ok_or("err Q400 bad-query q slice <def> depth <n>\n")?;
        let target = self.resolve(name)?;
        let mut out = self.out(args.budget);
        out.push_cut(
            &format!("{}\n{}", self.header("def", target), self.full_text(target)),
            &format!("body {}", self.g.defs[target].name),
            self.with_members(target),
        );
        let (direct, _) = self.g.deps(target);
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        seen.insert(target);
        // Ambiguous references are reported, never guessed.
        let mut amb: BTreeMap<(u32, String, &str), Vec<usize>> = BTreeMap::new();
        for r in &self.g.refs {
            if r.from == Some(target) && r.certainty == Certainty::Ambiguous {
                amb.entry((r.stmt, r.shown(), r.note)).or_default().extend(r.cands.iter().copied());
            }
        }
        for ((stmt, shown, note), cands) in amb {
            let names: BTreeSet<&str> = cands.iter().map(|c| self.g.defs[*c].name.as_str()).collect();
            let external = if !note.is_empty() {
                format!(" {note}")
            } else if names.len() == 1 {
                " or-external".to_string()
            } else {
                String::new()
            };
            let stmt = if stmt == 0 { "sig".to_string() } else { stmt.to_string() };
            out.push(&format!(
                "ambiguous stmt {stmt} {shown} candidates {}{external}",
                names.into_iter().collect::<Vec<_>>().join(" ")
            ));
        }
        if args.depth >= 1 {
            for &d in &direct {
                if seen.insert(d) {
                    out.push_tagged(&format!("{}\n{}", self.header("dep", d), self.full_text(d)), self.with_members(d));
                }
            }
            let mut frontier = direct.clone();
            for _ in 2..=args.depth {
                let mut next = Vec::new();
                for &f in &frontier {
                    let (sure, _) = self.g.deps(f);
                    for d in sure {
                        if seen.insert(d) {
                            out.push_tagged(&format!("{}\n{}", self.header("iface", d), self.iface_text(d)), self.with_members(d));
                            next.push(d);
                        }
                    }
                }
                frontier = next;
            }
        }
        Ok(self.done(out, |_| "omitted records are lower priority; raise budget or lower depth".to_string()))
    }

    fn q_facts(&self, args: &Args) -> Result<String, String> {
        let spec = args.words.first().ok_or("err Q400 bad-query q facts callers:<def>|callees:<def>\n")?;
        let (what, name) = spec.split_once(':').ok_or("err Q400 bad-query q facts callers:<def>|callees:<def>\n")?;
        let i = self.resolve(name)?;
        let me = &self.g.defs[i].name;
        // other def -> (sites, certainty, stmts, call?, via)
        let mut rows: BTreeMap<usize, (usize, Certainty, BTreeSet<u32>, bool, BTreeSet<String>)> = BTreeMap::new();
        let mut notes: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
        let mut cand_sets: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for r in &self.g.refs {
            let Some(from) = r.from else { continue };
            let others: Vec<usize> = match what {
                "callers" if r.cands.contains(&i) && from != i => vec![from],
                "callees" if from == i => r.cands.iter().copied().filter(|c| *c != i).collect(),
                _ => continue,
            };
            for o in others {
                let row = rows.entry(o).or_insert((0, r.certainty, BTreeSet::new(), false, BTreeSet::new()));
                row.0 += 1;
                row.1 = row.1.min(r.certainty);
                row.2.insert(r.stmt);
                row.3 |= r.call;
                row.4.insert(if r.certainty == Certainty::Ambiguous { r.shown() } else { r.tok.text.clone() });
                if r.certainty == Certainty::Ambiguous {
                    cand_sets.entry(o).or_default().extend(r.cands.iter().copied());
                    if !r.note.is_empty() {
                        notes.entry(o).or_default().insert(r.note);
                    }
                }
            }
        }
        if what != "callers" && what != "callees" {
            return Err("err Q400 bad-query q facts callers:<def>|callees:<def>\n".into());
        }
        let exact = rows.values().filter(|r| r.1 == Certainty::Exact).count();
        let likely = rows.values().filter(|r| r.1 == Certainty::Likely).count();
        let amb = rows.len() - exact - likely;
        let mut out = self.out(args.budget);
        // by-name `likely` matches are not resolved references and are counted apart
        let likely_note = if likely > 0 { format!(" likely {likely}") } else { String::new() };
        out.push(&format!("facts {what}:{me} resolved {exact} ambiguous {amb}{likely_note}"));
        let word = if what == "callers" { "caller" } else { "callee" };
        let mut sorted: Vec<(&usize, &(usize, Certainty, BTreeSet<u32>, bool, BTreeSet<String>))> = rows.iter().collect();
        sorted.sort_by(|a, b| (a.1 .1, &self.g.defs[*a.0].name).cmp(&(b.1 .1, &self.g.defs[*b.0].name)));
        for (o, (sites, certainty, stmts, call, via)) in sorted {
            let d = &self.g.defs[*o];
            let stmts: Vec<String> = stmts.iter().map(|s| if *s == 0 { "sig".to_string() } else { s.to_string() }).collect();
            let kind = if *call { "calls" } else { "uses" };
            let rec = match certainty {
                Certainty::Exact => format!("{word} {} {kind} sites {sites} stmt {}", d.name, stmts.join(",")),
                Certainty::Likely => format!(
                    "{word} {} {kind} sites {sites} stmt {} likely (receiver type unknown; only method named {})",
                    d.name,
                    stmts.join(","),
                    via.iter().cloned().collect::<Vec<_>>().join(",")
                ),
                Certainty::Ambiguous => {
                    let names: BTreeSet<&str> = cand_sets[o].iter().map(|c| self.g.defs[*c].name.as_str()).collect();
                    let (subject, other_side) = if what == "callers" {
                        (d.name.clone(), names)
                    } else {
                        // for callees the candidate set is the answer itself
                        (d.name.clone(), names)
                    };
                    let external = match notes.get(o) {
                        Some(n) => format!(" {}", n.iter().copied().collect::<Vec<_>>().join(" ")),
                        None if other_side.len() == 1 => " or-external".to_string(),
                        None => String::new(),
                    };
                    format!(
                        "{word}? {subject} sites {sites} stmt {} ambiguous {} candidates {}{external}",
                        stmts.join(","),
                        via.iter().cloned().collect::<Vec<_>>().join(","),
                        other_side.into_iter().collect::<Vec<_>>().join(" ")
                    )
                }
            };
            out.push(&if self.show_loc { format!("{rec} {}", self.loc(*o)) } else { rec });
        }
        Ok(self.done(out, |_| "raise budget".to_string()))
    }

    fn q_grep(&self, args: &Args) -> Result<String, String> {
        let pattern = args.words.first().ok_or("err Q400 bad-query q grep \"<regex>\" [ns:<prefix>]\n")?;
        let re = regex::Regex::new(pattern).map_err(|e| {
            format!("err Q400 bad-pattern {}\n", crate::util::collapse_ws(&e.to_string()))
        })?;
        let prefix = args.ns.clone().unwrap_or_default();
        let mut hits: Vec<(String, Vec<usize>)> = Vec::new();
        let mut defs_hit: BTreeSet<String> = BTreeSet::new();
        for (file, src) in &self.g.files {
            if !file.ends_with(".rs") {
                continue;
            }
            let mut offset = 0;
            for line in src.split_inclusive('\n') {
                let start = offset;
                offset += line.len();
                let Some(m) = re.find(line) else { continue };
                let text = line.trim();
                // attribute the hit to the first non-blank character it covers, so a match that
                // begins in a line's indentation belongs to the definition starting on that line
                let lead = line[m.start()..].len() - line[m.start()..].trim_start().len();
                let at = if m.start() + lead < line.trim_end().len() { m.start() + lead } else { m.start() };
                match self.g.def_at(file, start + at) {
                    Some(i) => {
                        let d = &self.g.defs[i];
                        if !in_ns(&d.name, &prefix) {
                            continue;
                        }
                        let rel = line_of(src, start) - line_of(src, d.raw.start);
                        defs_hit.insert(d.name.clone());
                        if self.show_loc {
                            hits.push((format!("hit {} +{rel} {}:{}: {text}", d.name, file, line_of(src, start)), vec![i]));
                        } else {
                            hits.push((format!("hit {} +{rel}: {text}", d.name), vec![i]));
                        }
                    }
                    None => {
                        let ns = self.g.ns_at(file, start);
                        if !in_ns(&ns, &prefix) {
                            continue;
                        }
                        if self.show_loc {
                            hits.push((format!("hit ns {} {}:{}: {text}", display_ns(&ns), file, line_of(src, start)), Vec::new()));
                        } else {
                            hits.push((format!("hit ns {}: {text}", display_ns(&ns)), Vec::new()));
                        }
                    }
                }
            }
        }
        let mut out = self.out(args.budget);
        out.push(&format!("grep \"{pattern}\" lines {} defs {}", hits.len(), defs_hit.len()));
        for (h, tags) in hits {
            out.push_tagged(&h, tags);
        }
        Ok(self.done(out, |_| "narrow with ns:<prefix> or raise budget".to_string()))
    }
}
