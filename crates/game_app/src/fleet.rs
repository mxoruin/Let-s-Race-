use super::*;
use garage_model::Model;
use std::{
    collections::HashMap,
    thread::{Builder, JoinHandle},
};
const IDS: [&str; 3] = ["bmw_m4", "lamborghini_countach", "bugatti_divo"];
pub const BADGES: [&str; 3] = [
    "M4 WIDEBODY\n01   OF   03",
    "COUNTACH\n02   OF   03",
    "DIVO\n03   OF   03",
];
pub const NAMES: [&str; 3] = ["BMW M4 WIDEBODY", "LAMBORGHINI COUNTACH", "BUGATTI DIVO"];

#[derive(Resource, Default)]
pub struct Fleet {
    paths: Option<HashMap<String, String>>,
    selected: Option<usize>,
    task: Option<JoinHandle<Option<Model>>>,
    pub active: Option<Model>,
    notified: bool,
}
pub fn load(mut fleet: ResMut<Fleet>, mut s: ResMut<Session>) {
    if fleet.paths.is_none() {
        let Some(json) = settings::asset_catalog() else {
            return;
        };
        fleet.paths = Some(serde_json::from_str(&json).unwrap_or_default());
    }
    if fleet.selected != Some(s.model) {
        fleet.selected = Some(s.model);
        fleet.active = None;
        let id = IDS[s.model];
        fleet.task = fleet
            .paths
            .as_ref()
            .and_then(|paths| paths.get(id))
            .cloned()
            .and_then(|path| {
                Builder::new()
                    .name("glb".into())
                    .stack_size(4 << 20)
                    .spawn(move || garage_model::load(std::path::Path::new(&path), id))
                    .ok()
            });
        s.preparing = true;
    }
    if !s.preparing {
        return;
    }
    if fleet.task.as_ref().is_some_and(|task| !task.is_finished()) {
        return;
    }
    fleet.active = fleet
        .task
        .take()
        .and_then(|task| task.join().ok().flatten());
    s.imported = fleet.active.is_some();
    s.preparing = false;
    if !fleet.notified {
        fleet.notified = true;
        settings::call("modelReady");
    }
}
