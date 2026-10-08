fn main() {
    println!("cargo:rerun-if-changed=src/amd_bridge.cpp");
    println!("cargo:rerun-if-changed=vendor/adlx");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        cc::Build::new()
            .cpp(true)
            .file("src/amd_bridge.cpp")
            .include("vendor/adlx")
            .flag_if_supported("/std:c++17")
            .warnings(false)
            .compile("sysctrl_amd");
    }
    println!("cargo:rerun-if-changed=windows.manifest.xml");
    // Cargo launches test executables without ShellExecute, so they cannot show
    // UAC. Installed release builds always request administrator access. Debug
    // builds use the caller's token and still enforce privilege checks in IPC.
    let manifest = if std::env::var("PROFILE").as_deref() == Ok("release") {
        include_str!("windows.manifest.xml").to_owned()
    } else {
        include_str!("windows.manifest.xml").replace("requireAdministrator", "asInvoker")
    };
    let windows = tauri_build::WindowsAttributes::new().app_manifest(manifest);
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("Unable to prepare SysCtrl build");
}
