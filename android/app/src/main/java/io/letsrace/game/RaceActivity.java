package io.letsrace.game;

import android.app.NativeActivity;
import android.app.Dialog;
import android.media.AudioManager;
import android.hardware.*;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

public final class RaceActivity extends NativeActivity implements SensorEventListener {
    private SettingsDialog settings;
    private GameAudio audio;
    private SensorManager sensors;
    private volatile int tilt;
    private volatile boolean haptic;
    private volatile int[] safe=new int[4];
    private Dialog loading;
    private LoadingView loader;
    private volatile int surface;
    private int stage;
    private volatile String catalog="";
    private volatile long assetBytes;
    public int downloadKB(){
        long bytes=new java.io.File(getApplicationInfo().sourceDir).length()+assetBytes;
        return (int)Math.min(Integer.MAX_VALUE,(bytes+500)/1000);
    }
    private boolean carReady;
    private Thread worker;
    private android.app.AlertDialog prompt;
    public String assetCatalog(){return catalog;}
    public void modelReady(){
        runOnUiThread(()->{
            carReady=true;
            if(loader!=null)loader.progress(stage);
        });
    }
    private void report(String label,long bytes,long total){
        runOnUiThread(()->{
            if(loader!=null && !carReady)loader.transfer(label,bytes,total);
        });
    }
    private void startSync(){
        worker=new Thread(()->{
            String token="";
            try(java.io.InputStream in=getAssets().open("asset-token")){
                token=new java.io.BufferedReader(new java.io.InputStreamReader(in)).readLine().trim();
            }catch(Exception ignored){}
            AssetStore store=new AssetStore(new java.io.File(getNoBackupFilesDir(),"garage-v1"),token,
                this::report,url->(java.net.HttpURLConnection)url.openConnection());
            report("Checking offline garage",0,0);
            final String offline=store.local();
            assetBytes=store.verifiedBytes();
            try{
                android.net.ConnectivityManager cm=getSystemService(android.net.ConnectivityManager.class);
                if(cm.getActiveNetwork()==null)throw new AssetStore.Failure("No internet connection");
                String updated=store.sync();
                assetBytes=store.verifiedBytes();
                publish(updated);
            }catch(InterruptedException stopped){
                Thread.currentThread().interrupt();
            }catch(Exception failure){
                if(Thread.currentThread().isInterrupted())return;
                String reason=failure instanceof AssetStore.Failure?failure.getMessage():"Could not update garage";
                runOnUiThread(()->{
                    if(isDestroyed()||isFinishing())return;
                    if(!offline.equals("{}")){
                        android.widget.Toast.makeText(this,reason+" · Using saved cars",android.widget.Toast.LENGTH_SHORT).show();
                        publish(offline);
                        return;
                    }
                    prompt=new android.app.AlertDialog.Builder(this,android.R.style.Theme_Material_Dialog_Alert)
                        .setTitle("Car download").setMessage(reason+". Retry or drive the built-in cars for now.")
                        .setCancelable(false).setPositiveButton("Retry",(d,i)->startSync())
                        .setNegativeButton("Play offline",(d,i)->publish(offline)).show();
                });
            }
        },"garage-sync");
        worker.start();
    }
    private void publish(String paths){
        report("Preparing garage",0,0);
        catalog=paths;
    }
    public void credits(){
        runOnUiThread(()->{
            if(isDestroyed()||isFinishing())return;
            prompt=new android.app.AlertDialog.Builder(this,android.R.style.Theme_Material_Dialog_Alert)
                .setTitle("Car and scenery credits")
                .setMessage("BMW M4 Widebody | www.vecarz.com — vecarz, CC BY-NC-SA 4.0. Repacked with 18 textures.\n\n2019 Bugatti Divo — Ddiaz Design, CC BY-NC-SA 4.0.\n\n2021 Lamborghini Countach LPI 800-4 — Lexyc16, CC BY-NC 4.0.\n\nIn-game changes include scaling, lighting, paint and impact deformation. Same licenses apply.\nhttps://creativecommons.org/licenses/by-nc-sa/4.0/\nhttps://creativecommons.org/licenses/by-nc/4.0/\n\nSakura Tree 01 - Low Poly Model by Jogoss\nhttps://sketchfab.com/3d-models/147ae7d0d332456a99ec6195e9b0cd4f\n\nOak trees by DJMaesen\nhttps://sketchfab.com/3d-models/d841c3bcc5324daebee50f45619e05fc\n\nTrees adapted for scale, mesh batching, texture sampling and lighting. Both CC BY 4.0\nhttps://creativecommons.org/licenses/by/4.0/")
                .setPositiveButton("Close",null).show();
        });
    }
    public int profileRender(){
        int fps = getSharedPreferences("lr-settings-v1", MODE_PRIVATE).getInt("FPS", 0);
        return getIntent().getBooleanExtra("profile_render", fps == 2) ? 1 : 0;
    }
    public int surfaceSize(){ return surface; }
    public int captureTick(){return getIntent().getIntExtra("capture_frame",-1)+1;}
    public int auditLayers(){return captureTick()>0 && getIntent().getBooleanExtra("audit_layers",false)?1:0;}
    public int driveProbe(){return captureTick()>0 && getIntent().getBooleanExtra("drive_probe",false)?1:0;}
    public int captureAo(){return captureTick()>0 && getIntent().getBooleanExtra("capture_ao",false)?1:0;}
    public int compareResolve(){return captureTick()>0 && getIntent().getBooleanExtra("compare_resolve",false)?1:0;}
    public int probePause(){return captureTick()>0 && getIntent().getBooleanExtra("probe_pause",false)?1:0;}
    public int captureDrift(){return getIntent().getIntExtra("capture_drift",0);}
    public int captureReady(){return captureReady?1:0;}
    private volatile boolean captureReady;
    public int displayHz(){return Math.round(getWindowManager().getDefaultDisplay().getRefreshRate());}
    public void loadingStage(int value) {
        runOnUiThread(()->{
            stage=Math.max(stage,value);
            if(loader!=null && carReady) loader.progress(stage);
        });
    }

