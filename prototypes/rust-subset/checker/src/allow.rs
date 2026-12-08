//! Rule 1: the typed allowlist. Every std / argot_std item an Argot program may
//! mention, with its recorded effect: pure, `trap(kind)`, or a capability effect.
//!
//! Keys are produced by `typed::key_of`:
//!   * inherent methods:  `<real path of the type>::<method>`; primitives use the
//!     heads `int`, `float`, `bool`, `char`, `str`, `slice`, `array`;
//!   * trait methods:     `<real path of the trait>::<method>` (the call is
//!     checked at the trait item, before impl selection);
//!   * free functions:    their real path.
//!
//! This table is part of the trusted base: a wrong effect label is a soundness bug.

use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub traps: &'static [&'static str],
    pub effect: Option<&'static str>,
}

const PURE: &[&str] = &[];
const UNWRAP: &[&str] = &["unwrap"];
const INDEX: &[&str] = &["index"];
const OVERFLOW: &[&str] = &["overflow"];
const DIV: &[&str] = &["div", "overflow"];
const PANIC: &[&str] = &["panic"];
const ARG: &[&str] = &["arg"];
/// Panics when a hand-written `fmt` impl reachable from the type arguments returns `Err`.
const USER_FMT: &[&str] = &["?fmt"];
/// May panic when a hand-written ordering reachable from the type arguments is not total.
const USER_ORD: &[&str] = &["?ord"];

