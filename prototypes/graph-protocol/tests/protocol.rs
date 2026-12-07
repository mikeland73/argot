//! End-to-end tests: every test works on its own temporary copy of the fixture workspace and
//! drives the real binary. `cargo` must be on PATH (it is under `devbox run -- cargo test`).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Sandbox {
    root: PathBuf,
    ws: PathBuf,
    state: PathBuf,
    cargo: Option<String>,
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == "target" {
            continue;
        }
        let dest = to.join(&name);
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

impl Sandbox {
    fn new(tag: &str) -> Sandbox {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("argot-graph-test-{}-{tag}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let ws = root.join("ws");
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/inventory-service");
        copy_dir(&fixture, &ws);
        Sandbox { state: root.join("state"), ws, root, cargo: None }
    }

    fn run_with(&self, args: &[&str], stdin: &str) -> (String, bool) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_argot-graph"));
        cmd.arg("--ws").arg(&self.ws).args(args);
        cmd.env("ARGOT_STATE_DIR", &self.state);
        cmd.env_remove("ARGOT_READONLY");
        match &self.cargo {
            Some(c) => cmd.env("ARGOT_CARGO", c),
            None => cmd.env_remove("ARGOT_CARGO"),
        };
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (String::from_utf8(out.stdout).unwrap(), out.status.success())
    }

    fn q(&self, record: &str) -> String {
        let args: Vec<&str> = record.split_whitespace().collect();
        self.run_with(&args, "").0
    }

    /// Sends a protocol stream on stdin.
    fn send(&self, stream: &str) -> (String, bool) {
        self.run_with(&[], stream)
    }

    fn guard(&self, def: &str) -> String {
        let card = self.q(&format!("q card {def}"));
        let first = card.lines().next().unwrap_or("").to_string();
        assert!(first.starts_with(&format!("def {def} @")), "unexpected card for {def}: {card}");
        first.rsplit('@').next().unwrap().to_string()
    }

    fn iface_guard(&self, def: &str) -> String {
        let card = self.q(&format!("q card {def}"));
        let facts = card.lines().find(|l| l.starts_with("facts ")).expect("facts line");
        let at = facts.find("iface @").expect("iface guard") + 7;
        facts[at..at + 4].to_string()
    }

    fn q_as(&self, session: &str, record: &str) -> String {
        let mut args = vec!["--session", session];
        args.extend(record.split_whitespace());
        self.run_with(&args, "").0
    }

    fn send_as(&self, session: &str, stream: &str) -> (String, bool) {
        self.run_with(&["--session", session], stream)
    }

    fn append(&self, rel: &str, text: &str) {
        let old = self.read(rel);
        self.write(rel, &format!("{old}{text}"));
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.ws.join(rel)).unwrap()
    }

    fn write(&self, rel: &str, text: &str) {
        fs::write(self.ws.join(rel), text).unwrap();
    }

    fn cargo_check_passes(&self) -> bool {
        Command::new("cargo")
            .args(["check", "--all-targets", "--quiet"])
            .current_dir(&self.ws)
            .output()
            .unwrap()
            .status
            .success()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const TAX_ROUND_DOWN: &str = "/// Tax on an amount, rounded down.
pub fn tax_cents(amount_cents: i64) -> i64 {
    amount_cents * TAX_BASIS_POINTS / 10_000
}
";

#[test]
fn stale_guard_is_rejected() {
    let sb = Sandbox::new("stale");
    let guard = sb.guard("pricing.tax_cents");
    assert_eq!(guard.len(), 4);
    assert!(guard.chars().all(|c| "abcdefghijklmnopqrstuvwxyz234567".contains(c)));

    let patch = format!("patch\nset pricing.tax_cents @{guard}\n{TAX_ROUND_DOWN}commit\n");
    let (out, ok) = sb.send(&patch);
    assert!(ok, "first patch should commit: {out}");
    assert!(out.starts_with("ok c:1\n"), "{out}");
    let after_first = sb.read("src/pricing.rs");
    assert!(after_first.contains("rounded down"));

    // The same guard again is now stale.
    let second = format!("patch\nset pricing.tax_cents @{guard}\npub fn tax_cents(amount_cents: i64) -> i64 {{\n    0\n}}\ncommit\n");
    let (out, ok) = sb.send(&second);
    assert!(!ok);
    assert!(out.contains("err P409 stale-guard def pricing.tax_cents"), "{out}");
    assert!(out.contains("nothing written"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), after_first);

    // A stale guard on one definition rejects the whole multi-definition patch.
    let fresh = sb.guard("pricing.format_cents");
    let multi = format!(
        "patch\nset pricing.format_cents @{fresh}\npub fn format_cents(amount_cents: i64) -> String {{\n    amount_cents.to_string()\n}}\nset pricing.tax_cents @{guard}\n{TAX_ROUND_DOWN}commit\n"
    );
    let (out, ok) = sb.send(&multi);
    assert!(!ok);
    assert!(out.contains("stale-guard"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), after_first, "atomic: no part of the patch may be applied");
}

#[test]
fn stale_guard_after_out_of_band_edit() {
    let sb = Sandbox::new("stale-oob");
    let guard = sb.guard("pricing.tax_cents");
    let edited = sb.read("src/pricing.rs").replace("+ 5_000) / 10_000", "+ 4_999) / 10_000");
    sb.write("src/pricing.rs", &edited);
    let (out, ok) = sb.send(&format!("patch\nset pricing.tax_cents @{guard}\n{TAX_ROUND_DOWN}commit\n"));
    assert!(!ok);
    assert!(out.contains("err P409 stale-guard"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), edited);
}

const SUBTOTAL_NEW_BODY: &str = "/// Sum of discounted line totals for an order.
pub fn order_subtotal(order: &Order, inventory: &Inventory) -> ServiceResult<i64> {
    let mut subtotal = 0;
    for line in &order.lines {
        let item = inventory
            .get(&line.sku)
            .ok_or_else(|| ServiceError::UnknownSku(line.sku.clone()))?;

        let gross = line_total(item.unit_price_cents, line.quantity);
        let percent = bulk_discount_percent(line.quantity);
        subtotal += apply_discount(gross, percent);
    }
    Ok(subtotal)
}
";

/// Makes a cargo wrapper that overwrites a workspace file (once) before running the real cargo:
/// a deterministic stand-in for another writer changing the workspace while the patch is checked.
fn racing_cargo(sb: &Sandbox, rel: &str, replacement: &str) -> String {
    let alt = sb.root.join("replacement.rs");
    fs::write(&alt, replacement).unwrap();
    let script = sb.root.join("racing-cargo.sh");
    let marker = sb.root.join("raced");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nif [ ! -e '{m}' ]; then touch '{m}'; cp '{a}' '{t}'; fi\nexec cargo \"$@\"\n",
            m = marker.display(),
            a = alt.display(),
            t = sb.ws.join(rel).display()
        ),
    )
    .unwrap();
    format!("sh {}", script.display())
}

