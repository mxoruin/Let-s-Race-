use super::*;
#[derive(Component)]
pub struct Rival(usize);
pub fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: ResMut<Assets<weather::Surface>>,
) {
    let mesh = meshes.add(scenery::rival_mesh());
    let mat = surfaces.add(weather::Surface { outdoors: 1. });
    for i in 0..5 {
        commands.spawn((
            Rival(i),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Visibility::Hidden,
        ));
    }
}
pub fn reset(s: &mut Session, o: &settings::Options) {
    s.count = if o.opponents { 5 } else { 0 };
    s.camera = o.camera as usize;
    for (i, c) in s.rivals.iter_mut().enumerate() {
        *c = Car {
            meters: -5. - (i / 2) as f32 * 6.,
            lane: if i % 2 == 0 { -3. } else { 3. },
            ..default()
        };
    }
}
pub fn advance(s: &mut Session, finish: f32) {
    for (i, c) in s.rivals[..s.count].iter_mut().enumerate() {
        let bend = (c.meters + 14.).rem_euclid(LENGTH / 2.) > game_core::STRAIGHT;
        let target = if bend { 18. } else { 31. } + i as f32 * 1.35;
        let lane = if i % 2 == 0 { -3. } else { 3. };
        c.advance(
            Drive {
                gas: c.speed < target,
                brake: c.speed > target + 3.,
                steer: ((lane - c.lane) * 0.4).clamp(-1., 1.),
                assist: 1.,
                throttle: 0.68 + i as f32 * 0.04,
                ..default()
            },
            finish,
        );
    }
}
pub fn draw(s: Res<Session>, mut q: Query<(&Rival, &mut Transform, &mut Visibility)>) {
    for (id, mut pose, mut visible) in &mut q {
        let show = id.0 < s.count && s.phase != Phase::Grid;
        let state = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visible != state {
            *visible = state;
        }
        if show {
            let c = s.rivals[id.0];
            let (x, z, yaw) = course(c.meters, c.lane);
            pose.translation = Vec3::new(x, 0., z);
            pose.rotation = Quat::from_rotation_y(yaw);
        }
    }
}
