use std::{path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for name in ["app.rc", "app.manifest", "app.ico"] {
        println!("cargo:rerun-if-changed={name}");
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let target = std::env::var("TARGET").unwrap();
    if target == "x86_64-pc-windows-msvc" {
        let file = out.join("resources.res");
        assert!(Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&file)
            .arg("app.rc")
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={}", file.display());
        return;
    }
    if target != "x86_64-pc-windows-gnullvm" {
        if target.contains("windows") {
            panic!("Use x86_64-pc-windows-msvc or x86_64-pc-windows-gnullvm");
        }
        return;
    }
    let lib = Command::new("x86_64-w64-mingw32-clang")
        .arg("-print-file-name=libunwind.a")
        .output()
        .unwrap();
    std::fs::copy(
        String::from_utf8(lib.stdout).unwrap().trim(),
        out.join("libunwind.a"),
    )
    .unwrap();
    let obj = out.join("resources.o");
    assert!(Command::new("x86_64-w64-mingw32-windres")
        .args(["-i", "app.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", obj.display());
    println!("cargo:rustc-link-search=native={}", out.display());
}
