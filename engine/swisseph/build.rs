//! Compiles the Swiss Ephemeris C sources in csrc/ (the nine files pyswisseph 2.10.3.2 compiles, unchanged).
//!
//! TLSOFF: the library's state (ephemeris path, sidereal mode, topocentric place, Delta-T) is process-wide on every
//! OS, as the macOS build the web app runs on has it; lib.rs puts one lock around it.

fn main() {
    let files = ["swecl.c", "swedate.c", "swehel.c", "swehouse.c", "swejpl.c", "swemmoon.c", "swemplan.c", "sweph.c", "swephlib.c"];
    let mut b = cc::Build::new();
    b.include("csrc").define("TLSOFF", None).warnings(false);
    if b.get_compiler().is_like_msvc() {
        b.define("_CRT_SECURE_NO_WARNINGS", None);
    }
    for f in files {
        b.file(format!("csrc/{f}"));
        println!("cargo:rerun-if-changed=csrc/{f}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    b.compile("swe");
}