#[test]
fn write_skew_is_rejected() {
    let mut sb = Sandbox::new("skew");
    let guard = sb.guard("pricing.order_subtotal");
    // Warm the baseline diagnostics so the racing wrapper fires during the post-patch check.
    assert!(sb.q("q check").starts_with("check ok"));

    // While the patch is being checked, another writer changes the signature of a definition
    // the patched function depends on. The patch never touches apply_discount, so its guard
    // cannot catch this; the read set does.
    let original = sb.read("src/pricing.rs");
    let skewed = original.replace(
        "pub fn apply_discount(amount_cents: i64, percent: u32) -> i64 {\n    amount_cents - amount_cents * i64::from(percent) / 100",
        "pub fn apply_discount(amount_cents: i64, percent: u8) -> i64 {\n    amount_cents - amount_cents * i64::from(percent) / 100",
    );
    assert_ne!(original, skewed);
    sb.cargo = Some(racing_cargo(&sb, "src/pricing.rs", &skewed));

    let (out, ok) = sb.send(&format!("patch\nset pricing.order_subtotal @{guard}\n{SUBTOTAL_NEW_BODY}commit\n"));
    assert!(!ok, "{out}");
    assert!(out.contains("err P412 read-set-changed def pricing.apply_discount"), "{out}");
    assert!(out.contains("nothing written"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), skewed, "the patch must not be applied on top of the other writer");
}

#[test]
fn disjoint_concurrent_change_still_commits() {
    let mut sb = Sandbox::new("commute");
    let guard = sb.guard("pricing.order_subtotal");
    assert!(sb.q("q check").starts_with("check ok"));
    // The other writer changes only the body of an unrelated function.
    let original = sb.read("src/pricing.rs");
    let other = original.replace("let absolute = amount_cents.abs();\n    format!(\"{sign}$", "let absolute = amount_cents.abs();\n    // touched by another writer\n    format!(\"{sign}$");
    assert_ne!(original, other);
    sb.cargo = Some(racing_cargo(&sb, "src/pricing.rs", &other));

    let (out, ok) = sb.send(&format!("patch\nset pricing.order_subtotal @{guard}\n{SUBTOTAL_NEW_BODY}commit\n"));
    assert!(ok, "{out}");
    assert!(out.starts_with("ok c:"), "{out}");
    let merged = sb.read("src/pricing.rs");
    assert!(merged.contains("touched by another writer"), "the other writer's edit must survive");
    assert!(merged.contains("let percent = bulk_discount_percent(line.quantity);"), "our edit must be applied");
}

#[test]
fn explicit_read_guard_is_validated() {
    let sb = Sandbox::new("read");
    let guard = sb.guard("pricing.order_subtotal");
    let iface = sb.iface_guard("pricing.apply_discount");
    // The interface the agent read changes before the patch is sent.
    let skewed = sb.read("src/pricing.rs").replace("percent: u32) -> i64 {\n    amount_cents -", "percent: u8) -> i64 {\n    amount_cents -");
    sb.write("src/pricing.rs", &skewed);
    let (out, ok) = sb.send(&format!(
        "patch\nread pricing.apply_discount @{iface}\nset pricing.order_subtotal @{guard}\n{SUBTOTAL_NEW_BODY}commit\n"
    ));
    assert!(!ok);
    assert!(out.contains("err P412 read-set-changed def pricing.apply_discount"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), skewed);
}

#[test]
fn body_only_edit_keeps_interface_hash() {
    let sb = Sandbox::new("iface");
    let guard = sb.guard("pricing.tax_cents");
    let iface = sb.iface_guard("pricing.tax_cents");
    let (out, ok) = sb.send(&format!(
        "patch\nset pricing.tax_cents @{guard}\n/// Tax on an amount, rounded half up to the nearest cent.\npub fn tax_cents(amount_cents: i64) -> i64 {{\n    let scaled = amount_cents * TAX_BASIS_POINTS;\n    (scaled + 5_000) / 10_000\n}}\ncommit\n"
    ));
    assert!(ok, "{out}");
    assert!(out.contains("delta interface none changed"), "{out}");
    assert!(out.contains("delta dependents 0 rechecked"), "{out}");
    assert_ne!(sb.guard("pricing.tax_cents"), guard, "the body hash must change");
    assert_eq!(sb.iface_guard("pricing.tax_cents"), iface, "the interface hash must not change");

    // Formatting-only and comment-only changes inside the body do not change the interface either,
    // and a signature change does.
    let guard = sb.guard("service.reserve_lines");
    let iface = sb.iface_guard("service.reserve_lines");
    let text = sb.read("src/service.rs").replace(
        "fn reserve_lines(inventory: &mut Inventory, lines: &[(String, u32)]) -> ServiceResult<()> {",
        "fn reserve_lines(inventory: &mut Inventory, lines: &[(String, u32)]) -> Result<(), crate::error::ServiceError> {",
    );
    sb.write("src/service.rs", &text);
    assert_ne!(sb.guard("service.reserve_lines"), guard);
    assert_ne!(sb.iface_guard("service.reserve_lines"), iface);
    let check = sb.q("q check");
    assert!(check.contains("delta interface service.reserve_lines changed"), "{check}");
    assert!(check.contains("delta dependents 1 rechecked"), "{check}");
}

