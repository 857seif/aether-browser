// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/arther.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let icon = manifest_dir.join("assets").join("arther.ico");
    assert!(icon.exists(), "missing icon file: {}", icon.display());

    let icon_rc = icon.to_string_lossy().replace('\\', "/");
    let rc_path = out_dir.join("arther_resource.rc");
    let rc = format!(
        r#"1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION 1,0,0,0
PRODUCTVERSION 1,0,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "ARther Browser"
            VALUE "ProductName", "ARther"
            VALUE "OriginalFilename", "arther.exe"
            VALUE "FileVersion", "1.0.0.0"
            VALUE "ProductVersion", "1.0.0.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#,
        icon = icon_rc
    );
    std::fs::write(&rc_path, rc).expect("failed to write resource script");

    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let obj = if target_env == "msvc" {

        let res = out_dir.join("arther_resource.res");
        run(Command::new("rc").arg("/nologo").arg(format!("/fo{}", res.display())).arg(&rc_path), "rc.exe");
        res
    } else {

        let o = out_dir.join("arther_resource.o");
        run(Command::new("windres").arg("-i").arg(&rc_path).arg("-O").arg("coff").arg("-o").arg(&o), "windres");
        o
    };

    println!("cargo:rustc-link-arg-bins={}", obj.display());
}

fn run(cmd: &mut Command, name: &str) {
    let status = cmd.status().unwrap_or_else(|e| panic!("could not run {name}: {e}"));
    assert!(status.success(), "{name} failed to build the icon resource");
}
