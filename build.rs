use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // rc.exe, windres and llvm-rc resolve relative file names from different directories.
    let assets = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    let resource = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("wotool.rc");
    let version = env!("CARGO_PKG_VERSION");
    let file_version = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let script = include_str!("assets/wotool.rc")
        .replace("@ASSETS@", &assets.to_string_lossy().replace('\\', "/"))
        .replace("@VERSION@", version)
        .replace("@FILE_VERSION@", &file_version);
    fs::write(&resource, script).expect("Failed to prepare Windows resources");
    embed_resource::compile(&resource, embed_resource::NONE)
        .manifest_required()
        .expect("Failed to compile Windows resources");
}
