package io.letsrace.game;

import android.app.NativeActivity;
import android.app.Dialog;
import android.view.Gravity;
import android.widget.FrameLayout;
import android.widget.ProgressBar;
import android.content.res.ColorStateList;
import android.media.AudioManager;
import android.media.ToneGenerator;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

public final class RaceActivity extends NativeActivity {
    private SettingsDialog settings;
    private ToneGenerator tone;
    private Dialog loading;

    private void showLoading() {
        loading = new Dialog(this, android.R.style.Theme_Material_NoActionBar_Fullscreen);
        loading.setCancelable(false);
        Window cover = loading.getWindow();
        cover.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE);
        cover.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        cover.setWindowAnimations(0);
        cover.setBackgroundDrawableResource(R.drawable.loading);
        cover.getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY |
            View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
        FrameLayout root = new FrameLayout(this);
        ProgressBar progress = new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);
        progress.setIndeterminate(true);
        progress.setIndeterminateTintList(ColorStateList.valueOf(0xffdacf9f));
        float dp = getResources().getDisplayMetrics().density;
        FrameLayout.LayoutParams placement = new FrameLayout.LayoutParams(
            Math.round(132*dp), Math.round(6*dp), Gravity.CENTER);
        progress.setTranslationY(24*dp);
        root.addView(progress,placement);
        loading.setContentView(root);
        loading.show();
    }

    public void garageReady() {
        runOnUiThread(() -> {
            if (loading != null) {
                loading.dismiss();
                loading = null;
            }
        });
    }

    // Called from the Bevy app thread. Only touch the view hierarchy on the UI thread.
    public void showSettings() {
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed() || settings != null) return;
            settings = new SettingsDialog(this);
            settings.setOnDismissListener(dialog -> { settings = null; immersive(); });
            settings.show();
        });
    }

    public int[] readSettings() {
        return Preferences.read(this).gameValues();
    }

    public void startSound() { playCue(ToneGenerator.TONE_PROP_BEEP); }
    public void finishSound() { playCue(ToneGenerator.TONE_PROP_BEEP2); }

    private void playCue(int cue) {
        runOnUiThread(() -> {
            if (isDestroyed()) return;
            Preferences.Draft p = Preferences.read(this);
            int volume = p.get(Preferences.MASTER) * p.get(Preferences.EFFECTS) / 100;
            if (volume == 0) return;
            try {
                if (tone != null) tone.release();
                tone = new ToneGenerator(AudioManager.STREAM_MUSIC, volume);
                tone.startTone(cue, 220);
            } catch (RuntimeException unavailable) {
                tone = null;
            }
        });
    }

    @Override protected void onDestroy() {
        if (loading != null) loading.dismiss();
        if (settings != null) settings.dismiss();
        if (tone != null) tone.release();
        super.onDestroy();
    }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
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
