use std::{env, process::Command};

fn main() {
    // Новые версии ggml/Metal вызывают функцию из compiler-rt. В режиме
    // `-nodefaultlibs` Rust не добавляет эту библиотеку автоматически.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64")
    {
        let resource_dir = Command::new("clang")
            .arg("--print-resource-dir")
            .output()
            .expect("Не удалось запустить clang. Установите Xcode Command Line Tools.");

        if !resource_dir.status.success() {
            panic!("clang не смог сообщить путь к своим системным библиотекам");
        }

        let resource_dir =
            String::from_utf8(resource_dir.stdout).expect("clang вернул путь в неверной кодировке");
        let compiler_rt_dir = format!("{}/lib/darwin", resource_dir.trim());

        println!("cargo:rustc-link-search=native={compiler_rt_dir}");
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
        println!("cargo:rerun-if-env-changed=PATH");
    }

    tauri_build::build()
}
