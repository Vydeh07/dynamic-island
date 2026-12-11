fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();

        resource
            .set_icon("assets/app.ico")
            .set("ProductName", "Dynamic Island")
            .set("FileDescription", "Dynamic Island for Windows")
            .set("OriginalFilename", "DynamicIsland.exe")
            .set("InternalName", "DynamicIsland")
            .set("ProductVersion", "1.0.0")
            .set("FileVersion", "1.0.0")
            .set_version_info(winresource::VersionInfo::FILEVERSION, 0x0001_0000_0000_0000)
            .set_version_info(
                winresource::VersionInfo::PRODUCTVERSION,
                0x0001_0000_0000_0000,
            );

        resource
            .compile()
            .expect("Failed to embed Windows resources");
    }
}
