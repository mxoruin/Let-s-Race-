package io.letsrace.game;

import android.content.Context;
import android.content.SharedPreferences;
import java.util.EnumMap;

enum Preferences {
    MASTER(0,"Volume","Master Volume",90,0,100),
    EFFECTS(0,"Volume","Effects Volume",80,0,100),
    QUALITY(1,"Basic","Graphics Quality",1,"Low","High","Max","Custom"),
    SCREEN(1,"Basic","Screen Mode",0,"Full Screen"),
    RATE(1,"Basic","Frame Rate",1,"30 FPS","60 FPS"),
    DETAIL(1,"Advanced Graphics","Scenery Detail",1,"Low","High","Max"),
    FPS(1,"Advanced Graphics","FPS Counter",0,"Off","On"),
    CAMERA(2,"Camera","Camera Mode",0,"Chase","Hood","Bumper"),
    FOV(2,"Camera","Field of View",50,35,90),
    STEER(3,"Basic","Steering Mode",0,"Buttons"),
    SENSITIVITY(3,"Advanced Controls","Steering Sensitivity",65,10,100),
    OPACITY(3,"Advanced Controls","Control Opacity",85,20,100),
    MODE(4,"Race Settings","Game Mode",0,"Time Trial"),
    LAPS(4,"Race Settings","Laps",0,"1","2","3","5");

    final int tab, initial, min, max;
    final String section, label;
    final String[] choices;
    Preferences(int tab,String section,String label,int initial,String... choices) {
        this(tab,section,label,initial,0,choices.length-1,choices);
    }
    Preferences(int tab,String section,String label,int initial,int min,int max,String... choices) {
        this.tab=tab; this.section=section; this.label=label; this.initial=initial;
        this.min=min; this.max=max; this.choices=choices;
    }
    String format(int v) { return choices.length>0 ? choices[v] : v+(this==FOV?"°":"%"); }

    static final class Draft extends EnumMap<Preferences,Integer> {
        Draft(){super(Preferences.class);}
        int[] gameValues() {
            return new int[]{get(DETAIL),get(FPS),get(RATE),get(CAMERA),get(FOV),
                get(SENSITIVITY),get(OPACITY),Integer.parseInt(LAPS.format(get(LAPS)))};
        }
        void save(Context c) {
            SharedPreferences.Editor editor=store(c).edit();
            for(Preferences key:valuesList()) editor.putInt(key.name(),get(key));
            editor.apply();
        }
    }
    private static Preferences[] valuesList(){return values();}
    private static SharedPreferences store(Context c){
        return c.getSharedPreferences("lr-settings-v1",Context.MODE_PRIVATE);
    }
    static Draft read(Context c){
        Draft draft=new Draft();
        SharedPreferences store=store(c);
        for(Preferences k:values()){
            int n=store.getInt(k.name(),k.initial);
            draft.put(k,n>=k.min && n<=k.max?n:k.initial);
        }
        return draft;
    }
}
