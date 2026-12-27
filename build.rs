fn main() {
    println!("cargo:rerun-if-changed=logo.png");
    let icon = image::open("logo.png").expect("Logo");
    let icon = icon.resize_exact(256, 256, image::imageops::FilterType::Lanczos3);
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    icon.save(out.join("omni.png")).unwrap();
    let path = out.join("omni.ico");
    icon.save(&path).unwrap();
    winresource::WindowsResource::new()
        .set_icon(path.to_str().unwrap())
        .set("FileDescription", "Omni Explorer")
        .set("ProductName", "Omni Explorer")
        .compile()
        .unwrap();
}