#[test]
fn rename_updates_call_sites_and_compiles() {
    let sb = Sandbox::new("rename");
    let (out, ok) = sb.send("patch\nrename pricing.line_total pricing.gross_line_total\ncommit\n");
    assert!(ok, "{out}");
    assert!(out.contains("delta renamed pricing.line_total -> pricing.gross_line_total sites 5 files 2"), "{out}");
    let pricing = sb.read("src/pricing.rs");
    assert!(pricing.contains("pub fn gross_line_total("));
    assert!(pricing.contains("let gross = gross_line_total(item.unit_price_cents, line.quantity);"));
    assert!(pricing.contains("assert_eq!(gross_line_total(25, 4), 100);"), "call inside a macro");
    let flow = sb.read("tests/flow.rs");
    assert!(flow.contains("use inventory_service::pricing::{format_cents, gross_line_total};"));
    assert!(flow.contains("assert_eq!(gross_line_total(25, 300), 7500);"));
    // The near-duplicate distractor is left alone.
    assert!(sb.read("src/reports.rs").contains("pub fn line_total_cents("));
    assert!(sb.cargo_check_passes());
    assert!(sb.q("q card pricing.line_total").starts_with("err Q404"));
    assert!(sb.q("q facts callers:pricing.gross_line_total").contains("resolved 3 ambiguous 0"));

    // A type used in six files, plus a constant read through an inline format argument.
    let (out, ok) = sb.send("patch\nrename model.Order model.PurchaseOrder\nrename VERSION SERVICE_VERSION\ncommit\n");
    assert!(ok, "{out}");
    assert!(sb.read("src/main.rs").contains("{SERVICE_VERSION}"));
    assert!(sb.read("src/model.rs").contains("impl PurchaseOrder {"));
    assert!(sb.read("src/model.rs").contains("pub enum OrderStatus"), "OrderStatus is a different name");
    assert!(sb.cargo_check_passes());
    assert!(sb.q("q card model.PurchaseOrder.total_units").starts_with("def model.PurchaseOrder.total_units @"));
}

#[test]
fn rename_reports_ambiguous_sites_instead_of_guessing() {
    let sb = Sandbox::new("rename-amb");
    let before = sb.read("src/storage.rs");
    // Three types have a `total_units` method; two call sites have receivers of unknown type.
    let (out, ok) = sb.send("patch\nrename storage.Inventory.total_units storage.Inventory.unit_count\ncommit\n");
    assert!(!ok, "{out}");
    assert!(out.contains("rejected P500 build-failed"), "{out}");
    assert!(out.contains("warn R010 ambiguous-site def service.tests.loads_stock"), "{out}");
    assert!(out.contains("diag E0599 unknown-method error def service.tests.loads_stock"), "{out}");
    assert_eq!(sb.read("src/storage.rs"), before);
}

#[test]
fn broken_build_rolls_back_unless_allowed() {
    let sb = Sandbox::new("rollback");
    let before_pricing = sb.read("src/pricing.rs");
    let before_reports = sb.read("src/reports.rs");
    let g1 = sb.guard("pricing.tax_cents");
    let g2 = sb.guard("reports.format_money");
    // Two definitions in two files; the first one is fine on its own, the second breaks callers.
    let patch = format!(
        "set reports.format_money @{g2}\npub fn format_money(amount_cents: i64) -> String {{\n    amount_cents.to_string()\n}}\nset pricing.tax_cents @{g1}\npub fn tax_cents(amount_cents: i64, rate: i64) -> i64 {{\n    amount_cents * rate / 10_000\n}}\ncommit\n"
    );
    let (out, ok) = sb.send(&format!("patch\n{patch}"));
    assert!(!ok);
    assert!(out.starts_with("rejected P500 build-failed; rolled back, nothing written\n"), "{out}");
    assert!(out.contains("delta interface pricing.tax_cents changed"), "{out}");
    assert!(out.contains("delta dependents 2 rechecked"), "{out}");
    assert!(out.contains("diag E0061 wrong-arg-count error def pricing.order_total\nat stmt 2 expr tax_cents\n"), "{out}");
    assert!(!out.contains("src/pricing.rs"), "diagnostics are addressed by definition, not by file: {out}");
    assert_eq!(sb.read("src/pricing.rs"), before_pricing);
    assert_eq!(sb.read("src/reports.rs"), before_reports);

    // dryrun reports the same and writes nothing.
    let (dry, ok) = sb.send(&format!("dryrun\n{patch}"));
    assert!(!ok);
    assert!(dry.starts_with("rejected dryrun build-failed"), "{dry}");
    assert!(dry.contains("diag E0061"));
    assert_eq!(sb.read("src/pricing.rs"), before_pricing);

    // With --allow-broken the same patch is applied and flagged.
    let (out, ok) = sb.run_with(&["--allow-broken"], &format!("patch\n{patch}"));
    assert!(ok, "{out}");
    assert!(out.starts_with("ok c:1 broken\n"), "{out}");
    assert!(sb.read("src/pricing.rs").contains("rate: i64"));
    assert!(sb.read("src/reports.rs").contains("amount_cents.to_string()"));
    assert!(sb.q("q check").starts_with("check failed"));
}

#[test]
fn dryrun_writes_nothing() {
    let sb = Sandbox::new("dryrun");
    let before = sb.read("src/pricing.rs");
    let guard = sb.guard("pricing.tax_cents");
    let (out, ok) = sb.send(&format!("dryrun\nset pricing.tax_cents @{guard}\n{TAX_ROUND_DOWN}commit\n"));
    assert!(ok, "{out}");
    assert!(out.starts_with("ok dryrun; nothing written\n"), "{out}");
    assert!(out.contains("delta interface none changed"));
    assert_eq!(sb.read("src/pricing.rs"), before);
    assert_eq!(sb.guard("pricing.tax_cents"), guard);
}

