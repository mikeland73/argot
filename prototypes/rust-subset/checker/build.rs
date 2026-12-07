// Build script for the argot-rs rustc driver.
//
// * Records the nightly sysroot (passed to rustc as --sysroot, and used as an rpath
//   so the binary finds librustc_driver at run time without DYLD_LIBRARY_PATH).
// * Linking against rustc_driver pulls in `-lLLVM` and `-lz`. libLLVM ships in the
//   sysroot. The nix SDK that devbox provides has no libz stub, so on macOS we copy
//   the system SDK's `libz.tbd` (and nothing else) into OUT_DIR and link against that.
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let out = Command::new(rustc).args(["--print", "sysroot"]).output().expect("rustc --print sysroot");
    let sysroot = String::from_utf8(out.stdout).unwrap().trim().to_string();
    println!("cargo:rustc-env=ARGOT_SYSROOT={}", sysroot);
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}/lib", sysroot);
    println!("cargo:rustc-link-search=native={}/lib", sysroot);

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let stubs = out_dir.join("syslibs");
    let _ = std::fs::create_dir_all(&stubs);
    let candidates = [
        "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk/usr/lib/libz.tbd",
        "/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/usr/lib/libz.tbd",
    ];
    for c in candidates {
        if Path::new(c).is_file() && std::fs::copy(c, stubs.join("libz.tbd")).is_ok() {
            println!("cargo:rustc-link-search=native={}", stubs.display());
            break;
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}
