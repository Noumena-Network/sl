/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::env;
use std::path::Path;

fn main() {
    let manifest_dir = env::var_os("CARGO_MANIFEST_DIR").unwrap();
    let manifest_dir = Path::new(&manifest_dir);
    let sys_path = manifest_dir.parent().unwrap().parent().unwrap();

    let out = manifest_dir.join("src/compiled.rs");
    println!("cargo:rerun-if-changed={}", out.display());
    if out.exists() {
        return;
    }

    let code = codegen::generate_code(Some(sys_path.as_ref())).unwrap();
    std::fs::write(out, code).unwrap();
}
