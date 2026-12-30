use bevy::prelude::*;
use jni::{
    objects::{JIntArray, JObject},
    JavaVM,
};
use std::time::{Duration, Instant};

#[derive(Resource)]
pub struct Options {
    pub detail: usize,
    pub fps: bool,
    pub cap: u64,
    pub camera: i32,
    pub fov: f32,
    pub steer: f32,
    pub opacity: f32,
    pub laps: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self::from([1, 0, 1, 0, 50, 65, 85, 1])
    }
}
impl From<[i32; 8]> for Options {
    fn from([detail, fps, cap, camera, fov, steer, opacity, laps]: [i32; 8]) -> Self {
        Self {
            detail: detail.clamp(0, 2) as usize,
            fps: fps != 0,
            cap: if cap == 0 { 30 } else { 60 },
            camera,
            fov: fov.clamp(35, 90) as f32,
            steer: steer as f32 / 65.,
            opacity: opacity.clamp(20, 100) as f32 / 100.,
            laps: laps.clamp(1, 5) as usize,
        }
    }
}
fn invoke(name: &str, read: bool) -> jni::errors::Result<Option<Options>> {
    let app = bevy::window::ANDROID_APP.get().unwrap();
    // NativeActivity owns the VM and global activity reference for this call.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread()?;
    let result = env.with_local_frame(4, |env| {
        if !read {
            env.call_method(&activity, name, "()V", &[])?;
            return Ok(None);
        }
        let array = JIntArray::from(env.call_method(&activity, name, "()[I", &[])?.l()?);
        let mut values = [0; 8];
        env.get_int_array_region(&array, 0, &mut values)?;
        Ok(Some(Options::from(values)))
    });
    if result.is_err() {
        env.exception_clear()?;
    }
    result
}
pub fn call(name: &str) {
    if let Err(e) = invoke(name, false) {
        error!("Activity {name}: {e}");
    }
}
pub fn sync(
    window: Single<&Window>,
    mut focused: Local<bool>,
    mut options: ResMut<Options>,
    mut camera: Single<&mut Camera, With<Camera3d>>,
) {
    if camera.is_active != window.focused {
        camera.is_active = window.focused;
    }
    if window.focused && !*focused {
        match invoke("readSettings", true) {
            Ok(Some(saved)) => *options = saved,
            Err(e) => error!("Settings read: {e}"),
            _ => (),
        }
    }
    *focused = window.focused;
}
pub fn pace(options: Res<Options>, mut last: Local<Option<Instant>>) {
    if let Some(t) = *last {
        let delay = Duration::from_secs_f64(1. / options.cap as f64).saturating_sub(t.elapsed());
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
    }
    *last = Some(Instant::now());
}
