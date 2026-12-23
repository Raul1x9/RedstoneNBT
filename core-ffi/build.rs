use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let mut build = cxx_build::bridge("src/lib.rs");
    build.std("c++20");
    // Suppress GCC false-positive -Wmaybe-uninitialized inside cxx-generated Vec<T>::Vec() shim.
    build.flag_if_supported("-Wno-maybe-uninitialized");
    build.compile("redstone_nbt_ffi_cxx");

    println!("cargo:rerun-if-changed=src/lib.rs");

    // Export generated headers into a deterministic location for CMake/Visual Studio builds.
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let gen_root = manifest_dir.join("generated");
    let gen_rust = gen_root.join("rust");
    fs::create_dir_all(&gen_rust).expect("create generated/rust");

    let cxx_h = out_dir.join("cxxbridge/include/rust/cxx.h");
    let bridge_h = out_dir.join("cxxbridge/include/redstone-nbt-ffi/src/lib.rs.h");

    fs::copy(&cxx_h, gen_rust.join("cxx.h")).expect("copy rust/cxx.h");
    fs::copy(&bridge_h, gen_root.join("redstone_nbt_ffi.h")).expect("copy redstone_nbt_ffi.h");
}
