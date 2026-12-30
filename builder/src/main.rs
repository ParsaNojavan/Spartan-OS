use std::path::PathBuf;

fn main() {
    let kernel_path = PathBuf::from(env!("CARGO_BIN_FILE_MY_OS"));
    let out_dir = PathBuf::from("target");
    std::fs::create_dir_all(&out_dir).unwrap();

    let bios_path = out_dir.join("boot-bios.img");
    bootloader::BiosBoot::new(&kernel_path)
        .create_disk_image(&bios_path)
        .unwrap();

    println!("BIOS image created at: {}", bios_path.display());
}