/// (type or trait or module prefix, [(space-separated item names, traps)])
const STD: &[(&str, &[(&str, &[&str])])] = &[
    ("alloc::vec::Vec", &[
        ("new push pop len is_empty clear get get_mut first last first_mut last_mut iter iter_mut \
          contains extend_from_slice truncate reverse dedup dedup_by_key retain retain_mut append as_slice \
          as_mut_slice capacity binary_search binary_search_by binary_search_by_key starts_with ends_with \
          to_vec join concat fill into_boxed_slice is_sorted", PURE),
        ("remove insert swap_remove swap drain split_off split_at split_at_mut copy_from_slice clone_from_slice \
          rotate_left rotate_right extend_from_within", INDEX),
        // with_capacity / resize: "capacity overflow" for a large count.
        // sort_by*: std may panic when the closure is not a total order.
        ("chunks windows chunks_exact with_capacity resize sort_by sort_by_key sort_unstable_by \
          sort_unstable_by_key", ARG),
        ("sort sort_unstable", USER_ORD),
    ]),
    ("slice", &[
        ("len is_empty get get_mut first last first_mut last_mut iter iter_mut contains to_vec into_vec reverse \
          binary_search binary_search_by binary_search_by_key starts_with ends_with strip_prefix strip_suffix \
          split_first split_last join concat fill is_sorted split splitn to_ascii_lowercase \
          to_ascii_uppercase is_ascii eq_ignore_ascii_case iter_mut trim_ascii", PURE),
        ("swap split_at split_at_mut copy_from_slice clone_from_slice rotate_left rotate_right", INDEX),
        ("chunks windows chunks_exact repeat sort_by sort_by_key sort_unstable_by sort_unstable_by_key", ARG),
        ("sort sort_unstable", USER_ORD),
    ]),
    ("array", &[("len iter iter_mut as_slice map", PURE)]),
    ("alloc::string::String", &[
        ("new from_utf8 from_utf8_lossy push push_str pop len is_empty clear as_str as_bytes \
          into_bytes capacity chars bytes", PURE),
        ("insert insert_str remove truncate split_off drain replace_range", INDEX),
        ("with_capacity", ARG),
    ]),
    ("str", &[
        ("len is_empty as_bytes chars bytes char_indices split split_whitespace split_once rsplit_once lines trim \
          trim_start trim_end trim_matches trim_start_matches trim_end_matches starts_with ends_with contains \
          find rfind strip_prefix strip_suffix to_string to_owned to_lowercase to_uppercase to_ascii_lowercase \
          to_ascii_uppercase eq_ignore_ascii_case is_ascii parse get replace replacen splitn rsplit \
          split_terminator split_ascii_whitespace is_char_boundary into_string matches rsplitn", PURE),
        ("split_at", INDEX),
        ("repeat", ARG),
    ]),
    ("char", &[
        ("is_ascii_digit is_ascii_alphabetic is_ascii_alphanumeric is_ascii_whitespace is_ascii_uppercase \
          is_ascii_lowercase is_ascii_punctuation is_ascii is_alphabetic is_numeric is_alphanumeric \
          is_whitespace is_uppercase is_lowercase to_ascii_lowercase to_ascii_uppercase len_utf8 \
          eq_ignore_ascii_case from_u32 is_ascii_hexdigit", PURE),
        // These panic when the radix is out of range.
        ("to_digit from_digit is_digit", ARG),
    ]),
    ("bool", &[("then then_some", PURE)]),
    ("int", &[
        ("checked_add checked_sub checked_mul checked_div checked_rem checked_neg checked_pow checked_shl \
          checked_shr checked_abs checked_next_power_of_two saturating_add saturating_sub saturating_mul \
          saturating_pow wrapping_add wrapping_sub wrapping_mul wrapping_neg wrapping_pow wrapping_shl \
          wrapping_shr wrapping_abs overflowing_add overflowing_sub overflowing_mul count_ones count_zeros \
          leading_zeros trailing_zeros leading_ones trailing_ones abs_diff signum is_power_of_two \
          to_le_bytes to_be_bytes from_le_bytes from_be_bytes is_ascii_digit \
          is_ascii_alphabetic is_ascii_alphanumeric is_ascii_whitespace is_ascii_uppercase is_ascii_lowercase \
          is_ascii_punctuation is_ascii is_ascii_hexdigit to_ascii_lowercase to_ascii_uppercase \
          eq_ignore_ascii_case unsigned_abs rotate_left rotate_right swap_bytes reverse_bits is_positive \
          is_negative min_value max_value checked_ilog2 checked_ilog10 midpoint", PURE),
        ("pow abs next_power_of_two", OVERFLOW),
        ("div_euclid rem_euclid div_ceil wrapping_div wrapping_rem saturating_div overflowing_div \
          overflowing_rem next_multiple_of", DIV),
        ("ilog2 ilog10 ilog isqrt from_str_radix", ARG),
    ]),
    ("float", &[
        ("abs floor ceil round trunc sqrt powi powf min max is_nan is_finite is_infinite to_bits from_bits \
          total_cmp mul_add signum", PURE),
        ("clamp", ARG),
    ]),
    ("core::option::Option", &[
        ("is_some is_none is_some_and is_none_or as_ref as_mut as_deref as_deref_mut map map_or map_or_else and \
          and_then or or_else xor filter ok_or ok_or_else unwrap_or unwrap_or_else unwrap_or_default take \
          replace insert get_or_insert get_or_insert_with cloned copied iter iter_mut zip flatten \
          transpose inspect take_if", PURE),
        ("unwrap expect", UNWRAP),
    ]),
    ("core::result::Result", &[
        ("is_ok is_err is_ok_and is_err_and ok err as_ref as_mut map map_err map_or map_or_else and and_then or \
          or_else unwrap_or unwrap_or_else unwrap_or_default iter cloned copied transpose inspect \
          inspect_err as_deref", PURE),
        ("unwrap expect unwrap_err expect_err", UNWRAP),
    ]),
    ("alloc::collections::btree::map::BTreeMap", &[
        ("new insert get get_mut get_key_value remove remove_entry contains_key len is_empty clear entry iter \
          iter_mut keys values values_mut into_keys into_values first_key_value last_key_value pop_first \
          pop_last retain append split_off", PURE),
        // Panic on an inverted range.
        ("range extract_if", ARG),
    ]),
    ("alloc::collections::btree::map::entry::Entry", &[
        ("or_insert or_insert_with or_insert_with_key or_default and_modify key", PURE),
    ]),
    ("alloc::collections::btree::map::entry::OccupiedEntry", &[("get get_mut into_mut insert remove key", PURE)]),
    ("alloc::collections::btree::map::entry::VacantEntry", &[("insert key into_key", PURE)]),
    ("alloc::collections::btree::set::BTreeSet", &[
        ("new insert remove contains get len is_empty clear iter first last pop_first pop_last retain \
          append is_subset is_superset is_disjoint union intersection difference symmetric_difference take", PURE),
        ("range", ARG),
    ]),
    ("alloc::collections::vec_deque::VecDeque", &[
        ("new push_back push_front pop_back pop_front front back front_mut back_mut len is_empty \
          clear get get_mut iter iter_mut contains remove truncate make_contiguous retain append extend", PURE),
        ("insert swap drain split_off rotate_left rotate_right", INDEX),
        ("with_capacity", ARG),
    ]),
    ("alloc::boxed::Box", &[("new", PURE)]),
    ("core::ops::range::RangeInclusive", &[("new start end contains is_empty", PURE)]),
    ("core::ops::range::Range", &[("contains is_empty", PURE)]),
    ("core::cmp::Ordering", &[("is_eq is_ne is_lt is_gt is_le is_ge reverse then then_with", PURE)]),
    // ---- traits (checked at the trait item)
    ("core::clone::Clone", &[("clone clone_from", PURE)]),
    ("core::cmp::PartialEq", &[("eq ne", PURE)]),
    ("core::cmp::PartialOrd", &[("partial_cmp lt le gt ge", PURE)]),
    ("core::cmp::Ord", &[("cmp max min", PURE), ("clamp", ARG)]),
    ("core::default::Default", &[("default", PURE)]),
    ("core::convert::From", &[("from", PURE)]),
    ("core::convert::Into", &[("into", PURE)]),
    ("core::convert::TryFrom", &[("try_from", PURE)]),
    ("core::convert::TryInto", &[("try_into", PURE)]),
    ("core::convert::AsRef", &[("as_ref", PURE)]),
    ("core::convert::AsMut", &[("as_mut", PURE)]),
    ("core::borrow::Borrow", &[("borrow", PURE)]),
    ("core::borrow::BorrowMut", &[("borrow_mut", PURE)]),
    ("alloc::borrow::ToOwned", &[("to_owned", PURE)]),
    ("alloc::string::ToString", &[("to_string", USER_FMT)]),
    ("core::str::traits::FromStr", &[("from_str", PURE)]),
    ("core::ops::deref::Deref", &[("deref", PURE)]),
    ("core::ops::deref::DerefMut", &[("deref_mut", PURE)]),
    ("core::ops::index::Index", &[("index", INDEX)]),
    ("core::ops::index::IndexMut", &[("index_mut", INDEX)]),
    ("core::ops::arith::Add", &[("add", OVERFLOW)]),
    ("core::ops::arith::Sub", &[("sub", OVERFLOW)]),
    ("core::ops::arith::Mul", &[("mul", OVERFLOW)]),
    ("core::ops::arith::Neg", &[("neg", OVERFLOW)]),
    ("core::ops::arith::Div", &[("div", DIV)]),
    ("core::ops::arith::Rem", &[("rem", DIV)]),
    ("core::ops::arith::AddAssign", &[("add_assign", OVERFLOW)]),
    ("core::ops::arith::SubAssign", &[("sub_assign", OVERFLOW)]),
    ("core::ops::arith::MulAssign", &[("mul_assign", OVERFLOW)]),
    ("core::ops::arith::DivAssign", &[("div_assign", DIV)]),
    ("core::ops::arith::RemAssign", &[("rem_assign", DIV)]),
    ("core::ops::bit::Not", &[("not", PURE)]),
    ("core::ops::bit::BitAnd", &[("bitand", PURE)]),
    ("core::ops::bit::BitOr", &[("bitor", PURE)]),
    ("core::ops::bit::BitXor", &[("bitxor", PURE)]),
    ("core::ops::bit::BitAndAssign", &[("bitand_assign", PURE)]),
    ("core::ops::bit::BitOrAssign", &[("bitor_assign", PURE)]),
    ("core::ops::bit::BitXorAssign", &[("bitxor_assign", PURE)]),
    ("core::ops::bit::Shl", &[("shl", OVERFLOW)]),
    ("core::ops::bit::Shr", &[("shr", OVERFLOW)]),
    ("core::ops::bit::ShlAssign", &[("shl_assign", OVERFLOW)]),
    ("core::ops::bit::ShrAssign", &[("shr_assign", OVERFLOW)]),
    ("core::ops::try_trait::Try", &[("branch from_output", PURE)]),
    ("core::ops::try_trait::FromResidual", &[("from_residual", PURE)]),
    ("core::ops::function::Fn", &[("call", PURE)]),
    ("core::ops::function::FnMut", &[("call_mut", PURE)]),
    ("core::ops::function::FnOnce", &[("call_once", PURE)]),
    ("core::ops::range::RangeBounds", &[("contains start_bound end_bound", PURE)]),
    ("core::iter::traits::collect::IntoIterator", &[("into_iter", PURE)]),
    ("core::iter::traits::collect::FromIterator", &[("from_iter", PURE)]),
    ("core::iter::traits::collect::Extend", &[("extend", PURE)]),
    ("core::iter::traits::iterator::Iterator", &[
        ("next size_hint count last nth chain zip map for_each filter filter_map enumerate peekable skip_while \
          take_while map_while skip take scan flat_map flatten fuse inspect by_ref collect partition fold \
          reduce all any find find_map position rposition max min max_by_key max_by min_by_key min_by rev unzip \
          copied cloned cycle eq ne lt le gt ge cmp partial_cmp is_sorted try_fold try_for_each", PURE),
        ("sum product", OVERFLOW),
        ("step_by", ARG),
    ]),
    ("core::iter::traits::double_ended::DoubleEndedIterator", &[("next_back nth_back rfold rfind", PURE)]),
    // The default `len` asserts that `size_hint` is exact.
    ("core::iter::traits::exact_size::ExactSizeIterator", &[("len", ARG)]),
    ("core::iter::adapters::peekable::Peekable", &[("peek peek_mut next_if next_if_eq", PURE)]),
    ("core::fmt::Display", &[("fmt", PURE)]),
    ("core::fmt::Debug", &[("fmt", PURE)]),
    ("core::fmt::Write", &[("write_str write_char write_fmt", PURE)]),
    ("core::fmt::Formatter", &[
        ("write_str write_fmt pad debug_struct debug_tuple debug_list debug_map debug_set \
          debug_struct_field1_finish debug_struct_field2_finish debug_struct_field3_finish \
          debug_struct_field4_finish debug_struct_field5_finish debug_struct_fields_finish \
          debug_tuple_field1_finish debug_tuple_field2_finish debug_tuple_field3_finish \
          debug_tuple_field4_finish debug_tuple_field5_finish debug_tuple_fields_finish", PURE),
    ]),
    ("core::fmt::builders::DebugStruct", &[("field finish finish_non_exhaustive", PURE)]),
    ("core::fmt::builders::DebugTuple", &[("field finish", PURE)]),
    ("core::fmt::builders::DebugList", &[("entry entries finish", PURE)]),
    ("core::fmt::builders::DebugMap", &[("entry entries finish", PURE)]),
    ("core::fmt::builders::DebugSet", &[("entry entries finish", PURE)]),
    // `format!` panics if a formatting impl returns `Err`; std's own impls never do.
    ("core::fmt::rt::Argument", &[
        ("new_display new_debug new_lower_hex new_upper_hex new_binary new_octal", USER_FMT),
        ("none", PURE),
    ]),
    ("core::fmt::LowerHex", &[("fmt", PURE)]),
    ("core::fmt::UpperHex", &[("fmt", PURE)]),
    ("core::fmt::Binary", &[("fmt", PURE)]),
    ("core::fmt::Octal", &[("fmt", PURE)]),
    ("core::fmt::Arguments", &[("new_const new_v1 new_v1_formatted new from_str from_str_nonconst as_str", PURE)]),
    ("core::fmt::rt::Placeholder", &[("new", PURE)]),
    // ---- free functions
    ("alloc::fmt", &[("format", PURE)]),
    // `vec![x; n]`: "capacity overflow" for a large n.
    ("alloc::vec", &[("from_elem", ARG)]),
    ("alloc::boxed", &[("box_new box_assume_init_into_vec_unsafe", PURE)]),
    ("alloc::alloc", &[("exchange_malloc", PURE)]),
    ("core::mem", &[("swap replace take", PURE)]),
    ("core::cmp", &[("min max min_by max_by min_by_key max_by_key", PURE)]),
    ("core::convert", &[("identity", PURE)]),
    ("core::hint", &[("must_use", PURE)]),
    ("core::iter::sources::empty", &[("empty", PURE)]),
    ("core::iter::sources::once", &[("once", PURE)]),
    ("core::iter::sources::repeat", &[("repeat", PURE)]),
    ("core::iter::sources::repeat_n", &[("repeat_n", PURE)]),
    ("core::iter::adapters::zip", &[("zip", PURE)]),
    ("core::str::converts", &[("from_utf8", PURE)]),
    ("core::panicking", &[
        ("panic panic_fmt panic_display panic_explicit panic_str_2015 unreachable_display assert_failed \
          assert_matches_failed panic_nounwind", PANIC),
    ]),
    ("std::rt", &[("begin_panic panic_fmt", PANIC)]),
    ("core::intrinsics", &[("unreachable", PANIC)]),
];

