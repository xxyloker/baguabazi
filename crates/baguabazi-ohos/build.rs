use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=OHOS_SDK_PATH");
    println!("cargo:rerun-if-env-changed=DEVECO_SDK_HOME");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("ohos") {
        return;
    }
    let sdk =
        ohos_sdk_path().expect("无法定位 HarmonyOS SDK：请设置 OHOS_SDK_PATH 或 DEVECO_SDK_HOME");
    let sysroot = sdk.join("native").join("sysroot");
    let lib_dir = sysroot.join("usr").join("lib").join("aarch64-linux-ohos");
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-arg=--target=aarch64-linux-ohos");
    println!("cargo:rustc-link-arg=--sysroot={}", sysroot.display());
}

fn ohos_sdk_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("OHOS_SDK_PATH") {
        let path = PathBuf::from(path);
        if path.is_dir() {
            return Some(path);
        }
    }
    if let Some(home) = std::env::var_os("DEVECO_SDK_HOME") {
        let path = PathBuf::from(home).join("default").join("openharmony");
        if path.is_dir() {
            return Some(path);
        }
    }
    None
}
