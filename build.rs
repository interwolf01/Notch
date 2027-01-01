//! Exe'ye logoyu gömer (windres, MinGW ile gelir).
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=varlik");
    let cikti = format!("{}/simge.o", std::env::var("OUT_DIR").unwrap());
    let s = Command::new("windres").args(["-I", "varlik", "varlik/notch.rc", "-O", "coff", "-o", &cikti]).status().expect("windres bulunamadı");
    assert!(s.success(), "windres logoyu gömemedi");
    println!("cargo:rustc-link-arg-bins={cikti}");
}
