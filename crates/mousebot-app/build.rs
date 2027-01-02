use std::path::PathBuf;

fn main() {
    let source = "../../assets/logo.png";
    let notch_source = "../../assets/cursor.png";
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-changed={notch_source}");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let logo = image::open(source)
        .unwrap()
        .thumbnail(256, 256)
        .into_rgba8();

    let notch_thumb = image::open(notch_source)
        .unwrap()
        .thumbnail(256, 256)
        .into_rgba8();
    let mut notch_canvas = image::RgbaImage::new(256, 256);
    let ox = ((256 - notch_thumb.width()) / 2) as i64;
    let oy = ((256 - notch_thumb.height()) / 2) as i64;
    image::imageops::overlay(&mut notch_canvas, &notch_thumb, ox, oy);
    std::fs::write(out.join("logo.rgba"), notch_canvas.as_raw()).unwrap();

    #[cfg(windows)]
    windows_resources(&logo, &out);
}

#[cfg(windows)]
fn windows_resources(logo: &image::RgbaImage, out: &std::path::Path) {
    let ico = out.join("mousebot.ico");
    logo.save(&ico).unwrap();
    winresource::WindowsResource::new()
        .set_icon(ico.to_str().unwrap())
        .set("ProductName", "MouseBot")
        .set("FileDescription", "MouseBot")
        .compile()
        .unwrap();
}