    private void showLoading() {
        loading = new Dialog(this, android.R.style.Theme_Material_NoActionBar_Fullscreen);
        loading.setCancelable(false);
        Window cover = loading.getWindow();
        cover.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE);
        cover.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        cover.setWindowAnimations(0);
        cover.setBackgroundDrawableResource(R.color.loading_background);
        WindowManager.LayoutParams layout=cover.getAttributes();
        layout.layoutInDisplayCutoutMode=Build.VERSION.SDK_INT>=30?
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS:
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        cover.setAttributes(layout);
        if(Build.VERSION.SDK_INT>=30)cover.setDecorFitsSystemWindows(false);
        cover.getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY |
            View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
        loader=new LoadingView(this,()->{
            if(loading!=null){loading.dismiss();loading=null;loader=null;captureReady=true;}
        });
        loading.setContentView(loader);
        loading.show();
        loader.progress(0);
    }

    public void garageReady() {
        audio.garageReady=true;
        loadingStage(100);
    }

    // Called from the Bevy app thread. Only touch the view hierarchy on the UI thread.
    public void showSettings() {
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed() || settings != null) return;
            audio.cue(RaceMixer.OPEN);
            settings = new SettingsDialog(this);
            settings.setOnDismissListener(dialog -> { settings = null; audio.cue(RaceMixer.CLOSE); immersive(); });
            settings.show();
        });
    }

    public int[] readSettings() {
        int[] values=Preferences.read(this).gameValues();
        if (captureTick()>0 && getIntent().getBooleanExtra("capture_fast",false)) values[2]=2;
        System.arraycopy(safe,0,values,20,4);
        return values;
    }
    public void audioFrame(int word){audio.frame=word;}
    public int tiltValue(){return tilt;}
    public void orbitSound(){audio.cue(RaceMixer.SWIPE);}
    public void victoryImpact(){audio.cue(RaceMixer.FINISH);}
    public int garageSelection(){return getPreferences(MODE_PRIVATE).getInt("garage",0);}
    public void saveGarage(int value){
        if(value!=garageSelection()) audio.cue(RaceMixer.PAINT);
        getPreferences(MODE_PRIVATE).edit().putInt("garage",value).apply();
    }
    public void ignition(){audio.cue(RaceMixer.IGNITION);}
    public void clickSound(){
        audio.cue(RaceMixer.CLICK);
        if(haptic) runOnUiThread(()->getWindow().getDecorView().performHapticFeedback(
            android.view.HapticFeedbackConstants.VIRTUAL_KEY));
    }
    private android.view.Surface gameSurface;
    private void requestCadence(Preferences.Draft draft) {
        if (Build.VERSION.SDK_INT >= 30 && gameSurface != null && gameSurface.isValid()) {
            float target = draft.get(Preferences.RATE) == 0 ? 30f : 60f;
            gameSurface.setFrameRate(target, android.view.Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
        }
    }
    @Override public void surfaceCreated(android.view.SurfaceHolder holder) {
        super.surfaceCreated(holder);
        gameSurface = holder.getSurface();
        requestCadence(Preferences.read(this));
    }
    @Override public void surfaceDestroyed(android.view.SurfaceHolder holder) {
        gameSurface = null;
        super.surfaceDestroyed(holder);
    }
    void applySound(Preferences.Draft draft){
        requestCadence(draft); audio.volumes(draft); audio.cue(RaceMixer.APPLY); configureSensors(draft);
    }
    private void configureSensors(Preferences.Draft d){
        haptic=d.get(Preferences.HAPTIC)==1;
        sensors.unregisterListener(this);tilt=0;
        if(d.get(Preferences.STEER)==2){
            Sensor gravity=sensors.getDefaultSensor(Sensor.TYPE_GRAVITY);
            if(gravity==null)gravity=sensors.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
            if(gravity!=null)sensors.registerListener(this,gravity,SensorManager.SENSOR_DELAY_GAME);
        }
    }
    public void onAccuracyChanged(Sensor sensor,int accuracy){}
    public void onSensorChanged(SensorEvent event){
        int rotation=getWindowManager().getDefaultDisplay().getRotation();
        float axis=rotation==1?event.values[1]:rotation==3?-event.values[1]:
            rotation==2?-event.values[0]:event.values[0];
        tilt=Math.round(tilt*.65f+Math.max(-1000,Math.min(1000,axis*190))*.35f);
    }
    @Override protected void onResume(){
        super.onResume();audio.resume();configureSensors(Preferences.read(this));
    }
    @Override protected void onPause(){
        sensors.unregisterListener(this);tilt=0;audio.pause();super.onPause();
    }
    @Override protected void onDestroy() {
        if(worker!=null)worker.interrupt();
        if(prompt!=null)prompt.dismiss();
        if (loading != null) loading.dismiss();
        if (settings != null) settings.dismiss();
        audio.destroy();
        super.onDestroy();
    }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        audio=new GameAudio(this);
        sensors=getSystemService(SensorManager.class);
        setVolumeControlStream(AudioManager.STREAM_MUSIC);
        getWindow().getDecorView().addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->
            surface=((r-l)<<16)|(b-t));
        getWindow().getDecorView().setOnApplyWindowInsetsListener((v,insets)->{
            android.view.DisplayCutout c=insets.getDisplayCutout();
            safe=c==null?new int[4]:new int[]{c.getSafeInsetLeft(),c.getSafeInsetTop(),
                c.getSafeInsetRight(),c.getSafeInsetBottom()};
            return v.onApplyWindowInsets(insets);
        });
        Window window = getWindow();
        WindowManager.LayoutParams params = window.getAttributes();
        params.layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= 30
            ? WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            : WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        window.setAttributes(params);
        window.setStatusBarColor(Color.TRANSPARENT);
        window.setNavigationBarColor(Color.TRANSPARENT);
        window.setStatusBarContrastEnforced(false);
        window.setNavigationBarContrastEnforced(false);
        if (Build.VERSION.SDK_INT >= 30) window.setDecorFitsSystemWindows(false);
        immersive();
        if (Build.VERSION.SDK_INT >= 31) getSplashScreen().setOnExitAnimationListener(screen -> screen.remove());
        showLoading();
        startSync();
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) immersive();
    }

    private void immersive() {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController bars = getWindow().getInsetsController();
            if (bars == null) return;
            bars.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            bars.hide(WindowInsets.Type.systemBars());
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN |
                View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN |
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
        }
    }
}
