use std::env;
use std::path::PathBuf;

fn main() {
    let cpp_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .join("cpp");
    
    let include_dir = cpp_dir.join("include");
    let src_dir = cpp_dir.join("src");
    
    cc::Build::new()
        .cpp(true)
        .flag_if_supported("-std=c++17")
        .flag_if_supported("/O2")
        .flag_if_supported("-O3")
        .include(&include_dir)
        .file(src_dir.join("noise_reduction.cpp"))
        .compile("noise_reduction");
    
    println!("cargo:rerun-if-changed={}/include/noise_reduction.h", cpp_dir.display());
    println!("cargo:rerun-if-changed={}/src/noise_reduction.cpp", cpp_dir.display());
}
