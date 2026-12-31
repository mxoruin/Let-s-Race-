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
    public int surfaceSize(){ return surface; }
    public void loadingStage(int value) {
        runOnUiThread(()->{
            stage=Math.max(stage,value);
            if(loader!=null) loader.progress(stage);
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
            if(loading!=null){loading.dismiss();loading=null;loader=null;}
        });
        loading.setContentView(loader);
        loading.show();
        loader.progress(stage);
    }

    public void garageReady() {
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
        System.arraycopy(safe,0,values,20,4);
        return values;
    }
    public void audioFrame(int word){audio.frame=word;}
    public int tiltValue(){return tilt;}
    public void orbitSound(){audio.cue(RaceMixer.SWIPE);}
    public void victoryImpact(){audio.cue(RaceMixer.FINISH);}
    public int garageSelection(){return getPreferences(MODE_PRIVATE).getInt("garage",0);}
    public void saveGarage(int value){getPreferences(MODE_PRIVATE).edit().putInt("garage",value).apply();}
    public void ignition(){audio.cue(RaceMixer.IGNITION);}
    public void clickSound(){
        audio.cue(RaceMixer.CLICK);
        if(haptic) runOnUiThread(()->getWindow().getDecorView().performHapticFeedback(
            android.view.HapticFeedbackConstants.VIRTUAL_KEY));
    }
    void applySound(Preferences.Draft draft){
        audio.volumes(draft); audio.cue(RaceMixer.APPLY); configureSensors(draft);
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