#[test]
fn framing_and_incomplete_patches() {
    let sb = Sandbox::new("framing");
    let before = sb.read("src/pricing.rs");
    let guard = sb.guard("pricing.format_cents");
    // Blank lines, braces inside strings and comments, and an indented block are all one record.
    let body = "    /// Formats cents as dollars.\n    pub fn format_cents(amount_cents: i64) -> String {\n\n        // a stray } in a comment\n        let open = \"{\";\n\n        let _ = open;\n        format!(\"${}.{:02}\", amount_cents / 100, amount_cents % 100)\n    }\n";
    // No commit line: a truncated patch must not be applied.
    let (out, ok) = sb.send(&format!("patch\nset pricing.format_cents @{guard}\n{body}"));
    assert!(!ok);
    assert!(out.contains("err P400 missing-commit"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), before);
    // Body cut off mid-function.
    let (out, ok) = sb.send(&format!("patch\nset pricing.format_cents @{guard}\npub fn format_cents(amount_cents: i64) -> String {{\n    let a = 1;\n"));
    assert!(!ok);
    assert!(out.contains("err P400"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), before);

    let (out, ok) = sb.send(&format!("patch\nset pricing.format_cents @{guard}\n{body}commit\n"));
    assert!(ok, "{out}");
    let after = sb.read("src/pricing.rs");
    assert!(after.contains("\n/// Formats cents as dollars.\npub fn format_cents(amount_cents: i64) -> String {\n\n    // a stray } in a comment\n"), "{after}");

    // New definitions and deletion.
    let (out, ok) = sb.send(
        "patch\nset pricing.half @new\n/// Half of an amount.\npub fn half(amount_cents: i64) -> i64 {\n    amount_cents / 2\n}\nset storage.Inventory.sku_count @new\npub fn sku_count(&self) -> usize {\n    self.items.len()\n}\ncommit\n",
    );
    assert!(ok, "{out}");
    assert!(out.contains("delta added pricing.half"), "{out}");
    assert!(out.contains("delta added storage.Inventory.sku_count"), "{out}");
    assert!(sb.read("src/storage.rs").contains("    pub fn sku_count(&self) -> usize {\n        self.items.len()\n    }\n}"));
    let half = sb.guard("pricing.half");
    let (out, ok) = sb.send(&format!("patch\ndel pricing.half @{half}\ncommit\n"));
    assert!(ok, "{out}");
    assert!(out.contains("delta removed pricing.half"), "{out}");
    assert!(sb.q("q card pricing.half").starts_with("err Q404"));

    // The text must define the addressed definition.
    let guard = sb.guard("pricing.tax_cents");
    let (out, ok) = sb.send(&format!("patch\nset pricing.tax_cents @{guard}\npub fn tax(amount_cents: i64) -> i64 {{\n    0\n}}\ncommit\n"));
    assert!(!ok);
    assert!(out.contains("err P422 name-mismatch"), "{out}");
}

const QUERIES: &[&str] = &[
    "q index",
    "q index ns:pricing",
    "q specs ns:storage",
    "q specs ns:model",
    "q slice pricing.order_total depth 2",
    "q slice service.place_order depth 1",
    "q slice reports.daily_summary depth 3",
    "q facts callers:pricing.line_total",
    "q facts callers:storage.Inventory.total_units",
    "q facts callers:model.Order",
    "q facts callees:service.place_order",
    "q facts callees:pricing.apply_rules",
    "q grep line_total",
    "q grep quantity ns:validate",
    "q card pricing.PriceRule",
    "q card storage.Inventory.reserve",
    "q check",
];

#[test]
fn budgets_truncate_explicitly() {
    let sb = Sandbox::new("budget");
    for query in QUERIES {
        let full = sb.q(&format!("{query} budget 100000"));
        assert!(!full.contains("\ntruncated "), "{query} should fit in a large budget:\n{full}");
        assert!(!full.starts_with("err"), "{query}: {full}");
        for budget in [60usize, 120, 300] {
            let out = sb.q(&format!("{query} budget {budget}"));
            assert!(out.len() <= budget * 4, "{query} budget {budget}: {} bytes", out.len());
            if full.len() > budget * 4 {
                let last = out.lines().last().unwrap_or("");
                assert!(
                    out.lines().any(|l| l.starts_with("truncated ")),
                    "{query} budget {budget} must carry a truncation marker, got:\n{out}"
                );
                assert!(last.starts_with("truncated "), "{query} budget {budget}: marker must be last: {last}");
            } else {
                assert_eq!(out, full, "{query} fits in {budget} tokens and must be unchanged");
            }
        }
    }
    // The marker says how much was left out.
    let out = sb.q("q index budget 150");
    let marker = out.lines().last().unwrap();
    assert!(marker.starts_with("truncated shown ") && marker.contains(" records; budget 150 tokens"), "{marker}");
    // A truncated slice still starts with the target, cut at a line boundary.
    let slice = sb.q("q slice service.place_order depth 2 budget 60");
    assert!(slice.starts_with("def service.place_order @"), "{slice}");
    assert!(slice.contains("truncated body service.place_order shown "), "{slice}");
    // No default-budget query is silently unbounded.
    let default = sb.q("q specs");
    assert!(default.len() <= 2000 * 4);
    assert!(default.lines().last().unwrap().starts_with("truncated "));
}

