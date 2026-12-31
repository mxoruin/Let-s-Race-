package io.letsrace.game;
import static io.letsrace.game.BuildConfig.*;

import android.animation.ValueAnimator;
import android.content.Context;
import android.graphics.*;
import android.os.SystemClock;
import android.view.DisplayCutout;
import android.view.View;
import android.view.WindowInsets;
import android.view.animation.PathInterpolator;
import java.util.Arrays;
import java.util.Collections;

/** The native window draws this before Bevy can present a frame. */
final class LoadingView extends View {
    private static final String TITLE="LET'SRACE", CREDIT="PRESENTS BY HIOTAKU";
    private static final String[] NUMBERS={"0","1","2","3","4","5","6","7","8","9"," "};
    private final String[] messages={
        "Downloading Vroom...", "Feeding Hamsters...", "Installing UwU...",
        "Charging Rizz...", "Adding Extra Vroom...", "Tickling Engines...",
        "Downloading More RAM...", "Deleting Skill Issues...", "Bribing The GPU...",
        "Asking Mom...", "Hold On Pookie...", "Don't Crash Cutie..."
    };
    private final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.SUBPIXEL_TEXT_FLAG);
    private final Typeface heavy=Typeface.create(Typeface.SANS_SERIF,900,false);
    private final PathInterpolator reels=new PathInterpolator(.25f,.5f,.2f,1);
    private final PathInterpolator reveal=new PathInterpolator(.16f,1,.3f,1);
    private final PathInterpolator sweep=new PathInterpolator(.3f,0,.6f,1);
    private final String[][] letters=new String[9][];
    private final int[] digits={10,10,0}, previous={10,10,0};
    private final long[] changed=new long[3];
    private final Runnable done;
    private final boolean reduce=!ValueAnimator.areAnimatorsEnabled();
    private final String version;
    private float w,h,unit,cell,barY,barHeight,row,left,right,bottom;
    private Shader mask,divider,glow,glint,sheen;
    private long start,last,messageAt,finished;
    private String message="Hey Cutie...",outgoing="";
    private int target,nextMessage,displayed=-1;
    private float smooth;
    private boolean closing;

    LoadingView(Context context,Runnable done){
        super(context);
        this.done=done;
        String tag;
        try{tag="v"+context.getPackageManager().getPackageInfo(context.getPackageName(),0).versionName;}
        catch(android.content.pm.PackageManager.NameNotFoundException e){tag="";}
        version=tag;
        Collections.shuffle(Arrays.asList(messages),new java.util.Random(0x4c525f31L));
        for(int i=0;i<9;i++){
            int n=8+i%4;
            if(i==3){letters[i]=new String[]{".","-",":","'"};continue;}
            letters[i]=new String[n];
            for(int j=0;j<n;j++)
                letters[i][j]=Character.toString((char)('A'+(TITLE.charAt(i)-'A'-n+1+j+26)%26));
        }
        setBackgroundColor(LOADING_BACKGROUND);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_YES);
        setContentDescription("Let's Race. Loading");
    }

    private String transfer;
    void transfer(String status,long bytes,long total){
        transfer=status;
        if(total>0){
            int percent=(int)(100.0*bytes/total);
            target=Math.min(99,percent);
            transfer+=String.format(java.util.Locale.ROOT,"   %.1f / %.1f MB   %d%%",bytes/1e6,total/1e6,percent);
        }
        postInvalidateOnAnimation();
    }
    void progress(int value){
        if(value==100)transfer=null;
        target=Math.max(target,Math.min(100,value));
        postInvalidateOnAnimation();
    }

    @Override public WindowInsets onApplyWindowInsets(WindowInsets insets){
        DisplayCutout cut=insets.getDisplayCutout();
        left=cut==null?0:cut.getSafeInsetLeft();
        right=cut==null?0:cut.getSafeInsetRight();
        bottom=cut==null?0:cut.getSafeInsetBottom();
        return insets;
    }
    @Override protected void onSizeChanged(int width,int height,int oldWidth,int oldHeight){
        if(width==0||height==0)return;
        w=width;h=height;
        unit=Math.min(w,2.5f*h);
        cell=.088f*unit;
        barY=.91f*h-.012f*w;
        barHeight=Math.max(1,.0018f*w);
        row=Math.max(12*getResources().getDisplayMetrics().density,.015f*w);
        Shader.TileMode clamp=Shader.TileMode.CLAMP;
        mask=new LinearGradient(0,-cell/2,0,cell/2,new int[]{LOADING_BACKGROUND,0,0,LOADING_BACKGROUND},
            new float[]{0,.14f,.86f,1},clamp);
        divider=new LinearGradient(0,0,1,0,(GOLD & 0xffffff | 0x70000000),(GOLD & 0xffffff | 0x00000000),clamp);
        glow=new RadialGradient(0,0,1,new int[]{0x99ffffff,(GOLD & 0xffffff | 0x30000000),(GOLD & 0xffffff | 0x00000000)},
            new float[]{0,.2f,1},clamp);
        glint=new LinearGradient(-.075f*w,0,.075f*w,0,
            new int[]{0,(GOLD & 0xffffff | 0x50000000),WHITE,(GOLD & 0xffffff | 0x50000000),0},null,clamp);
        sheen=new LinearGradient(-.1f*w,0,.1f*w,0,new int[]{0,0x77ffffff,0},null,clamp);
    }
    private static float fraction(float value){return Math.max(0,Math.min(1,value));}
    private float ease(float t){return reduce?1:reveal.getInterpolation(fraction(t));}
    private void color(int rgb,float alpha){
        ink.setShader(null);ink.setColor(rgb);ink.setAlpha(Math.round(255*fraction(alpha)));
    }
    private void font(float size,float spacing,Paint.Align align){
        ink.setTypeface(Typeface.SANS_SERIF);ink.setTextScaleX(1);
        ink.setTextSize(size);ink.setLetterSpacing(spacing);ink.setTextAlign(align);
    }
    private float baseline(float center){return center-(ink.ascent()+ink.descent())*.5f;}
    private void title(Canvas c,long t){
        float gap=Math.min(.011f*w,.024f*h);
        float micro=Math.max(7*getResources().getDisplayMetrics().density,Math.min(.0085f*w,.02f*h));
        float cy=h*.45f-(gap+micro)/2;
        float x=(w-.418f*unit-.015f*w)/2;
        font(.078f*unit,0,Paint.Align.CENTER);
        ink.setTypeface(heavy);
        float base=baseline(0);
        for(int i=0;i<9;i++){
            if(i==5)x+=.015f*w;
            float width=(i==3?.018f:.05f)*unit;
            float p=reduce?1:reels.getInterpolation(fraction((t-i*55f)/(1300+i*70f)));
            float shift=p<.2f?p*2.1f:p<.57f?.42f+(p-.2f)*.46f/.37f:
                p<.88f?.88f+(p-.57f)*.11f/.31f:.99f+(p-.88f)/12f;
            String[] seq=letters[i];
            float n=shift*(seq.length-1);
            c.save();c.translate(x+width/2,cy);c.skew(-.15838f,0);
            c.clipRect(-width/2,-cell/2,width/2,cell/2);
            for(int k=(int)n;k<=n+1&&k<seq.length;k++){
                ink.setTextScaleX(1);
                ink.setTextScaleX(Math.min(1,width/Math.max(1,ink.measureText(seq[k]))));
                color(i<5?WHITE:GOLD,Math.min(1,p*3.25f)*(.64f+.36f*p));
                float y=base+(k-n)*cell;
                c.drawText(seq[k],0,y,ink);
                if(p<.9f){
                    color(i<5?WHITE:GOLD,.18f*(1-p)*fraction(p*8));
                    c.drawText(seq[k],0,y+cell*.05f*(1-p),ink);
                    c.drawText(seq[k],0,y-cell*.05f*(1-p),ink);
                }
            }
            ink.setShader(mask);ink.setAlpha(255);
            c.drawRect(-width/2,-cell/2,width/2,cell/2,ink);c.restore();
            x+=width;
        }
        float show=ease((t-2300)/650f);
        if(show<=0)return;
        float y=cy+cell/2+gap+micro*.5f;
        font(micro,.30f,Paint.Align.CENTER);color(CAPTION,.65f*show);
        c.drawText(CREDIT,w/2,baseline(y)+micro*.5f*(1-show),ink);
        float inner=ink.measureText(CREDIT)/2+Math.min(.012f*w,.025f*h);
        float line=ease((t-2500)/550f);
        float len=(Math.min(.26f*w,.575f*h)-inner)*line;
        if(len<=0)return;
        ink.setShader(divider);ink.setAlpha((int)(255*line));
        for(int s=-1;s<=1;s+=2){
            c.save();c.translate(w/2+s*inner,y);c.scale(s*len,1);
            c.drawRect(0,0,1,1,ink);c.restore();
        }
    }
    private void roll(Canvas c,String from,String to,float x,float y,float p,float alpha){
        float k=ease(p);
        if(k<1){
            color(STATUS,alpha*(1-k));
            c.drawText(from,x,baseline(y)-row*k,ink);
        }
        color(STATUS,alpha*k);
        c.drawText(to,x,baseline(y)+row*.9f*(1-k),ink);
    }
    private void status(Canvas c,long now,long t){
        float opacity=reduce?1:fraction((t-500)/900f);
        float margin=Math.max(w*.023f,right);
        float y=barY-.011f*w-row/2+4*(1-opacity);
        float size=Math.max(8*getResources().getDisplayMetrics().density,.0082f*w);
        if(transfer==null&&((target==100 && finished==0)||(target<100&&t>1500L*(nextMessage+1)&&nextMessage<messages.length))){
            outgoing=message;
            message=target==100?"Let's Race!":messages[nextMessage++];
            messageAt=now;
            if(target==100)finished=now;
        }
        int percent=(int)smooth;
        if(percent!=displayed){
            displayed=percent;
            for(int i=0,div=1;i<3;i++,div*=10){
                int digit=percent<div&&i>0?10:percent/div%10;
                if(digit!=digits[i]){
                    previous[i]=digits[i];digits[i]=digit;changed[i]=now;
                }
            }
        }
        c.save();c.clipRect(0,y-row/2,w,y+row/2);
        font(size,.06f,Paint.Align.LEFT);
        color(STATUS,opacity);
        if(transfer!=null)c.drawText(transfer,Math.max(w*.023f,left),baseline(y),ink);
        else roll(c,outgoing,message,Math.max(w*.023f,left),y,(now-messageAt)/450f,opacity);
        ink.setTextAlign(Paint.Align.RIGHT);color(STATUS,opacity);
        c.drawText("%",w-margin,baseline(y),ink);
        float pitch=Math.max(size*.75f,w*.0058f);
        for(int i=0;i<3;i++){
            roll(c,NUMBERS[previous[i]],NUMBERS[digits[i]],w-margin-size-i*pitch,
                y,(now-changed[i])/140f,opacity);
        }
        c.restore();
        float head=w*smooth/100;
        color(WHITE,.063f*opacity);c.drawRect(0,barY,w,barY+barHeight,ink);
        color(GOLD,opacity);c.drawRect(0,barY,head,barY+barHeight,ink);
        if(!reduce){
            float strength=finished==0?1:1-fraction((now-finished)/700f);
            c.save();c.translate(head,barY+barHeight/2);
            ink.setAlpha((int)(255*opacity*strength));ink.setShader(glint);
            c.drawRect(-.075f*w,-.5f,.075f*w,.5f,ink);
            c.scale(.06f*w,.01f*w);ink.setShader(glow);c.drawRect(-1,-1,1,1,ink);c.restore();
            if(finished==0){
                float k=sweep.getInterpolation((t%2100)/2100f);
                c.save();c.clipRect(0,barY,head,barY+barHeight);
                c.translate(w*(1.2f*k-.1f),barY);ink.setShader(sheen);
                c.drawRect(-w*.1f,0,w*.1f,barHeight,ink);c.restore();
            }
        }
        font(Math.max(6*getResources().getDisplayMetrics().density,.0048f*w),.03f,Paint.Align.RIGHT);
        color(CAPTION,.4f*(reduce?1:fraction((t-800)/800f)));
        c.drawText(version,w-margin,baseline(.955f*h-bottom/2),ink);
    }
    @Override protected void onDraw(Canvas c){
        long now=SystemClock.uptimeMillis();
        if(start==0)start=last=now;
        long t=now-start;
        smooth+=(target-smooth)*(1-(float)Math.exp(-.009*(now-last)));
        if(reduce||target-smooth<.05f)smooth=target;
        last=now;
        title(c,t);status(c,now,t);
        if(!closing&&finished!=0&&(reduce||(t>=3050&&now-finished>=750))){
            closing=true;
            animate().alpha(0).setDuration(reduce?0:140).withEndAction(done);
        }else if(!closing&&!reduce)postInvalidateOnAnimation();
    }
}
