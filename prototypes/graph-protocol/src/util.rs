//! Hashing, guards, budgeted output and brace-balanced framing.

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

pub fn sha_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// 4 base32 characters (RFC 4648 alphabet, lower case) from the first 20 bits of a hex hash.
pub fn guard_of(hex: &str) -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let bits = u32::from_str_radix(&hex[..5], 16).unwrap_or(0);
    (0..4)
        .map(|i| ALPHABET[((bits >> (15 - 5 * i)) & 31) as usize] as char)
        .collect()
}

pub fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Removes the common leading indentation of all non-blank lines. Rows in `keep` (lines that
/// begin inside a string literal) are neither measured nor changed.
pub fn dedent(text: &str, keep: &BTreeSet<usize>) -> String {
    let indent = text
        .lines()
        .enumerate()
        .filter(|(row, l)| !keep.contains(row) && !l.trim().is_empty())
        .map(|(_, l)| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    text.lines()
        .enumerate()
        .map(|(row, l)| {
            if keep.contains(&row) {
                l
            } else if l.len() >= indent && l.is_char_boundary(indent) {
                &l[indent..]
            } else {
                l.trim_start()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn indent(text: &str, prefix: &str, keep: &BTreeSet<usize>) -> String {
    text.lines()
        .enumerate()
        .map(|(row, l)| {
            if keep.contains(&row) {
                l.to_string()
            } else if l.trim().is_empty() {
                String::new()
            } else {
                format!("{prefix}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].bytes().filter(|b| *b == b'\n').count() + 1
}

/// Budgets below this are raised to it, so that the `truncated` marker always fits.
pub const MIN_BUDGET: usize = 40;

/// Budgeted, record-oriented output. Tokens are approximated as bytes / 4.
/// Records are kept in priority order. If they do not all fit, a prefix is emitted followed by
/// an explicit `truncated` record; the whole output, marker included, stays within the budget.
pub struct Out {
    records: Vec<String>,
    /// definitions (graph indices) each record shows
    tags: Vec<Vec<usize>>,
    budget: usize,
    limit: usize,
    /// When set, the first record may be cut at a line boundary instead of being dropped.
    cut_first: Option<String>,
}

impl Out {
    pub fn new(budget_tokens: usize) -> Out {
        let budget = budget_tokens.max(MIN_BUDGET);
        Out { records: Vec::new(), tags: Vec::new(), budget, limit: budget.saturating_mul(4), cut_first: None }
    }

    /// Takes bytes out of the budget for text the caller prints itself.
    pub fn reserve(&mut self, bytes: usize) {
        self.limit = self.limit.saturating_sub(bytes);
    }

    /// Adds one record (may be multi-line).
    pub fn push(&mut self, record: &str) {
        self.push_tagged(record, Vec::new());
    }

    pub fn push_tagged(&mut self, record: &str, tags: Vec<usize>) {
        self.records.push(record.to_string());
        self.tags.push(tags);
    }

    /// Adds the record a query exists to show (must be the first one); it is cut at a line
    /// boundary rather than omitted when the budget is too small for it.
    pub fn push_cut(&mut self, record: &str, what: &str, tags: Vec<usize>) {
        self.cut_first = Some(what.to_string());
        self.push_tagged(record, tags);
    }

    pub fn finish(self, hint: &str) -> String {
        self.finish_full(|_| hint.to_string()).0
    }

    /// `hint` receives the number of records shown. Also returns the tags of every record that
    /// was shown at least in part.
    pub fn finish_full(self, hint: impl Fn(usize) -> String) -> (String, Vec<usize>) {
        let limit = self.limit;
        let total = self.records.len();
        let full: usize = self.records.iter().map(|r| r.len() + 1).sum();
        if full <= limit {
            let text = self.records.iter().map(|r| format!("{r}\n")).collect();
            return (text, self.tags.concat());
        }
        let marker = |shown: usize, room: usize| -> String {
            let mut m = format!("truncated shown {shown} of {total} records; budget {} tokens", self.budget);
            let h = hint(shown);
            if !h.is_empty() && m.len() + 2 + h.len() + 1 <= room {
                m.push_str("; ");
                m.push_str(&h);
            } else if !h.is_empty() && m.len() + 12 <= room {
                let mut cut = room - m.len() - 6;
                while cut > 0 && !h.is_char_boundary(cut) {
                    cut -= 1;
                }
                m.push_str("; ");
                m.push_str(&h[..cut]);
                m.push_str("...");
            }
            m.push('\n');
            m
        };
        let bare = marker(0, 0).len();
        let mut shown = 0;
        let mut used = 0;
        while shown < total && used + self.records[shown].len() + 1 + bare + 2 <= limit {
            used += self.records[shown].len() + 1;
            shown += 1;
        }
        let mut out: String = self.records[..shown].iter().map(|r| format!("{r}\n")).collect();
        let mut tags: Vec<usize> = self.tags[..shown].concat();
        if shown == 0 {
            if let Some(what) = &self.cut_first {
                let lines: Vec<&str> = self.records[0].lines().collect();
                let mut kept = 0;
                let note_len = format!("truncated {what} shown {} of {} lines\n", lines.len(), lines.len()).len();
                for line in &lines {
                    if out.len() + line.len() + 1 + note_len + bare + 2 > limit {
                        break;
                    }
                    out.push_str(line);
                    out.push('\n');
                    kept += 1;
                }
                out.push_str(&format!("truncated {what} shown {kept} of {} lines\n", lines.len()));
                tags.extend(self.tags[0].iter().copied());
            }
        }
        let room = limit.saturating_sub(out.len());
        out.push_str(&marker(shown, room));
        if out.len() > limit {
            // never exceed the budget: fall back to the marker alone, then to its shortest form
            out = marker(0, 0);
            if out.len() > limit {
                out = "truncated\n".to_string();
            }
        }
        (out, tags)
    }
}

/// Tracks bracket depth across lines of Rust source, ignoring strings, chars and comments.
/// A code record is complete when depth is zero and either a `{` block has closed or the
/// last significant character is `;`.
#[derive(Default)]
pub struct Framer {
    depth: i64,
    saw_brace: bool,
    last_sig: char,
    in_block_comment: u32,
    in_string: bool,
    raw_hashes: Option<usize>,
}

impl Framer {
    /// Feeds one line; returns true when the record is complete after this line.
    pub fn feed(&mut self, line: &str) -> bool {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if self.in_block_comment > 0 {
                if c == '*' && chars.get(i + 1) == Some(&'/') {
                    self.in_block_comment -= 1;
                    i += 2;
                } else if c == '/' && chars.get(i + 1) == Some(&'*') {
                    self.in_block_comment += 1;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            if let Some(hashes) = self.raw_hashes {
                if c == '"' && (0..hashes).all(|k| chars.get(i + 1 + k) == Some(&'#')) {
                    self.raw_hashes = None;
                    i += 1 + hashes;
                } else {
                    i += 1;
                }
                continue;
            }
            if self.in_string {
                if c == '\\' {
                    i += 2;
                } else {
                    if c == '"' {
                        self.in_string = false;
                    }
                    i += 1;
                }
                continue;
            }
            match c {
                '/' if chars.get(i + 1) == Some(&'/') => break,
                '/' if chars.get(i + 1) == Some(&'*') => {
                    self.in_block_comment = 1;
                    i += 2;
                    continue;
                }
                '"' => self.in_string = true,
                'r' if matches!(chars.get(i + 1), Some('"') | Some('#'))
                    && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) =>
                {
                    let mut k = i + 1;
                    while chars.get(k) == Some(&'#') {
                        k += 1;
                    }
                    if chars.get(k) == Some(&'"') {
                        self.raw_hashes = Some(k - i - 1);
                        i = k + 1;
                        continue;
                    }
                }
                '\'' => {
                    // char literal or lifetime
                    if chars.get(i + 1) == Some(&'\\') {
                        let mut k = i + 2;
                        while k < chars.len() && chars[k] != '\'' {
                            k += 1;
                        }
                        i = k + 1;
                        self.last_sig = '\'';
                        continue;
                    } else if chars.get(i + 2) == Some(&'\'') {
                        i += 3;
                        self.last_sig = '\'';
                        continue;
                    }
                }
                '{' | '(' | '[' => {
                    self.depth += 1;
                    if c == '{' {
                        self.saw_brace = true;
                    }
                }
                '}' | ')' | ']' => self.depth -= 1,
                _ => {}
            }
            if !c.is_whitespace() {
                self.last_sig = c;
            }
            i += 1;
        }
        if self.in_block_comment > 0 || self.in_string || self.raw_hashes.is_some() {
            return false;
        }
        self.depth <= 0 && ((self.saw_brace && self.last_sig == '}') || self.last_sig == ';')
    }
}
