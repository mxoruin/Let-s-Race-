//! CPU-only, one circuit and one detail level. No handles are retained here.
use super::*;
use std::sync::{mpsc, Mutex};
const COUNT: usize = game_core::CHUNKS as usize;

#[derive(Resource, Default)]
pub struct Ahead {
    detail: Option<usize>,
    incoming: Option<Mutex<mpsc::Receiver<(usize, Section)>>>,
    entries: Vec<Option<Section>>,
    ready: usize,
    hits: u32,
    misses: u32,
}

impl Ahead {
    pub fn ready(&self, detail: usize) -> bool {
        self.detail == Some(detail) && self.ready == COUNT
    }

    fn begin(&mut self, detail: usize, meters: f32) {
        let (tx, rx) = mpsc::channel();
        // Dropping the previous receiver cancels its worker at the next send.
        *self = Self {
            detail: Some(detail),
            incoming: Some(Mutex::new(rx)),
            entries: vec![None; COUNT],
            ..default()
        };
        let first = game_core::window(meters)[0] as usize;
        bevy::tasks::AsyncComputeTaskPool::get()
            .spawn(async move {
                let rails = game_core::Rails::default();
                for offset in 0..COUNT {
                    let i = (first + offset) % COUNT;
                    let part = section(i as i32, detail, &rails);
                    if tx.send((i, part)).is_err() {
                        break;
                    }
                }
            })
            .detach();
    }

    pub(super) fn take_section(
        &mut self,
        index: i32,
        detail: usize,
        rails: &game_core::Rails,
    ) -> Section {
        let Some((road, rock, trees, posts)) = self
            .entries
            .get(index as usize)
            .and_then(Option::as_ref)
            .filter(|_| self.detail == Some(detail))
        else {
            self.misses += 1;
            warn!("TrackCache miss chunk={index} misses={}", self.misses);
            return section(index, detail, rails);
        };
        self.hits += 1;
        // The pristine cache must never overwrite a damaged rail, including seam joints.
        let damaged = (index * 32..=index * 32 + 32)
            .any(|j| rails.depth(j, -1.) > 0. || rails.depth(j, 1.) > 0.);
        let (road, posts) = if damaged {
            let mut props = Props::default();
            (
                circuit(detail, index, rails, None, &mut props).circuit_mesh(),
                props,
            )
        } else {
            (road.clone(), posts.clone())
        };
        (road, rock.clone(), trees.clone(), posts)
    }
}

pub fn prefetch(
    s: Res<Session>,
    o: Res<settings::Options>,
    mut cache: ResMut<Ahead>,
    mut library: ResMut<Library>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if cache.detail != Some(o.detail) {
        cache.begin(o.detail, s.car.meters);
    }
    if cache.incoming.is_none() {
        return;
    }
    let c = &mut *cache;
    while let Some(rx) = c.incoming.as_mut() {
        match rx.get_mut().unwrap().try_recv() {
            Ok((i, section)) => {
                library.warm(&mut meshes, &section.2);
                library.warm(&mut meshes, &section.3);
                c.entries[i] = Some(section);
                c.ready += 1;
            }
            Err(mpsc::TryRecvError::Empty) => break,
            Err(mpsc::TryRecvError::Disconnected) => {
                c.incoming = None;
                if c.ready != COUNT {
                    warn!("TrackCache worker stopped at {}, rebuilding", c.ready);
                    c.detail = None;
                    break;
                }
                let bytes = c
                    .entries
                    .iter()
                    .flatten()
                    .map(|(road, rock, trees, posts)| {
                        let geometry = std::iter::once(road)
                            .chain(rock.iter().flatten())
                            .map(|m| {
                                m.count_vertices() * m.get_vertex_size() as usize
                                    + m.indices().map_or(0, |i| {
                                        i.len() * if matches!(i, Indices::U16(_)) { 2 } else { 4 }
                                    })
                            })
                            .sum::<usize>();
                        geometry
                            + (trees.0.len() + posts.0.len())
                                * std::mem::size_of::<(Shape, Transform)>()
                    })
                    .sum::<usize>();
                info!(
                    "TrackCache ready={} payload={}KiB hits={} misses={}",
                    c.ready,
                    bytes / 1024,
                    c.hits,
                    c.misses
                );
            }
        }
    }
}