/// argot_std: (key, effect). Everything else in argot_std is rejected.
const ARGOT: &[(&str, Option<&str>)] = &[
    ("argot_std::root", Some("root.mint")),
    ("argot_std::Root::table", Some("root.mint")),
    ("argot_std::Root::declass", Some("root.mint")),
    ("argot_std::Root::mem_dir", Some("root.mint")),
    ("argot_std::Dir::read_to_string", Some("fs.read")),
    ("argot_std::Dir::list", Some("fs.read")),
    ("argot_std::Dir::write", Some("fs.write")),
    ("argot_std::Dir::remove", Some("fs.write")),
    ("argot_std::Dir::read_only", None),
    ("argot_std::DirRead::read_to_string", Some("fs.read")),
    ("argot_std::DirRead::list", Some("fs.read")),
    ("argot_std::Net::send", Some("net.send")),
    ("argot_std::Net::sent", Some("net.recv")),
    ("argot_std::Clock::now", Some("clock.now")),
    ("argot_std::Console::println", Some("console.write")),
    ("argot_std::Console::print", Some("console.write")),
    ("argot_std::Console::eprintln", Some("console.err")),
    ("argot_std::Console::read_line", Some("console.read")),
    ("argot_std::Console::read_line_raw", Some("console.read")),
    ("argot_std::Console::read_bytes", Some("console.read")),
    // Minting a `Status` is the effect: it is the only way to one, and a
    // `Status` does something only as the value `main` returns.
    ("argot_std::Exit::ok", Some("proc.exit")),
    ("argot_std::Exit::fail", Some("proc.exit")),
    ("argot_std::Exit::code", Some("proc.exit")),
    ("argot_std::Exit::is_reserved", None),
    ("argot_std::Table::get", Some("table.read")),
    ("argot_std::Table::len", Some("table.read")),
    ("argot_std::Table::insert", Some("table.write")),
    ("argot_std::Table::remove", Some("table.write")),
    ("argot_std::Table::into_read", None),
    ("argot_std::TableRead::get", Some("table.read")),
    ("argot_std::TableRead::len", Some("table.read")),
    ("argot_std::Secret::new", None),
    ("argot_std::Secret::map", None),
    ("argot_std::Secret::declassify", Some("declassify")),
    ("argot_std::Untrusted::new", None),
    ("argot_std::Untrusted::parse", None),
    ("argot_std::par_map", None),
];

