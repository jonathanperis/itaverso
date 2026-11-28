//! Generates the Rust bindings for `schema/live.fbs` into `$OUT_DIR/live.rs` with planus.

use std::{env, fs, path::PathBuf};

fn main() {
    let schema = PathBuf::from("schema/live.fbs");
    println!("cargo::rerun-if-changed={}", schema.display());

    // planus prints the schema errors (with file and line) to stderr itself.
    let declarations = planus_translation::translate_files(&[&schema])
        .unwrap_or_else(|| panic!("{} has errors, see above", schema.display()));
    let code = planus_codegen::generate_rust(&declarations, false)
        .unwrap_or_else(|e| panic!("planus codegen failed: {e:?}"));

    let out =
        PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by cargo")).join("live.rs");
    fs::write(&out, code).unwrap_or_else(|e| panic!("writing {}: {e}", out.display()));
}