#[test]
fn index_refreshes_after_out_of_band_edit() {
    let sb = Sandbox::new("refresh");
    let guard = sb.guard("pricing.tax_cents");
    let callers = sb.q("q facts callers:pricing.format_cents");
    assert!(callers.contains("resolved 3 ambiguous 0"), "{callers}");
    assert!(sb.q("q card pricing.rounding_mode").starts_with("err Q404"));

    // Edit files with ordinary tools: change a body, add a function, add a caller elsewhere.
    let pricing = sb.read("src/pricing.rs").replace("+ 5_000) / 10_000", "+ 4_999) / 10_000")
        + "\n/// Name of the rounding rule.\npub fn rounding_mode() -> &'static str {\n    \"half-up\"\n}\n";
    sb.write("src/pricing.rs", &pricing);
    let reports = sb.read("src/reports.rs")
        + "\npub fn tiny_report(amount_cents: i64) -> String {\n    crate::pricing::format_cents(amount_cents)\n}\n";
    sb.write("src/reports.rs", &reports);

    assert_ne!(sb.guard("pricing.tax_cents"), guard);
    assert!(sb.q("q card pricing.rounding_mode").contains("pub fn rounding_mode() -> &'static str"));
    let callers = sb.q("q facts callers:pricing.format_cents");
    assert!(callers.contains("resolved 4 ambiguous 0"), "{callers}");
    assert!(callers.contains("caller reports.tiny_report calls sites 1 stmt 1"), "{callers}");
    assert!(sb.q("q grep half-up").contains("hit pricing.rounding_mode +2: \"half-up\""));
    let check = sb.q("q check");
    assert!(check.contains("delta added pricing.rounding_mode"), "{check}");
    assert!(check.contains("delta body pricing.tax_cents changed"), "{check}");

    // A file that stops parsing is still indexed (tree-sitter recovers) and check reports it.
    sb.write("src/reports.rs", &(reports + "\npub fn broken( {\n"));
    let card = sb.q("q card pricing.rounding_mode");
    assert!(card.starts_with("warn parse-error ns reports "), "{card}");
    assert!(card.contains("\ndef pricing.rounding_mode @"), "{card}");
    let check = sb.q("q check");
    assert!(check.starts_with("check failed"), "{check}");
    assert!(check.contains("diag E0000 syntax-or-other error"), "{check}");

    // Deleting a file removes its definitions.
    fs::remove_file(sb.ws.join("tests/flow.rs")).unwrap();
    assert!(sb.q("q card tests.flow.order_flow").contains("err Q404 unknown-def"));
}

#[test]
fn reruns_are_byte_identical() {
    let sb = Sandbox::new("rerun");
    let mut first: Vec<String> = Vec::new();
    for query in QUERIES {
        // cold index for the first query, warm afterwards
        first.push(sb.q(query));
    }
    for (query, expected) in QUERIES.iter().zip(&first) {
        for _ in 0..2 {
            assert_eq!(&sb.q(query), expected, "{query} changed between reruns");
        }
        assert_eq!(&sb.q(&format!("{query} budget 200")), &sb.q(&format!("{query} budget 200")), "{query} budget 200");
    }
    // A second copy of the same sources with its own empty state gives the same bytes.
    let other = Sandbox::new("rerun-b");
    for (query, expected) in QUERIES.iter().zip(&first) {
        assert_eq!(&other.q(query), expected, "{query} differs between two copies of the same sources");
    }
    // Several records in one stream give the concatenation.
    let (stream, ok) = sb.send("q index ns:pricing\n\n  q card pricing.PriceRule\n");
    assert!(ok);
    assert_eq!(stream, format!("{}{}", sb.q("q index ns:pricing"), sb.q("q card pricing.PriceRule")));
}

#[test]
fn files_arm_is_read_only_and_shows_locations() {
    let sb = Sandbox::new("files-arm");
    let guard = sb.guard("pricing.tax_cents");
    let (card, ok) = sb.run_with(&["--read-only", "q", "card", "pricing.tax_cents"], "");
    assert!(ok);
    assert!(card.starts_with(&format!("def pricing.tax_cents @{guard} src/pricing.rs:44-47\n")), "{card}");
    let before = sb.read("src/pricing.rs");
    let (out, ok) = sb.run_with(&["--read-only"], &format!("patch\nset pricing.tax_cents @{guard}\n{TAX_ROUND_DOWN}commit\n"));
    assert!(!ok);
    assert!(out.contains("err P403 read-only"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), before);
    // The graph arm shows no file paths.
    assert!(!sb.q("q slice pricing.order_total depth 2").contains("src/"));
    // Ambiguity is stated, not guessed.
    let slice = sb.q("q slice pricing.apply_rules depth 1");
    assert!(slice.contains("ambiguous stmt 2 .adjust() candidates pricing.LoyaltyRule.PriceRule.adjust pricing.PriceRule.adjust pricing.VolumeRule.PriceRule.adjust"), "{slice}");
}

// ---------------------------------------------------------------------------------------------
// Regression tests for the adversarial review. Each one is a reproduced defect.
// ---------------------------------------------------------------------------------------------

/// Review 1: `likely` (by-name) method sites were rewritten, changing `str::starts_with` calls.
#[test]
fn review_likely_sites_are_never_renamed() {
    let sb = Sandbox::new("rv-likely");
    let (out, ok) = sb.send(
        "patch\nset model.Order.starts_with @new\n/// True when the customer name starts with the prefix.\npub fn starts_with(&self, prefix: char) -> bool {\n    self.customer.chars().next() == Some(prefix)\n}\ncommit\n",
    );
    assert!(ok, "{out}");
    let facts = sb.q("q facts callers:model.Order.starts_with");
    assert!(facts.starts_with("facts callers:model.Order.starts_with resolved 0 ambiguous 0 likely 2"), "{facts}");
    let service = sb.read("src/service.rs");
    let validate = sb.read("src/validate.rs");
    let (out, ok) = sb.send("patch\nrename model.Order.starts_with model.Order.begins_with_char\ncommit\n");
    assert!(ok, "{out}");
    assert!(out.contains("sites 1 files 1"), "{out}");
    assert!(out.contains("warn R010 ambiguous-site def service.load_inventory stmt 2 .starts_with() not renamed (likely or-external)"), "{out}");
    assert!(out.contains("warn R010 ambiguous-site def validate.parse_quantity_strict"), "{out}");
    assert_eq!(sb.read("src/service.rs"), service, "std calls must be untouched");
    assert_eq!(sb.read("src/validate.rs"), validate, "std calls must be untouched");
    assert!(sb.read("src/model.rs").contains("pub fn begins_with_char(&self, prefix: char)"));
}