/// Effects a capability type can exercise (used for calls through function
/// pointers, and to name the parameter that carries an effect).
pub fn effects_of_cap(name: &str) -> &'static [&'static str] {
    match name {
        "Dir" => &["fs.read", "fs.write"],
        "DirRead" => &["fs.read"],
        "Net" => &["net.send", "net.recv"],
        "Clock" => &["clock.now"],
        "Console" => &["console.write", "console.read", "console.err"],
        "Exit" => &["proc.exit"],
        "Table" => &["table.read", "table.write"],
        "TableRead" => &["table.read"],
        "Declass" => &["declassify"],
        "Root" => &[
            "root.mint", "fs.read", "fs.write", "net.send", "net.recv", "clock.now", "console.write", "console.read",
            "console.err", "proc.exit", "table.read", "table.write", "declassify",
        ],
        _ => &[],
    }
}

fn table() -> &'static BTreeMap<String, Entry> {
    static T: OnceLock<BTreeMap<String, Entry>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = BTreeMap::new();
        for (prefix, groups) in STD {
            for (names, traps) in groups.iter() {
                for n in names.split_whitespace() {
                    m.insert(format!("{}::{}", prefix, n), Entry { traps, effect: None });
                }
            }
        }
        for (k, e) in ARGOT {
            m.insert(k.to_string(), Entry { traps: PURE, effect: *e });
        }
        m
    })
}

