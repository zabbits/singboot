use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/windows/app.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("assets/icons/windows/app.ico");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_file = out_dir.join("app.rc");
    let res_file = out_dir.join("app.res");
    let icon_path = icon.to_string_lossy().replace('\\', "\\\\");

    fs::write(&rc_file, format!("1 ICON \"{icon_path}\"\n")).unwrap();

    let status = Command::new("rc.exe")
        .arg("/nologo")
        .arg(format!("/fo{}", res_file.display()))
        .arg(&rc_file)
        .status()
        .expect("rc.exe is required to embed the Windows app icon");

    if !status.success() {
        panic!("rc.exe failed to compile the Windows app icon resource");
    }

    println!("cargo:rustc-link-arg-bins={}", res_file.display());
}
