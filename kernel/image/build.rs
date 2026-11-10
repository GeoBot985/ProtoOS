use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=M01_ARTIFACT_DIR");
    println!("cargo:rerun-if-env-changed=S01_RAMDISK_PATH");
    let kernel = PathBuf::from(
        env::var_os("CARGO_BIN_FILE_KERNEL_kernel")
            .expect("Cargo kernel artifact dependency was not produced"),
    );
    let image_dir = env::var_os("M01_ARTIFACT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("OUT_DIR").unwrap()));
    fs::create_dir_all(&image_dir).expect("create M-01 artifact directory");
    let image = image_dir.join("m01-bios.img");
    let mut builder = bootloader::BiosBoot::new(&kernel);
    if let Some(ramdisk) = env::var_os("S01_RAMDISK_PATH") {
        let ramdisk = PathBuf::from(ramdisk);
        assert!(ramdisk.is_file(), "S01 ramdisk path is not a file");
        println!("cargo:rerun-if-changed={}", ramdisk.display());
        builder.set_ramdisk(&ramdisk);
    }
    builder
        .create_disk_image(&image)
        .expect("create pinned BIOS boot image");
    println!("cargo:rustc-env=M01_BIOS_IMAGE={}", image.display());
    println!("cargo:warning=M-01 BIOS image: {}", image.display());
}
