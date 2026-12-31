use std::{env, fs, path::PathBuf};
mod bake;
mod materials;
fn main() {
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
