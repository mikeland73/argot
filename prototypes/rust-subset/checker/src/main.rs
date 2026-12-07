//! argot-rs: the typed checker and agent CLI of the Argot rust-subset prototype.
//!
//! One binary, two roles:
//!   * `argot-rs check|view|query|put|std ...`  the CLI (cli.rs);
//!   * `argot-rs __driver ...`                  a rustc driver (this file, lex.rs,
//!     typed.rs) that the CLI runs as a child process on one source file.

#![feature(rustc_private)]

extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_interface;
extern crate rustc_lexer;
extern crate rustc_middle;
extern crate rustc_span;

mod allow;
mod cli;
mod lex;
mod typed;

use std::path::PathBuf;
use std::process::ExitCode;

use rustc_driver::{Callbacks, Compilation};
use rustc_interface::interface::Compiler;
use rustc_middle::ty::TyCtxt;

struct Driver {
    src: String,
    out: PathBuf,
    facts: Vec<String>,
}

impl Driver {
    fn flush(&self) {
        let mut text = self.facts.join("\n");
        text.push('\n');
        let _ = std::fs::write(&self.out, text);
    }
}

impl Callbacks for Driver {
    fn after_expansion<'tcx>(&mut self, _compiler: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        // The typed pass runs here, on freshly built MIR, before borrowck consumes it.
        // If the program does not type-check it is skipped and rustc reports the errors.
        typed::run(tcx, &self.src, &mut self.facts);
        self.flush();
        Compilation::Continue
    }

    fn after_analysis<'tcx>(&mut self, _compiler: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        // rustc runs its MIR lints (arithmetic_overflow, unconditional_panic: deny
        // by default) only when it is going to generate code. `check` emits
        // metadata only, so ask for them here: otherwise a program could pass
        // `check` and then fail to build.
        if tcx.dcx().has_errors().is_none() {
            for def in tcx.hir_body_owners() {
                tcx.ensure_ok().mir_drops_elaborated_and_const_checked(def);
            }
        }
        if tcx.dcx().has_errors().is_none() {
            self.facts.push("ANALYSIS\tok".to_string());
        }
        self.flush();
        Compilation::Stop
    }
}

/// `argot-rs __driver <src.rs> <facts-out> <bin|lib|test> <argot_std.rmeta> <deps-dir>`
fn driver_main(args: &[String]) -> ExitCode {
    let [src_path, out, crate_type, rlib, deps] = args else {
        eprintln!("usage: argot-rs __driver <src.rs> <facts-out> <bin|lib> <argot_std.rmeta> <deps-dir>");
        return ExitCode::from(2);
    };
    let src = match std::fs::read_to_string(src_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read {}: {}", src_path, e);
            return ExitCode::from(2);
        }
    };
    let mut driver = Driver { src: src.clone(), out: PathBuf::from(out), facts: Vec::new() };
    for d in lex::lex_check(&src) {
        let line = src[..d.offset].matches('\n').count() + 1;
        let col = d.offset - src[..d.offset].rfind('\n').map(|i| i + 1).unwrap_or(0) + 1;
        driver.facts.push(format!("DIAG\t{}\t{}\t{}\t{}\t{}", d.code, line, col, typed::esc(&d.rule), typed::esc(&d.hint)));
    }
    driver.facts.push("LEX\tok".to_string());
    driver.flush();

    // `test`: the configuration `argot-rs test` builds. `--test` keeps the
    // `#[cfg(test)]` items and the `#[test]` functions, which a plain build strips.
    let kind: Vec<&str> = if crate_type == "test" { vec!["--test"] } else { vec!["--crate-type", crate_type.as_str()] };
    let mut rustc_args: Vec<String> = ["argot-rs", src_path.as_str(), "--edition=2021"].iter().map(|s| s.to_string()).collect();
    rustc_args.extend(kind.iter().map(|s| s.to_string()));
    let rest: Vec<String> = [
        "--crate-name",
        "argot_program",
        "--sysroot",
        env!("ARGOT_SYSROOT"),
        "--extern",
        &format!("argot_std={}", rlib),
        "-L",
        &format!("dependency={}", deps),
        "--error-format=json",
        "-Coverflow-checks=on",
        "-Awarnings",
        "--emit=metadata",
        "-o",
        &format!("{}.rmeta", out),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    rustc_args.extend(rest);
    rustc_driver::catch_with_exit_code(|| rustc_driver::compiler_entrypoint(&rustc_args, &mut driver))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("__driver") {
        return driver_main(&args[2..]);
    }
    cli::main(&args[1..])
}