pub fn lookup(key: &str) -> Option<Entry> {
    table().get(key).copied()
}

/// Data types (by real path) that may appear in a program. Prefixes ending in
/// `::` admit a whole module of helper types (iterator adaptors and the like).
const TYPES: &[&str] = &[
    "alloc::vec::Vec",
    "alloc::vec::into_iter::",
    "alloc::vec::drain::",
    "alloc::string::String",
    "alloc::string::FromUtf8Error",
    "alloc::string::Drain",
    "alloc::boxed::Box",
    "alloc::alloc::Global",
    "alloc::borrow::Cow",
    "alloc::collections::btree::map::",
    "alloc::collections::btree::set::",
    "alloc::collections::vec_deque::",
    "core::option::",
    "core::result::",
    "core::cmp::Ordering",
    "core::cmp::Reverse",
    "core::ops::range::",
    "core::ops::control_flow::ControlFlow",
    "core::iter::adapters::",
    "core::iter::sources::",
    "core::slice::iter::",
    "core::str::iter::",
    "core::str::pattern::",
    "core::str::error::",
    "core::char::",
    "core::array::iter::",
    "core::array::TryFromSliceError",
    "core::num::error::",
    "core::num::nonzero::",
    "core::convert::Infallible",
    "core::fmt::",
    "core::panic::",
    "core::marker::PhantomData",
];

