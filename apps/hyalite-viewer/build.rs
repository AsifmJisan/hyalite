use std::{
    env,
    fs,
    path::PathBuf,
};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winres::WindowsResource::new();

        resource.set_icon("assets/hyalite.ico");

        resource
            .compile()
            .expect("Failed to embed Hyalite application icon");

        copy_ai_engine();
    }
}

fn copy_ai_engine() {
    let manifest_dir = PathBuf::from(
        env::var("CARGO_MANIFEST_DIR").unwrap()
    );

    let source = manifest_dir
        .join("ai")
        .join("realesrgan")
        .join("realesrgan-ncnn-vulkan.exe");

    if !source.is_file() {
        panic!(
            "Real-ESRGAN executable not found: {}",
            source.display()
        );
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let profile_dir = out_dir
        .ancestors()
        .nth(4)
        .expect("Could not locate Cargo profile directory");

    let destination_dir = profile_dir
        .join("ai")
        .join("realesrgan");

    // Remove stale files, including previously copied model weights.
    if destination_dir.exists() {
        fs::remove_dir_all(&destination_dir)
            .expect("Failed to clean old AI runtime directory");
    }

    fs::create_dir_all(&destination_dir)
        .expect("Failed to create AI runtime directory");

    let destination = destination_dir.join("realesrgan-ncnn-vulkan.exe");

    fs::copy(&source, &destination)
        .expect("Failed to copy Real-ESRGAN executable");

    println!("cargo:rerun-if-changed=ai/realesrgan/realesrgan-ncnn-vulkan.exe");
    println!("cargo:rerun-if-changed=build.rs");
}
