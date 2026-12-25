use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let engine_src = manifest_dir.join("../../engine");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let build_dir = out_dir.join("ditch-engine-build");

    println!("cargo:rerun-if-changed={}", engine_src.join("CMakeLists.txt").display());
    println!("cargo:rerun-if-changed={}", engine_src.join("include").display());
    println!("cargo:rerun-if-changed={}", engine_src.join("src").display());

    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".into());
    let cmake_type = if profile == "release" { "Release" } else { "Debug" };
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    let has_vulkan = std::path::Path::new("/usr/include/vulkan/vulkan.h").exists()
        || env::var("VULKAN_SDK").is_ok();
    let has_neon = target_arch == "aarch64";
    let has_avx2 = target_arch == "x86_64" && target_os == "linux";
    let has_mlx = target_os == "macos" && target_arch == "aarch64";

    let mut cfg = Command::new("cmake");
    cfg.arg("-S").arg(&engine_src)
        .arg("-B").arg(&build_dir)
        .arg(format!("-DCMAKE_BUILD_TYPE={cmake_type}"))
        .arg("-DDITCH_TESTS=OFF")
        .arg("-DDITCH_WERROR=OFF")
        .arg("-DDITCH_NPU=ON")
        .arg(format!("-DDITCH_VULKAN={}", if has_vulkan { "ON" } else { "OFF" }))
        .arg(format!("-DDITCH_AVX2={}", if has_avx2 { "ON" } else { "OFF" }))
        .arg(format!("-DDITCH_NEON={}", if has_neon { "ON" } else { "OFF" }))
        .arg(format!("-DDITCH_MLX={}", if has_mlx { "ON" } else { "OFF" }));
    if Command::new("ninja").arg("--version").output().is_ok() {
        cfg.arg("-G").arg("Ninja");
    }
    let st = cfg.status().expect("cmake configure for ditch_engine failed");
    assert!(st.success(), "cmake configure for ditch_engine exited non-zero");

    let st = Command::new("cmake")
        .arg("--build").arg(&build_dir)
        .arg("--target").arg("ditch_engine")
        .arg("--parallel")
        .status()
        .expect("cmake build for ditch_engine failed");
    assert!(st.success(), "cmake build for ditch_engine exited non-zero");

    println!("cargo:rustc-link-search=native={}", build_dir.display());
    println!("cargo:rustc-link-search=native={}/{}", build_dir.display(), cmake_type);
    println!("cargo:rustc-link-lib=static=ditch_engine");

    if target_os == "macos" {
        println!("cargo:rustc-link-lib=c++");
    } else if target_os == "linux" {
        println!("cargo:rustc-link-lib=stdc++");
        println!("cargo:rustc-link-lib=pthread");
        if has_vulkan {
            println!("cargo:rustc-link-lib=vulkan");
        }
    }
}
