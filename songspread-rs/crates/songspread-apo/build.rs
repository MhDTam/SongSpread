use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let def_path = manifest_dir.join("songspread_apo.def");
    println!("cargo:rerun-if-changed={}", def_path.display());

    // Export COM entry points cleanly via .def file
    println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
    // Microsoft explicitly requires NO embedded manifest in Audio Processing Object DLLs
    // loaded into audiodg.exe (embedded manifests invoke APIs disallowed in isolated audio context).
    println!("cargo:rustc-cdylib-link-arg=/MANIFEST:NO");
}
