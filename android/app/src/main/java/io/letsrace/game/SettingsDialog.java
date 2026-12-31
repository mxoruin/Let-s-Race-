package io.letsrace.game;
import static io.letsrace.game.BuildConfig.*;

import android.animation.ValueAnimator;
import android.app.Dialog;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.*;
import android.util.TypedValue;
import android.view.*;
import android.view.animation.PathInterpolator;
import android.widget.*;
import java.util.EnumMap;
import static android.view.ViewGroup.LayoutParams.*;
import static io.letsrace.game.Preferences.*;

/** Native overlay. Draft changes stay local until Apply. */
final class SettingsDialog extends Dialog {
    private static final String[] NAMES={"Audio","Graphics","Camera","Controls","Gameplay"};
    private static final int[] ICONS={R.drawable.tab_audio,R.drawable.tab_graphics,
        R.drawable.tab_camera,R.drawable.tab_controls,R.drawable.tab_gameplay};
    private final PathInterpolator ease=new PathInterpolator(.2f,.8f,.2f,1);
    private final RaceActivity host;
    private final Draft values;
    private final ImageView[] icons=new ImageView[5];
    private final EnumMap<Preferences,Row> rows=new EnumMap<>(Preferences.class);
    private int tab=1;
    private final float unit;
    private TextView title,apply,toast;
    private LinearLayout list,nav;
    private ScrollView scroll;
    private View rail;
    private boolean closing;
    private ValueAnimator transition;

    private void slide(View page, boolean enter) {
        if (transition != null) transition.cancel();
        boolean low = values.get(QUALITY)==0;
        transition = ValueAnimator.ofFloat(enter ? 0f : page.getAlpha(), enter ? 1f : 0f);
        transition.setDuration(low ? (enter ? 280 : 220) : (enter ? 150 : 110));
        transition.setInterpolator(enter ? ease : new PathInterpolator(.4f,0,1,1));
        transition.addUpdateListener(anim -> {
            float alpha = (float)anim.getAnimatedValue();
            page.setAlpha(alpha);
            if (!low) {
                page.setTranslationY(px(12)*(1-alpha));
                if (Build.VERSION.SDK_INT>=31) {
                    float radius=px(4)*(1-alpha);
                    page.setRenderEffect(radius<.1f ? null :
                        RenderEffect.createBlurEffect(radius,radius,Shader.TileMode.CLAMP));
                }
            }
        });
        if (!enter) transition.addListener(new android.animation.AnimatorListenerAdapter(){
            @Override public void onAnimationEnd(android.animation.Animator a){dismiss();}
        });
        transition.start();
    }

    @Override public void onBackPressed(){
        if (closing) return;
        closing=true;
        // Keep consuming input until the last frame of the exit animation.
        slide(findViewById(android.R.id.content),false);
    }

    SettingsDialog(RaceActivity activity) {
        super(activity,android.R.style.Theme_Material_NoActionBar_Fullscreen);
        host=activity;
        values=Preferences.read(host);
        android.util.DisplayMetrics metrics=activity.getResources().getDisplayMetrics();
        unit=Math.min(metrics.heightPixels/360f,metrics.widthPixels/660f);
    }