/// Std types whose operations compare keys with a user-supplied ordering.
pub fn ord_sensitive_type(path: &str) -> bool {
    path.starts_with("alloc::collections::btree::") || path.starts_with("alloc::collections::binary_heap::")
}

pub fn type_allowed(path: &str) -> bool {
    TYPES.iter().any(|t| if t.ends_with("::") { path.starts_with(t) } else { path == *t })
}

/// Removed std areas, with the Argot code and rewrite for each.
pub fn banned(key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let has = |p: &str| key.starts_with(p);
    if has("std::thread::local") {
        return Some(("SUB005", "thread-local state is removed", "pass state as a parameter"));
    }
    if has("std::thread") || has("std::sync::mpsc") || has("std::sync::mpmc") {
        return Some((
            "CONC001",
            "threads are removed; par_map is the only concurrency (rule 5)",
            "let results = par_map(&items, |item| work(item)); results come back in input order",
        ));
    }
    if has("alloc::sync") || has("std::sync") || has("core::sync") || has("alloc::rc") || has("core::cell") {
        return Some((
            "CONC003",
            "no shared mutable state; tasks return values, the parent merges (rule 5)",
            "return a value from each task and fold the results in the parent; use `&mut` for local mutation",
        ));
    }
    if has("std::collections::hash") || has("hashbrown") || has("std::hash") || has("core::hash") {
        return Some((
            "DET001",
            "hash collections are removed: iteration order is not deterministic",
            "use BTreeMap / BTreeSet (same API, ordered)",
        ));
    }
    for p in [
        "std::fs", "std::net", "std::env", "std::process", "std::time", "core::time", "std::io", "std::os", "std::path",
        "std::ffi", "core::ffi", "std::sys", "std::backtrace", "std::random", "core::random",
    ] {
        if has(p) {
            return Some((
                "AMB001",
                "no ambient authority (rule 3)",
                "take a capability parameter from main: dir: &DirRead / &Dir, net: &Net, clock: &Clock, console: &Console (stdin, stdout, stderr), exit: &Exit (exit status: `fn main() -> Status`)",
            ));
        }
    }
    None
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let sub = prev[j - 1] + if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = sub.min(prev[j] + 1).min(cur[j - 1] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

fn short(key: &str) -> String {
    let parts: Vec<&str> = key.split("::").collect();
    if parts.len() >= 2 { parts[parts.len() - 2..].join("::") } else { key.to_string() }
}

/// Hand-written rewrites for the commonest banned std items.
fn curated(key: &str) -> Option<&'static str> {
    let name = key.rsplit("::").next().unwrap_or("");
    Some(match name {
        "leak" | "forget" | "into_raw" => "none: values are always dropped; keep the value owned and pass `&mut`",
        "size_of" | "size_of_val" | "align_of" => "none: layout is not observable",
        "new_pointer" | "addr" | "as_ptr" | "as_mut_ptr" => "none: addresses are not observable; use `{}` or `{:?}`",
        "get_unchecked" | "get_unchecked_mut" => "slice::get",
        "unwrap_unchecked" => "Option::unwrap",
        "catch_unwind" | "resume_unwind" => "none: traps are not recoverable; return Result instead",
        "set_len" | "from_raw_parts" => "Vec::truncate / Vec::resize",
        "reserve" | "reserve_exact" | "shrink_to_fit" => "Vec::with_capacity",
        "transmute" => "none: use `as` for numeric casts or From/TryFrom",
        "type_name" | "type_id" => "none: types are not observable at run time",
        _ => return None,
    })
}

/// The nearest allowed item to a rejected key: same type first, then by name.
pub fn nearest(key: &str) -> String {
    if let Some(c) = curated(key) {
        return c.to_string();
    }
    let (prefix, name) = match key.rfind("::") {
        Some(i) => (&key[..i], &key[i + 2..]),
        None => ("", key),
    };
    let mut best: Option<(usize, &str)> = None;
    for k in table().keys() {
        if let Some(i) = k.rfind("::") {
            if &k[..i] == prefix {
                let d = edit_distance(name, &k[i + 2..]);
                if best.map_or(true, |(bd, _)| d < bd) {
                    best = Some((d, k));
                }
            }
        }
    }
    if best.is_none() {
        for k in table().keys() {
            let kn = k.rsplit("::").next().unwrap_or(k);
            let d = edit_distance(name, kn);
            if best.map_or(true, |(bd, _)| d < bd) {
                best = Some((d, k));
            }
        }
    }
    best.map(|(_, k)| short(k)).unwrap_or_else(|| "none".to_string())
}

/// What a trap kind means, and the standard rewrite.
pub fn trap_rule(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "index" => ("index out of bounds", "use .get(i) / .get_mut(i) and handle None"),
        "overflow" => ("arithmetic overflow", "use checked_add/checked_sub/checked_mul (returns Option), or saturating_* / wrapping_*"),
        "div" => ("division by zero or overflow", "use checked_div / checked_rem and handle None"),
        "unwrap" => ("unwrap/expect on None or Err", "match on the value, or propagate with `?`"),
        "panic" => ("explicit panic or failed assert", "return Option/Result instead of panicking"),
        "arg" => ("argument-dependent panic", "validate the argument first, or use a checked variant"),
        "fnptr" => ("call through a function pointer", "call a named function"),
        "fmt" => (
            "a hand-written fmt impl is formatted here; std panics if it returns Err",
            "derive Debug, or build the string with a function that returns String",
        ),
        "ord" => (
            "a hand-written ordering is used by sort or an ordered collection; std may panic if it is not a total order",
            "derive PartialOrd/Ord, or sort by a derived key",
        ),
        _ => ("trap", "use a checked operation"),
    }
}

