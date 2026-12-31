//! Shared with Android via res/values/colors.xml.
use bevy::prelude::*;
include!(concat!(env!("OUT_DIR"), "/theme.rs"));
#[derive(Resource)]
pub struct Typefaces {
    pub bold: Handle<Font>,
    pub italic: Handle<Font>,
}
pub fn load_fonts(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let load = |bytes: &[u8]| Font::try_from_bytes(bytes.to_vec()).unwrap();
    commands.insert_resource(Typefaces {
        bold: fonts.add(load(include_bytes!("../fonts/DejaVuSans-Bold.ttf"))),
        italic: fonts.add(load(include_bytes!("../fonts/DejaVuSans-BoldOblique.ttf"))),
    });
}
