fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        if let Some(lib_dir) = android_ndk_sysroot_lib_dir() {
            println!(
                "cargo:rustc-link-arg-cdylib={}",
                lib_dir.join("libc++_static.a").display()
            );
            println!(
                "cargo:rustc-link-arg-cdylib={}",
                lib_dir.join("libc++abi.a").display()
            );
        }
    }
    tauri_build::build()
}

fn android_ndk_sysroot_lib_dir() -> Option<std::path::PathBuf> {
    let ndk = std::env::var_os("NDK_HOME")
        .or_else(|| std::env::var_os("ANDROID_NDK_HOME"))
        .map(std::path::PathBuf::from)?;
    let triple = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x86_64-linux-android",
        Ok("aarch64") => "aarch64-linux-android",
        Ok("arm") => "arm-linux-androideabi",
        Ok("x86") => "i686-linux-android",
        _ => return None,
    };
    let prebuilt = ndk.join("toolchains").join("llvm").join("prebuilt");
    let host = std::fs::read_dir(&prebuilt)
        .ok()?
        .filter_map(Result::ok)
        .find(|entry| entry.path().is_dir())?
        .path();
    let dir = host.join("sysroot").join("usr").join("lib").join(triple);
    dir.exists().then_some(dir)
}
