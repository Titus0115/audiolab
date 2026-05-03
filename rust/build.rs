use std::env;
use std::path::PathBuf;

fn main() {
    let cpp_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .join("cpp");
    
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let build_dir = out_dir.join("cpp_build");
    
    let mut cfg = cmake::Config::new(&cpp_dir);
    cfg.define("CMAKE_BUILD_TYPE", "Release");
    cfg.out_dir(&build_dir);
    let dst = cfg.build();
    
    println!("cargo:rustc-link-search=native={}/build", dst.display());
    
    let target = env::var("TARGET").unwrap();
    if target.contains("windows") {
        println!("cargo:rustc-link-lib=dylib=noise_reduction");
    } else {
        println!("cargo:rustc-link-lib=dylib=noise_reduction");
    }
    
    println!("cargo:rerun-if-changed={}/include/noise_reduction.h", cpp_dir.display());
    println!("cargo:rerun-if-changed={}/src/noise_reduction.cpp", cpp_dir.display());
    println!("cargo:rerun-if-changed={}/CMakeLists.txt", cpp_dir.display());
}
