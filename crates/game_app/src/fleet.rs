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
                    .spawn(move || {
                        let mut model = garage_model::load(std::path::Path::new(&path), id)?;
                        compact(&mut model, "garage_car");
                        if let Some(race) = model.race.as_mut() {
                            compact(race, "race_car");
                        }
                        Some(model)
                    })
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

// UV0 and lamp UV1 are generated from position. Keep the paint multiplier
// in the key so that future repaints cannot expose a previously hidden seam.
fn compact(model: &mut Model, kind: &str) {
    let before = model.points.len();
    let mut paint = vec![None; before];
    for &(i, l) in &model.paint {
        paint[i] = Some(l.to_bits());
    }
    let keep = indexing::remap(before, &mut model.indices, |i| {
        (
            model.points[i].map(f32::to_bits),
            model.normals[i].map(f32::to_bits),
            model.colors[i].map(f32::to_bits),
            paint[i],
        )
    });
    indexing::gather(&mut model.points, &keep);
    indexing::gather(&mut model.normals, &keep);
    indexing::gather(&mut model.colors, &keep);
    model.paint = keep
        .iter()
        .enumerate()
        .filter_map(|(i, &old)| paint[old].map(|l| (i, f32::from_bits(l))))
        .collect();
    info!(
        "LR_INDEX kind={kind} before={before} after={} corners={}",
        keep.len(),
        model.indices.len()
    );
}
