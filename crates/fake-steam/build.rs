//! Compiles the fake Steam client with the C++ compiler of the platform.
//!
//! The compiler is what the tests are about: it lays the virtual tables out the way it lays
//! out those of the real client.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=native");

    let folder = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let compiler = cc::Build::new().cpp(true).get_compiler();
    let mut command = compiler.to_command();
    let library;

    if compiler.is_like_msvc() {
        library = folder.join("steamclient64.dll");

        command
            .args([
                "/nologo",
                "/LD",
                "/EHsc",
                "/std:c++17",
                "/W4",
                "native/steamclient.cpp",
            ])
            .arg(format!("/Fo{}", folder.join("steamclient.obj").display()))
            .arg(format!("/Fe{}", library.display()));
    } else {
        library = folder.join("steamclient.so");

        command
            .args([
                "-std=c++17",
                "-shared",
                "-fPIC",
                "-fvisibility=hidden",
                "-Wall",
                "-Wextra",
            ])
            .arg("native/steamclient.cpp")
            .arg("-o")
            .arg(&library);
    }

    let status = command.status().expect("the C++ compiler runs");
    assert!(status.success(), "the fake Steam client does not compile");

    println!("cargo::rustc-env=FAKE_STEAM_CLIENT={}", library.display());
}
