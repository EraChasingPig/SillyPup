use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    for path in [
        "tools/atlas.py",
        "resources/icon.png",
        "resources/focus.rc",
        "src/renderer/src/assets/frames",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=RC");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    assert!(
        Command::new("python")
            .arg("tools/atlas.py")
            .arg(&out)
            .status()
            .unwrap()
            .success()
    );
    fs::copy("resources/focus.rc", out.join("focus.rc")).unwrap();
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        assert!(
            Command::new("windres")
                .current_dir(&out)
                .args(["pet.rc", "-O", "coff", "-o", "pet.o"])
                .status()
                .unwrap()
                .success()
        );
        println!("cargo:rustc-link-arg={}", out.join("pet.o").display());
        return;
    }
    let rc = env::var_os("RC")
        .map(PathBuf::from)
        .or_else(|| {
            let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
            fs::read_dir(sdk)
                .ok()?
                .flatten()
                .map(|e| e.path().join("x64/rc.exe"))
                .filter(|p| p.is_file())
                .max()
        })
        .unwrap_or_else(|| "rc.exe".into());
    assert!(
        Command::new(rc)
            .current_dir(&out)
            .args(["/nologo", "pet.rc"])
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-arg={}", out.join("pet.res").display());
}