/// `argot-rs std <prefix>`: the queryable allowlist.
pub fn list(filter: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (k, e) in table() {
        if filter.is_empty() || k.to_lowercase().contains(&filter.to_lowercase()) {
            let eff = match (e.effect, e.traps.is_empty()) {
                (Some(x), _) => x.to_string(),
                (None, true) => "pure".to_string(),
                (None, false) => format!(
                    "trap({})",
                    e.traps
                        .iter()
                        .map(|t| match *t {
                            "?fmt" => "fmt if a hand-written fmt impl is formatted",
                            "?ord" => "ord if a hand-written ordering is used",
                            t => t,
                        })
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            };
            out.push(format!("{} {}", k, eff));
        }
    }
    out
}

/// Items that the expansions of allowlisted std macros and derives use internally
/// (`vec!` builds its buffer through these; derived `PartialEq` reads discriminants). They are legal only inside such an expansion.
pub fn macro_internal(key: &str) -> bool {
    matches!(
        key,
        "alloc::vec::from_elem_global"
            | "alloc::boxed::Box::new_uninit"
            | "alloc::boxed::box_assume_init_into_vec_unsafe"
            | "alloc::boxed::Box::assume_init"
            | "alloc::boxed::Box::write"
            | "core::mem::maybe_uninit::MaybeUninit::write"
            | "core::intrinsics::discriminant_value"
    )
}

/// Traps of the macro-internal helpers: `vec![x; n]` panics with "capacity
/// overflow" for a large `n`.
pub fn macro_internal_traps(key: &str) -> &'static [&'static str] {
    match key {
        "alloc::vec::from_elem_global" => ARG,
        _ => PURE,
    }
}

pub fn macro_internal_type(path: &str) -> bool {
    // `AssertKind`: the plain enum `assert_eq!` / `assert_ne!` pass to `assert_failed`.
    matches!(path, "core::mem::maybe_uninit::MaybeUninit" | "core::panicking::AssertKind")
}