    private int px(float n){return Math.round(n*unit);}
    private LinearLayout line(boolean vertical){
        LinearLayout l=new LinearLayout(getContext());
        l.setOrientation(vertical?LinearLayout.VERTICAL:LinearLayout.HORIZONTAL);
        if(!vertical) l.setGravity(Gravity.CENTER_VERTICAL);
        return l;
    }
    private TextView text(String s,int size,int color){
        TextView v=new TextView(getContext());
        v.setText(s); v.setTextColor(color); v.setIncludeFontPadding(false);
        v.setGravity(Gravity.CENTER);
        v.setTextSize(TypedValue.COMPLEX_UNIT_PX,px(size));
        return v;
    }
    private GradientDrawable box(int color,int edge,int radius){
        GradientDrawable bg=new GradientDrawable();
        bg.setColor(color); bg.setCornerRadius(px(radius)); bg.setStroke(1,edge);
        return bg;
    }
    private void button(View v,Runnable action){
        v.setSoundEffectsEnabled(false);
        v.setOnClickListener(t->{if (!closing){host.clickSound();action.run();}});
        v.setOnTouchListener((target,e)->{
            float scale=e.getActionMasked()==MotionEvent.ACTION_DOWN?.88f:1;
            if(e.getActionMasked()!=MotionEvent.ACTION_MOVE)
                target.animate().scaleX(scale).scaleY(scale).setDuration(160).setInterpolator(ease);
            return false;
        });
    }
    private LinearLayout.LayoutParams weight(float w){
        return new LinearLayout.LayoutParams(0,MATCH_PARENT,w);
    }
    @Override protected void onCreate(Bundle state){
        super.onCreate(state);
        Window w=getWindow();
        w.setLayout(MATCH_PARENT,MATCH_PARENT);
        WindowManager.LayoutParams params=w.getAttributes();
        params.layoutInDisplayCutoutMode=Build.VERSION.SDK_INT>=30 ?
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS :
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        w.setAttributes(params);
        w.setWindowAnimations(0);
        w.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        w.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
        w.setStatusBarColor(Color.TRANSPARENT);
        w.setNavigationBarColor(Color.TRANSPARENT);
        w.setNavigationBarContrastEnforced(false);
        if(Build.VERSION.SDK_INT>=30) w.setDecorFitsSystemWindows(false);
        w.getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY |
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION |
            View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_FULLSCREEN |
            View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
        FrameLayout root=new FrameLayout(getContext());
        GradientDrawable sky=new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
            new int[]{SLATE,GRAPHITE,INK});
        sky.setGradientType(GradientDrawable.RADIAL_GRADIENT);
        sky.setGradientCenter(.7f,0); sky.setGradientRadius(px(610));
        root.setBackground(sky);
        LinearLayout page=line(true);
        page.setPadding(px(12),px(8),px(16),px(8));
        page.setOnApplyWindowInsetsListener((view,insets)->{
            DisplayCutout cut=insets.getDisplayCutout();
            if(cut!=null) view.setPadding(Math.max(px(12),cut.getSafeInsetLeft()),px(8),
                Math.max(px(16),cut.getSafeInsetRight()),px(8));
            return insets;
        });
        root.addView(page,MATCH_PARENT,MATCH_PARENT);
        LinearLayout header=line(false);
        title=text("",18,WHITE); title.setGravity(Gravity.CENTER_VERTICAL);
        header.addView(title,weight(1));
        TextView close=text("×",28,GOLD);
        close.setContentDescription("Close settings"); button(close,this::onBackPressed);
        header.addView(close,px(44),MATCH_PARENT);
        page.addView(header,MATCH_PARENT,px(47));
        View divider=new View(host);divider.setBackgroundColor(0x18ffffff);
        page.addView(divider,MATCH_PARENT,1);
        LinearLayout body=line(false);
        body.setPadding(0,px(8),0,px(8));
        page.addView(body,new LinearLayout.LayoutParams(MATCH_PARENT,0,1));
        FrameLayout side=new FrameLayout(host);
        nav=line(true);side.addView(nav,MATCH_PARENT,MATCH_PARENT);
        for(int i=0;i<5;i++){
            int index=i;
            ImageView icon=icons[i]=new ImageView(host);
            icon.setImageResource(ICONS[i]);icon.setContentDescription(NAMES[i]);
            icon.setScaleType(ImageView.ScaleType.FIT_CENTER);
            icon.setPadding(px(20),px(5),px(20),px(5));
            button(icon,()->{if(tab!=index){tab=index;render();}});
            nav.addView(icon,new LinearLayout.LayoutParams(MATCH_PARENT,0,1));
        }
        rail=new View(host);rail.setBackgroundColor(GOLD);
        side.addView(rail,new FrameLayout.LayoutParams(px(2),1,Gravity.END));
        side.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->{
            int h=(b-t)/5;
            if(rail.getLayoutParams().height!=h){
                rail.getLayoutParams().height=h; rail.requestLayout();rail.setTranslationY(tab*h);
            }
        });
        body.addView(side,px(64),MATCH_PARENT);
        scroll=new ScrollView(getContext());scroll.setPadding(px(8),0,px(8),0);
        scroll.setVerticalScrollbarThumbDrawable(new ColorDrawable(GOLD));
        list=line(true);scroll.addView(list,MATCH_PARENT,WRAP_CONTENT);
        body.addView(scroll,weight(1));
        LinearLayout footer=line(false);footer.setPadding(px(72),0,0,0);
        TextView brand=text("LET'S RACE",15,CAPTION);
        brand.setTypeface(Typeface.DEFAULT,Typeface.BOLD_ITALIC);brand.setGravity(Gravity.CENTER_VERTICAL);
        footer.addView(brand,weight(1));
        TextView reset=text("RESET DEFAULTS",11,WHITE);reset.setLetterSpacing(.08f);
        reset.setBackground(box(0,MUTED,0));button(reset,this::reset);
        footer.addView(reset,px(146),px(36));
        footer.addView(new Space(host),px(10),1);
        apply=text("APPLY",11,INK);apply.setTypeface(Typeface.DEFAULT_BOLD);
        apply.setLetterSpacing(.08f);apply.setBackgroundColor(GOLD);button(apply,this::save);
        footer.addView(apply,px(98),px(36));
        page.addView(footer,MATCH_PARENT,px(46));
        toast=text("",13,GOLD);toast.setBackground(box(INK,GOLD,0));
        toast.setPadding(px(18),px(10),px(18),px(10));toast.setAlpha(0);
        FrameLayout.LayoutParams bubble=new FrameLayout.LayoutParams(WRAP_CONTENT,WRAP_CONTENT,
            Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
        bubble.bottomMargin=px(60);root.addView(toast,bubble);
        setContentView(root);render();
        View content=findViewById(android.R.id.content);
        content.setAlpha(0f);
        content.post(()->{if(!closing && content.isAttachedToWindow()) slide(content,true);});
    }
    private void render(){
        title.setText(NAMES[tab]+" Settings");
        for(int i=0;i<5;i++){
            icons[i].setColorFilter(i==tab?GOLD:CAPTION);
            icons[i].setBackgroundColor(i==tab?(GOLD & 0xffffff | 0x10000000):0);
            icons[i].setSelected(i==tab);
        }
        if(nav.getHeight()>0)rail.animate().translationY(tab*(nav.getHeight()/5))
            .setInterpolator(ease).setDuration(280);
        rows.clear();list.removeAllViews();scroll.scrollTo(0,0);
        String group="";
        for(Preferences key:Preferences.values()) if(key.tab==tab){
            if(!group.equals(key.section)){
                group=key.section;
                TextView section=text("▦   "+group,12,GOLD);
                section.setGravity(Gravity.CENTER_VERTICAL);section.setLetterSpacing(.07f);
                list.addView(section,MATCH_PARENT,px(31));
            }
            Row row=new Row(key);rows.put(key,row);
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(MATCH_PARENT,px(43));
            lp.bottomMargin=px(5);list.addView(row.view,lp);
            row.view.setAlpha(0);row.view.setTranslationX(px(12));
            row.view.animate().alpha(1).translationX(0).setDuration(280)
                .setStartDelay(Math.min(110,(rows.size()-1)*22)).setInterpolator(ease);
        }
    }
    private final Runnable hide=()->toast.animate().alpha(0).translationY(px(10)).setDuration(200);
    private void notifyUser(String message){
        toast.removeCallbacks(hide);toast.setText(message);toast.setTranslationY(px(10));
        toast.animate().alpha(1).translationY(0).setDuration(200);
        toast.postDelayed(hide,1500);
    }
    private final Runnable saved=()->{apply.setText("APPLY");apply.setBackgroundColor(GOLD);};
    private void save(){
        values.save(host);host.applySound(values);notifyUser("Settings saved");
        apply.removeCallbacks(saved);apply.setText("✓ APPLIED");apply.setBackgroundColor(WHITE);
        apply.postDelayed(saved,1200);
    }
    private void reset(){
        int count=0;
        for(Row row:rows.values()) if(values.get(row.key)!=row.key.initial)
            row.update(row.key.initial,Math.min(150,count++*25));
        notifyUser("Defaults restored");
    }
    private void change(Preferences key,int value){
        if(value<key.min||value>key.max||values.get(key)==value)return;
        rows.get(key).update(value,0);
        if(key==QUALITY && value<3){
            rows.get(DETAIL).update(value,32);
            rows.get(RATE).update(value==0?0:1,64);
            notifyUser(key.format(value)+" graphics selected");
        }else if(key==DETAIL||key==RATE) rows.get(QUALITY).update(3,0);
    }

    private final class Row {
        final Preferences key;
        final LinearLayout view=new LinearLayout(getContext()){
            @Override public boolean dispatchTouchEvent(MotionEvent event){
                if(event.getActionMasked()==MotionEvent.ACTION_DOWN){
                    drawableHotspotChanged(event.getX(),event.getY());
                    setPressed(true);
                }else if(event.getActionMasked()==MotionEvent.ACTION_UP ||
                         event.getActionMasked()==MotionEvent.ACTION_CANCEL) setPressed(false);
                return super.dispatchTouchEvent(event);
            }
        };
        final GradientDrawable bg=box(ROW,0x0cffffff,0);
        final TextView value=text("",13,WHITE);
        final ValueAnimator flash=ValueAnimator.ofArgb(FLASH,ROW);
        View prev,next;
        SeekBar slider;
        Row(Preferences k){
            key=k;view.setGravity(Gravity.CENTER_VERTICAL);view.setPadding(px(12),0,px(12),0);
            view.setBackground(new RippleDrawable(ColorStateList.valueOf((GOLD & 0xffffff | 0x35000000)),bg,null));
            view.setClickable(true);
            TextView label=text(k.label,15,WHITE);label.setGravity(Gravity.CENTER_VERTICAL);
            view.addView(label,weight(6));
            LinearLayout control=line(false);view.addView(control,weight(4));
            if(k.choices.length>0){
                prev=arrow(-1);next=arrow(1);
                control.addView(prev,px(40),MATCH_PARENT);control.addView(value,weight(1));
                control.addView(next,px(40),MATCH_PARENT);
            }else{
                slider=new SeekBar(getContext());slider.setMin(k.min);slider.setMax(k.max);
                slider.setContentDescription(k.label);
                slider.setThumbTintList(ColorStateList.valueOf(GOLD));
                slider.setProgressTintList(ColorStateList.valueOf(GOLD));
                slider.setProgressBackgroundTintList(ColorStateList.valueOf(TRACK));
                slider.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
                    public void onProgressChanged(SeekBar s,int v,boolean user){if(user)change(k,v);}
                    public void onStartTrackingTouch(SeekBar s){s.animate().scaleY(1.25f).setDuration(160);}
                    public void onStopTrackingTouch(SeekBar s){s.animate().scaleY(1).setDuration(160);host.clickSound();}
                });
                control.addView(slider,weight(1));control.addView(value,px(46),MATCH_PARENT);
            }
            flash.setDuration(440);flash.addUpdateListener(a->{
                bg.setColor((int)a.getAnimatedValue());
                bg.setStroke(1,Color.argb((int)(12+140*(1-a.getAnimatedFraction())),218,207,159));
            });
            paint(values.get(k));
        }
        View arrow(int d){
            View v=new View(host){
                private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
                private final Path chevron=new Path();
                @Override protected void onDraw(Canvas canvas){
                    float cx=getWidth()*.5f, cy=getHeight()*.5f;
                    float radius=Math.min(px(12),Math.min(cx,cy));
                    paint.setStyle(Paint.Style.FILL);
                    paint.setColor(isPressed()?GOLD:WHITE);
                    canvas.drawCircle(cx,cy,radius,paint);
                    float dx=d*radius*.16f, dy=radius*.30f;
                    chevron.rewind();
                    chevron.moveTo(cx-dx,cy-dy);
                    chevron.lineTo(cx+dx,cy);
                    chevron.lineTo(cx-dx,cy+dy);
                    paint.setStyle(Paint.Style.STROKE);
                    paint.setStrokeWidth(radius*.14f);
                    paint.setStrokeCap(Paint.Cap.ROUND);
                    paint.setStrokeJoin(Paint.Join.ROUND);
                    paint.setColor(INK);
                    canvas.drawPath(chevron,paint);
                }
                @Override protected void drawableStateChanged(){
                    super.drawableStateChanged();
                    invalidate();
                }
            };
            v.setContentDescription((d<0?"Decrease ":"Increase ")+key.label);
            button(v,()->change(key,values.get(key)+d));
            return v;
        }
        void paint(int n){
            value.setText(key.format(n));
            if(slider!=null)slider.setProgress(n);
            else{
                prev.setEnabled(n>key.min);prev.setAlpha(prev.isEnabled()?1f:.25f);
                next.setEnabled(n<key.max);next.setAlpha(next.isEnabled()?1f:.25f);
            }
        }
        void update(int n,int delay){
            int old=values.put(key,n);
            if(n==old)return;
            paint(n);
            if(slider==null){
                value.setAlpha(.15f);value.setTranslationX(px(n>old?12:-12));
                value.animate().alpha(1).translationX(0).setDuration(260).setStartDelay(delay).setInterpolator(ease);
            }
            if(slider==null||!slider.isPressed()){
                flash.cancel();flash.setStartDelay(delay);flash.start();
            }
        }
    }
}
