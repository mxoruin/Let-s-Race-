use std::{env, fs, path::PathBuf};
mod bake;
mod materials;
fn main() {
    for name in ["bark", "blossom", "oak_trunk", "oak_leaf"] {
        let path = format!("sakura/{name}.png");
        println!("cargo:rerun-if-changed={path}");
        let mut img = image::open(path).unwrap().to_rgba8();
        let mut bytes = Vec::new();
        loop {
            bytes.extend_from_slice(img.as_raw());
            if img.height() == 1 {
                break;
            }
            // Alpha-weighted RGB prevents dark fringes around flower cards.
            let mut next = image::RgbaImage::new((img.width() / 2).max(1), img.height() / 2);
            for (x, y, pixel) in next.enumerate_pixels_mut() {
                let mut sum = [0u32; 4];
                for i in 0..4 {
                    let p = img.get_pixel((2 * x + i % 2).min(img.width() - 1), 2 * y + i / 2);
                    let a = p[3] as u32;
                    for j in 0..3 {
                        sum[j] += a * p[j] as u32;
                    }
                    sum[3] += a;
                }
                for j in 0..3 {
                    pixel[j] = (sum[j] / sum[3].max(1)) as u8;
                }
                pixel[3] = ((sum[3] + 2) / 4) as u8;
            }
            img = next;
        }
        fs::write(
            PathBuf::from(env::var("OUT_DIR").unwrap()).join(name),
            bytes,
        )
        .unwrap();
    }
    println!("cargo:rerun-if-changed=materials.rs");
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("surfaces.bin"),
        materials::bake(),
    )
    .unwrap();
    bake::run(&PathBuf::from(env::var("OUT_DIR").unwrap()));
    let path = "../../android/app/src/main/res/values/colors.xml";
    println!("cargo:rerun-if-changed={path}");
    let xml = fs::read_to_string(path).unwrap();
    let mut out = String::new();
    for line in xml.lines() {
        let Some((name, value)) = line
            .trim()
            .strip_prefix("<color name=\"")
            .and_then(|v| v.split_once("\">#"))
        else {
            continue;
        };
        let key = if name == "loading_background" {
            "BLACK".into()
        } else {
            name.to_uppercase()
        };
        if !matches!(
            key.as_str(),
            "GOLD"
                | "WHITE"
                | "PANEL"
                | "EDGE"
                | "BLACK"
                | "SURFACE"
                | "MUTED"
                | "DANGER"
                | "MENU_LABEL"
                | "CAPTION"
                | "STATUS"
        ) {
            continue;
        }
        let hex = value.split('<').next().unwrap();
        let rgb = u32::from_str_radix(hex, 16).unwrap();
        out += &format!(
            "pub const {key}:Color=Color::srgb_u8({},{},{});\n",
            rgb >> 16,
            (rgb >> 8) & 255,
            rgb & 255
        );
        if key == "GOLD" {
            out += &format!("pub const GOLD_RGB:u32={rgb};\n");
        }
    }
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("theme.rs"),
        out,
    )
    .unwrap();
}