/// Review 2: renaming onto a name bound by a closure or a module-local fn redirected calls.
#[test]
fn review_rename_onto_a_name_in_use_is_refused() {
    let sb = Sandbox::new("rv-capture");
    sb.append(
        "src/pricing.rs",
        "\n/// Tax plus a doubled surcharge.\npub fn taxed_twice(amount: i64) -> i64 {\n    let surcharge = |x: i64| x * 2;\n    surcharge(amount) + tax_cents(amount)\n}\n",
    );
    sb.append(
        "src/reports.rs",
        "\nmod helper {\n    use crate::pricing::*;\n\n    fn levy(x: i64) -> i64 {\n        x + 1\n    }\n\n    pub fn with_tax(x: i64) -> i64 {\n        levy(x) + tax_cents(x)\n    }\n}\n\npub fn with_tax(x: i64) -> i64 {\n    helper::with_tax(x)\n}\n",
    );
    let pricing = sb.read("src/pricing.rs");
    let reports = sb.read("src/reports.rs");
    for target in ["surcharge", "levy"] {
        let (out, ok) = sb.send(&format!("patch\nrename pricing.tax_cents pricing.{target}\ncommit\n"));
        assert!(!ok, "{out}");
        assert!(out.contains(&format!("err P409 name-in-use rename pricing.tax_cents pricing.{target}")), "{out}");
        assert!(out.contains("nothing written"), "{out}");
    }
    // a method must not take a name that is already called with method syntax anywhere
    let (out, ok) = sb.send("patch\nrename storage.Inventory.total_units storage.Inventory.trim\ncommit\n");
    assert!(!ok && out.contains("err P409 name-in-use"), "{out}");
    assert_eq!(sb.read("src/pricing.rs"), pricing);
    assert_eq!(sb.read("src/reports.rs"), reports);
    // an unused name still works, also through the glob import in the nested module
    let (out, ok) = sb.send("patch\nrename pricing.tax_cents pricing.sales_tax_cents\ncommit\n");
    assert!(ok, "{out}");
    assert!(sb.read("src/pricing.rs").contains("surcharge(amount) + sales_tax_cents(amount)"));
    assert!(sb.read("src/reports.rs").contains("levy(x) + sales_tax_cents(x)"));
    assert!(sb.cargo_check_passes());
}

const BLOCK_USE_FIXTURE: &str = "
use crate::pricing::line_total;

pub fn fee_line(unit: i64, q: u32) -> i64 {
    use crate::validate::line_total;
    line_total(unit, q)
}

pub fn plain_line(unit: i64, q: u32) -> i64 {
    line_total(unit, q)
}

