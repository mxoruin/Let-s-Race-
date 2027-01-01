use bevy::prelude::*;
use jni::{
    objects::{JIntArray, JObject},
    JavaVM,
};
use std::time::{Duration, Instant};

#[derive(Resource, PartialEq)]
pub struct Options {
    pub detail: usize,
    pub fps: bool,
    pub cap: u64,
    pub fast: bool,
    pub camera: i32,
    pub fov: f32,
    pub steer: f32,
    pub opacity: f32,
    pub laps: usize,
    pub haptic: bool,
    pub mode: i32,
    pub manual: bool,
    pub dead: f32,
    pub assist: f32,
    pub throttle: f32,
    pub brake: f32,
    pub layout: i32,
    pub size: f32,
    pub inset: f32,
    pub height: f32,
    pub low: bool,
    pub reduced: bool,
    pub safe: [i32; 4],
}
impl Default for Options {
    fn default() -> Self {
        Self::from([
            1, 0, 1, 0, 50, 65, 85, 1, 1, 0, 8, 35, 80, 75, 0, 0, 75, 20, 15, 0, 0, 0, 0, 0,
        ])
    }
}
impl From<[i32; 24]> for Options {
    fn from(
        [detail, fps, cap, camera, fov, steer, opacity, laps,mode,manual,dead,assist,gas,brake,haptic,layout,size,inset,height,race,l,t,r,b]: [i32; 24],
    ) -> Self {
        Self {
            detail: detail.clamp(0, 2) as usize,
            fps: fps != 0,
            fast: cap == 2,
            cap: if cap == 0 { 30 } else { 60 },
            haptic: haptic != 0,
            camera,
            mode,
            manual: manual != 0,
            dead: dead as f32 / 100.,
            assist: assist as f32 / 100.,
            throttle: gas as f32 / 80.,
            brake: brake as f32 / 75.,
            layout,
            size: size as f32,
            inset: inset as f32,
            height: height as f32,
            low: race & 1 != 0,
            reduced: race & 2 != 0,
            safe: [l, t, r, b],
            fov: fov.clamp(35, 90) as f32,
            steer: steer as f32 / 65.,
            opacity: opacity.clamp(20, 100) as f32 / 100.,
            laps: laps.clamp(1, 5) as usize,
        }
    }
}
fn invoke(name: &str, read: bool, data: Option<i32>) -> jni::errors::Result<Option<Options>> {
    let app = bevy::window::ANDROID_APP.get().unwrap();
    // NativeActivity owns the VM and global activity reference for this call.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread()?;
    let result = env.with_local_frame(4, |env| {
        if let Some(value) = data {
            env.call_method(&activity, name, "(I)V", &[jni::objects::JValue::Int(value)])?;
            return Ok(None);
        }
        if !read {
            env.call_method(&activity, name, "()V", &[])?;
            return Ok(None);
        }
        let array = JIntArray::from(env.call_method(&activity, name, "()[I", &[])?.l()?);
        let mut values = [0; 24];
        env.get_int_array_region(&array, 0, &mut values)?;
        Ok(Some(Options::from(values)))
    });
    if result.is_err() {
        env.exception_clear()?;
    }
    result
}
pub fn call(name: &str) {
    if let Err(e) = invoke(name, false, None) {
        error!("Activity {name}: {e}");
    }
}
pub fn audio(word: i32) {
    if let Err(e) = invoke("audioFrame", false, Some(word)) {
        error!("Audio frame: {e}");
    }
}
pub fn loading(stage: i32) {
    if let Err(e) = invoke("loadingStage", false, Some(stage)) {
        warn!("Startup progress: {e}");
    }
}
pub fn tilt() -> f32 {
    activity_int("tiltValue") as f32 / 1000.
}
pub(super) fn activity_int(name: &str) -> i32 {
    let app = bevy::window::ANDROID_APP.get().unwrap();
    // Android owns this global reference and VM.
    let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return 0;
    };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let Ok(mut env) = vm.attach_current_thread() else {
        return 0;
    };
    match env
        .call_method(&activity, name, "()I", &[])
        .and_then(|v| v.i())
    {
        Ok(value) => value,
        Err(_) => {
            let _ = env.exception_clear();
            0
        }
    }
}
// NativeActivity can send only ContentRectChanged on a display resize.
// winit 0.30 ignores that event, so reconcile the actual decor size too.
pub fn resize(
    mut primary: Single<(Entity, &mut Window)>,
    time: Res<Time<Real>>,
    mut next: Local<f64>,
    mut events: EventWriter<bevy::window::WindowResized>,
) {
    if time.elapsed_secs_f64() < *next || !primary.1.focused {
        return;
    }
    *next = time.elapsed_secs_f64() + 0.25;
    let packed = activity_int("surfaceSize") as u32;
    let (w, h) = (packed >> 16, packed & 65535);
    if w < h || h == 0 || primary.1.physical_size() == UVec2::new(w, h) {
        return;
    }
    primary.1.resolution.set_physical_resolution(w, h);
    events.write(bevy::window::WindowResized {
        window: primary.0,
        width: primary.1.width(),
        height: primary.1.height(),
    });
}
pub fn sync(
    nav: Res<crate::transitions::Transition>,
    mut window: Single<&mut Window>,
    mut focused: Local<bool>,
    mut previous_size: Local<Vec2>,
    mut options: ResMut<Options>,
    mut camera: Single<&mut Camera, (With<Camera3d>, Without<crate::scenery::Mirror>)>,
) {
    let render = window.focused || nav.dialog_open();
    if camera.is_active != render {
        camera.is_active = render;
    }
    if window.focused && (!*focused || *previous_size != window.size()) {
        *previous_size = window.size();
        match invoke("readSettings", true, None) {
            Ok(Some(saved)) => {
                if *options != saved {
                    *options = saved;
                }
            }
            Err(e) => error!("Settings read: {e}"),
            _ => (),
        }
    }
    let mode = if options.fast {
        bevy::window::PresentMode::AutoNoVsync
    } else {
        bevy::window::PresentMode::Fifo
    };
    if window.present_mode != mode {
        window.present_mode = mode;
    }
    *focused = window.focused;
}
// Wait before sampling input. Carry small wakeup errors forward, but never
// accumulate catch-up frames when rendering already exceeds the budget.
#[derive(Resource, Default)]
pub struct Pacing {
    pub wait_ms: f32,
    pub hz: i32,
    refresh: Option<Instant>,
}
pub fn pace(
    options: Res<Options>,
    mut clock: Local<Option<(Instant, u64)>>,
    mut pacing: ResMut<Pacing>,
) {
    let period = Duration::from_secs_f64(1. / options.cap as f64);
    let now = Instant::now();
    pacing.wait_ms = 0.;
    if pacing.refresh.is_none_or(|t| now >= t) {
        pacing.hz = activity_int("displayHz");
        pacing.refresh = Some(now + Duration::from_secs(2));
    }
    // The FIFO swapchain already paces a display running at the selected cap.
    // Keep the software cap for faster panels and unknown refresh rates.
    if !options.fast && pacing.hz > 0 && pacing.hz as u64 <= options.cap {
        *clock = None;
        return;
    }
    let mut next = now + period;
    if let Some((deadline, cap)) = *clock {
        if cap == options.cap && now < deadline {
            std::thread::sleep(deadline - now);
            pacing.wait_ms = now.elapsed().as_secs_f32() * 1000.;
            next = deadline + period;
        }
    }
    *clock = Some((next, options.cap));
}
pub fn restore_garage(mut session: ResMut<crate::Session>) {
    let selection = activity_int("garageSelection").clamp(0, 8) as usize;
    session.model = selection / 3;
    session.paint = selection % 3;
}
pub fn save_garage(session: &crate::Session) {
    if let Err(e) = invoke(
        "saveGarage",
        false,
        Some((session.model * 3 + session.paint) as i32),
    ) {
        warn!("Garage save: {e}");
    }
}
pub fn asset_catalog() -> Option<String> {
    let app = bevy::window::ANDROID_APP.get()?;
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread().ok()?;
    let result = env.with_local_frame(4, |env| -> jni::errors::Result<String> {
        let obj = env
            .call_method(&activity, "assetCatalog", "()Ljava/lang/String;", &[])?
            .l()?;
        let string = jni::objects::JString::from(obj);
        let value = env.get_string(&string)?.into();
        Ok(value)
    });
    match result {
        Ok(s) if s.is_empty() => None,
        Ok(s) => Some(s),
        Err(_) => {
            let _ = env.exception_clear();
            Some("{}".into())
        }
    }
}
