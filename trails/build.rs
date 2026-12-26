fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        println!("cargo:rustc-link-search=native=/opt/homebrew/opt/mpfr/lib");
        println!("cargo:rustc-link-lib=dylib=mpfr");
        return;
    }
    let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::copy("mingw64/lib/libmpfr.dll.a", dir.join("libmpfr.dll.a")).unwrap();
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=dylib=mpfr");
}
