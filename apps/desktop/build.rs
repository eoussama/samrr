//! Gives the program its icon and its version on Windows, where they are part of the file.

fn main() -> std::io::Result<()> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../../assets/icons/icon.ico");

    // This runs where the program is built, which may not be where it is to run.
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        winresource::WindowsResource::new()
            .set_icon("../../assets/icons/icon.ico")
            .set("ProductName", "Samrr")
            .set("FileDescription", "Samrr")
            .set("LegalCopyright", "EOussama, Apache-2.0")
            .compile()?;
    }

    Ok(())
}