pub fn is_placeholder(s: &str) -> bool {
    matches!(s, \"{line_total}\")
}

pub fn shadow_line(unit: i64, q: u32) -> i64 {
    let line_total = |a: i64, b: u32| a + b as i64;
    line_total(unit, q)
}

pub fn nested_line(unit: i64, q: u32) -> i64 {
    fn line_total(a: i64, b: u32) -> i64 {
        a - b as i64
    }
    line_total(unit, q)
}

pub fn label() -> String {
    let line_total = 3;
    format!(\"{line_total}\")
}
";

fn block_use_sandbox(tag: &str) -> Sandbox {
    let sb = Sandbox::new(tag);
    sb.append(
        "src/validate.rs",
        "\n/// Line total including a fixed handling fee.\npub fn line_total(unit_price_cents: i64, quantity: u32) -> i64 {\n    unit_price_cents * quantity as i64 + 50\n}\n",
    );
    sb.append("src/reports.rs", BLOCK_USE_FIXTURE);
    sb
}

/// Review 3: a block-scoped `use` was ignored, so the call was attributed to (and renamed
/// with) the wrong same-named function. Also covers locals and nested items of the same name.
#[test]
fn review_block_scoped_use_and_local_shadowing() {
    let sb = block_use_sandbox("rv-blockuse");
    let callers = sb.q("q facts callers:validate.line_total");
    assert!(callers.contains("caller reports.fee_line calls"), "{callers}");
    let callees = sb.q("q facts callees:reports.fee_line");
    assert!(callees.contains("callee validate.line_total calls"), "{callees}");
    assert!(!callees.contains("pricing.line_total"), "{callees}");
    let callers = sb.q("q facts callers:pricing.line_total");
    assert!(callers.contains("caller reports.plain_line calls sites 1 stmt 1"), "{callers}");
    assert!(!callers.contains("reports.fee_line"), "{callers}");
    assert!(callers.contains("caller? reports.shadow_line sites 1 stmt 2 ambiguous line_total candidates pricing.line_total or-local"), "{callers}");
    assert!(callers.contains("caller? reports.nested_line"), "{callers}");
    assert!(callers.contains("caller? reports.label"), "{callers}");

    let (out, ok) = sb.send("patch\nrename pricing.line_total pricing.gross_line_total\ncommit\n");
    assert!(ok, "{out}");
    assert!(out.contains("warn R010 ambiguous-site def reports.shadow_line stmt 2 line_total not renamed (ambiguous or-local)"), "{out}");
    assert!(out.contains("touched reports.plain_line @"), "{out}");
    let reports = sb.read("src/reports.rs");
    assert!(reports.contains("use crate::pricing::gross_line_total;"), "{reports}");
    assert!(reports.contains("    use crate::validate::line_total;\n    line_total(unit, q)\n"), "fee_line must keep calling validate's function: {reports}");
    assert!(reports.contains("pub fn plain_line(unit: i64, q: u32) -> i64 {\n    gross_line_total(unit, q)"), "{reports}");
    assert!(reports.contains("let line_total = |a: i64, b: u32| a + b as i64;\n    line_total(unit, q)"), "{reports}");
    assert!(reports.contains("    }\n    line_total(unit, q)\n}\n\npub fn label"), "nested fn call untouched: {reports}");
    assert!(reports.contains("format!(\"{line_total}\")"), "{reports}");
    assert!(sb.cargo_check_passes());

    // renaming the function the block `use` really names rewrites the use and the call
    let (out, ok) = sb.send("patch\nrename validate.line_total validate.fee_line_total\ncommit\n");
    assert!(ok, "{out}");
    let reports = sb.read("src/reports.rs");
    assert!(reports.contains("    use crate::validate::fee_line_total;\n    fee_line_total(unit, q)\n"), "{reports}");
    assert!(sb.cargo_check_passes());
}

/// Review 4: `{name}` inside a string passed to a non-format macro was rewritten.
#[test]
fn review_string_literals_outside_format_macros_are_data() {
    let sb = block_use_sandbox("rv-string");
    let callers = sb.q("q facts callers:pricing.line_total");
    assert!(!callers.contains("reports.is_placeholder"), "{callers}");
    let (out, ok) = sb.send("patch\nrename pricing.line_total pricing.gross_line_total\ncommit\n");
    assert!(ok, "{out}");
    assert!(sb.read("src/reports.rs").contains("matches!(s, \"{line_total}\")"));
    // a real inline format argument is still a reference (constant in `println!`)
    let (out, ok) = sb.send("patch\nrename VERSION SERVICE_VERSION\ncommit\n");
    assert!(ok, "{out}");
    assert!(sb.read("src/main.rs").contains("{SERVICE_VERSION}"));
}

/// Review 5: `set` on an impl accepted the text of a different impl and deleted a trait impl.
#[test]
fn review_impl_set_must_define_the_same_impl() {
    let sb = Sandbox::new("rv-impl");
    let before = sb.read("src/error.rs");
    let g = sb.guard("error.ServiceError.impl.Error");
    let (out, ok) = sb.send(&format!(
        "patch\nset error.ServiceError.impl.Error @{g}\nimpl ServiceError {{\n    pub fn code(&self) -> u32 {{ 7 }}\n}}\ncommit\n"
    ));
    assert!(!ok, "{out}");
    assert!(out.contains("err P422 name-mismatch def error.ServiceError.impl.Error is a impl but the new text defines impl ServiceError.impl"), "{out}");
    assert_eq!(sb.read("src/error.rs"), before);
    // the same impl is accepted; adding a member is never reported as "none changed"
    let g = sb.guard("model.Order.impl");
    let text = sb.q("q slice model.Order.impl depth 0 budget 4000");
    let body: String = text.lines().skip(1).collect::<Vec<_>>().join("\n");
    let close = body.rfind('}').unwrap();
    let new_body = format!("{}    pub fn code(&self) -> u32 {{\n        7\n    }}\n}}", &body[..close]);
    let (out, ok) = sb.send(&format!("patch\nset model.Order.impl @{g}\n{new_body}\ncommit\n"));
    assert!(ok, "{out}");
    assert!(out.contains("delta added model.Order.code"), "{out}");
    assert!(!out.contains("none changed"), "{out}");
}

/// Review 6: `set` on an indented definition re-indented the inside of a multi-line string.
#[test]
fn review_multiline_strings_survive_set_byte_for_byte() {
    let sb = Sandbox::new("rv-string-indent");
    let g = sb.guard("storage.Inventory.len");
    let (out, ok) = sb.send(&format!(
        "patch\nset storage.Inventory.len @{g}\n/// Number of distinct skus.\npub fn len(&self) -> usize {{\n    let banner = \"line one\nline two\";\n    let raw = r#\"a\n  b\"#;\n    assert_eq!(banner.len(), 17);\n    assert_eq!(raw.len(), 5);\n    self.items.len()\n}}\ncommit\n"
    ));
    assert!(ok, "{out}");
    let storage = sb.read("src/storage.rs");
    assert!(storage.contains("        let banner = \"line one\nline two\";\n        let raw = r#\"a\n  b\"#;\n        assert_eq!"), "{storage}");
    // what the tool shows is what it accepts back: the slice round-trips unchanged
    let slice = sb.q("q slice storage.Inventory.len depth 0");
    assert!(slice.contains("    let banner = \"line one\nline two\";\n    let raw = r#\"a\n  b\"#;\n"), "{slice}");
    let g2 = slice.lines().next().unwrap().rsplit('@').next().unwrap().to_string();
    let body: String = slice.lines().skip(1).take_while(|l| !l.starts_with("ambiguous ")).collect::<Vec<_>>().join("\n");
    let (out, ok) = sb.send(&format!("patch\nset storage.Inventory.len @{g2}\n{body}\ncommit\n"));
    assert!(ok, "{out}");
    assert_eq!(sb.read("src/storage.rs"), storage);
}

const PARSE_ERROR_WITH_FIELD: &str = "/// Builds a parse error with a field name for context.
pub fn parse_error(raw: &str, field: &str) -> ServiceError {
    ServiceError::Parse(format!(\"bad {field}: {raw:?}\"))
}
";

const STRICT_OLD_ORDER: &str = "/// Strict variant used by the importer: also rejects a leading plus sign and zero.
pub fn parse_quantity_strict(raw: &str) -> ServiceResult<u32> {
    let text = raw.trim();
    if text.starts_with('+') {
        return Err(crate::error::parse_error(\"quantity\", raw));
    }
    let quantity: u32 = text.parse().map_err(|_| invalid(\"quantity is not a number\"))?;
    validate_quantity(quantity)?;
    Ok(quantity)
}
";

/// Review 7: two patches prepared against the same base; the second relied on an interface
/// the first one changed, and was accepted because no `read` line was sent.
#[test]
fn review_write_skew_across_invocations_is_rejected() {
    let sb = Sandbox::new("rv-skew");
    // both guards are read at the base (the cards also show parse_error's interface)
    let ga = sb.guard("error.parse_error");
    let gb = sb.guard("validate.parse_quantity_strict");
    let (out, ok) = sb.send(&format!("patch\nset error.parse_error @{ga}\n{PARSE_ERROR_WITH_FIELD}commit\n"));
    assert!(ok, "{out}");
    assert!(out.contains("delta interface error.parse_error changed iface @"), "{out}");
    let before = sb.read("src/validate.rs");
    let patch_b = format!("patch\nset validate.parse_quantity_strict @{gb}\n{STRICT_OLD_ORDER}commit\n");
    let (out, ok) = sb.send(&patch_b);
    assert!(!ok, "{out}");
    assert!(out.contains("err P412 read-set-changed def error.parse_error interface changed since this session last read it"), "{out}");
    assert!(out.contains("rejected P412 read-set-changed; nothing written"), "{out}");
    assert_eq!(sb.read("src/validate.rs"), before);
    // dryrun reports the same
    let (out, ok) = sb.send(&patch_b.replacen("patch", "dryrun", 1));
    assert!(!ok && out.contains("err P412"), "{out}");
    // once the session has re-read the changed interface, the decision is the agent's again
    assert!(sb.q("q card error.parse_error").contains("field: &str"));
    let (out, ok) = sb.send(&patch_b);
    assert!(ok, "{out}");
}

/// Review 7, two agents: read sets are per session.
#[test]
fn review_write_skew_between_sessions_is_rejected() {
    let sb = Sandbox::new("rv-skew-sessions");
    let card = sb.q_as("alice", "q card error.parse_error");
    let ga = card.lines().next().unwrap().rsplit('@').next().unwrap().to_string();
    // bob reads the function he will edit and, in an index, the signature he will call
    let slice = sb.q_as("bob", "q slice validate.parse_quantity_strict depth 1");
    let gb = slice.lines().next().unwrap().rsplit('@').next().unwrap().to_string();
    assert!(sb.q_as("bob", "q index ns:error").contains("pub fn parse_error(field: &str, raw: &str)"));
    let (out, ok) = sb.send_as("alice", &format!("patch\nset error.parse_error @{ga}\n{PARSE_ERROR_WITH_FIELD}commit\n"));
    assert!(ok, "{out}");
    let patch_b = format!("patch\nset validate.parse_quantity_strict @{gb}\n{STRICT_OLD_ORDER}commit\n");
    let (out, ok) = sb.send_as("bob", &patch_b);
    assert!(!ok && out.contains("err P412 read-set-changed def error.parse_error"), "{out}");
    // an explicit `read` with the current interface guard asserts the new interface is known
    let ig = sb.iface_guard("error.parse_error");
    let with_read = patch_b.replace("commit\n", &format!("read error.parse_error @{ig}\ncommit\n"));
    let (out, ok) = sb.send_as("carol", &with_read);
    assert!(ok, "{out}");
}

/// Review (major): a file with a syntax error silently lost definitions from the answers.
#[test]
fn review_parse_errors_are_announced_in_every_answer() {
    let sb = Sandbox::new("rv-parse");
    let pricing = sb.read("src/pricing.rs");
    let at = pricing.find("pub fn bulk_discount_percent").unwrap();
    let close = at + pricing[at..].find("\n}\n").unwrap();
    sb.write("src/pricing.rs", &format!("{}{}", &pricing[..close + 1], &pricing[close + 3..]));
    for q in ["q index ns:pricing", "q card pricing.apply_discount", "q card pricing.bulk_discount_percent", "q facts callers:pricing.tax_cents", "q grep bulk_discount_percent", "q specs ns:model", "q slice pricing.order_total"] {
        let out = sb.q(q);
        assert!(out.starts_with("warn parse-error ns pricing has "), "{q}: {out}");
    }
    // the warning survives the smallest budget, inside the budget
    let out = sb.q("q index budget 1");
    assert!(out.starts_with("warn parse-error"), "{out}");
    assert!(out.len() <= 160, "{out}");
    // references cannot be trusted, so rename refuses
    let (out, ok) = sb.send("patch\nrename model.Order model.PurchaseOrder\ncommit\n");
    assert!(!ok && out.contains("err P422 parse-error rename"), "{out}");
}

/// Review (minor): a one-line `set` smuggled an inline module past the one-definition check.
#[test]
fn review_set_text_must_be_exactly_one_item() {
    let sb = Sandbox::new("rv-smuggle");
    let g = sb.guard("pricing.tax_cents");
    let (out, ok) = sb.send(&format!(
        "dryrun\nset pricing.tax_cents @{g}\npub fn tax_cents(amount_cents: i64) -> i64 {{ (amount_cents * TAX_BASIS_POINTS + 5_000) / 10_000 }} pub mod smuggled {{ pub fn hidden() {{}} pub struct Thing; }}\ncommit\n"
    ));
    assert!(!ok, "{out}");
    assert!(out.contains("err P422 not-one-definition def pricing.tax_cents the new text holds 2 top-level items"), "{out}");
}

/// Review (minor): "output never exceeds the budget" was false for small budgets.
#[test]
fn review_output_never_exceeds_the_budget() {
    let sb = Sandbox::new("rv-budget");
    let queries = [
        "q index",
        "q index ns:pricing",
        "q specs ns:pricing",
        "q card pricing.order_total",
        "q card storage.Inventory.impl",
        "q slice pricing.order_total depth 2",
        "q facts callers:model.Order",
        "q facts callees:service.reserve_lines",
        "q grep fn",
    ];
    for q in queries {
        let full = sb.q(&format!("{q} budget 100000"));
        assert!(!full.contains("truncated"), "{q}");
        for budget in [0usize, 1, 5, 10, 20, 26, 39, 40, 41, 60, 100, 250, 1000] {
            let out = sb.q(&format!("{q} budget {budget}"));
            let limit = budget.max(40) * 4;
            assert!(out.len() <= limit, "{q} budget {budget}: {} bytes > {limit}\n{out}", out.len());
            assert!(out == full || out.lines().last().unwrap_or("").starts_with("truncated"), "{q} budget {budget}: silent truncation\n{out}");
        }
    }
}

/// Review (SPEC friction): a body guard given to `read` gets a hint instead of a bare conflict.
#[test]
fn review_read_with_the_wrong_kind_of_guard_is_explained() {
    let sb = Sandbox::new("rv-readhint");
    let g = sb.guard("pricing.tax_cents");
    let lt = sb.guard("pricing.line_total");
    let (out, ok) = sb.send(&format!("dryrun\nread pricing.line_total @{lt}\nset pricing.tax_cents @{g}\n{TAX_ROUND_DOWN}commit\n"));
    assert!(!ok, "{out}");
    assert!(out.contains("you gave the definition guard; read takes the iface guard"), "{out}");
}
