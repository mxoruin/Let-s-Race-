package io.letsrace.game;

/** Mono PCM synth. All oscillator and filter state belongs to the audio thread. */
final class RaceMixer {
    static final int RATE=24000;
    static final int CLICK=1, APPLY=2, OPEN=3, CLOSE=4, IGNITION=5, SWIPE=6,
        PAINT=7, SHIFT=8, LAP=9, FINISH=10, HIT=11, LIFT=12, PEDAL=13, SPLASH=14;
    private static final float[] SINE=new float[4096];
    static {
        for(int i=0;i<SINE.length;i++) SINE[i]=(float)Math.sin(2*Math.PI*i/SINE.length);
    }
    private static float sine(float phase){return SINE[(int)(phase*4096)&4095];}
    private int seed=142571;
    private float noise(){
        seed^=seed<<13;seed^=seed>>>17;seed^=seed<<5;
        return seed*4.656613e-10f;
    }

    // At most eight overlapping transients. Reuse slots instead of creating tracks per tap.
    private static final class Voice {
        float phase,hz,sweep,gain,decay,hiss,low;
        void set(float start,float end,float seconds,float level,float texture) {
            phase=low=0; hz=start; sweep=(end-start)/(seconds*RATE);
            gain=level;decay=(float)Math.exp(-5/(seconds*RATE));hiss=texture;
        }
        float sample(float n){
            if(gain<0.00015f)return 0;
            hz=Math.max(24,hz+sweep);phase+=hz/RATE;gain*=decay;
            low+=0.24f*(n-low);
            return gain*((1-hiss)*sine(phase)+hiss*(low+0.27f*n));
        }
    }
    private final Voice[] voices=new Voice[8];
    private int slot;
    private final short[] theme,clutch;
    private int playhead;
    private float musicGain,shiftCursor,shiftRate=1;
    private final short[][] exhaust;
    private final float[] cursors=new float[3];
    RaceMixer(short[] theme,short[] clutch,short[] six,short[] twelve,short[] sixteen){
        this.exhaust=new short[][]{six,twelve,sixteen};
        this.theme=theme;this.clutch=clutch;shiftCursor=clutch.length;
        for(int i=0;i<voices.length;i++)voices[i]=new Voice();
    }
    private void sound(float a,float b,float length,float level,float rough){
        voices[slot++&7].set(a,b,length,level,rough);
    }
    void cue(int id){
        switch(id){
            case CLICK:sound(880,350,.064f,.17f,.44f);break;
            case APPLY:sound(670,1240,.28f,.21f,.07f);break;
            case OPEN:sound(260,980,.24f,.2f,.32f);break;
            case CLOSE:sound(690,225,.21f,.19f,.32f);break;
            case IGNITION:
                gear=0;speed=0;rev=42;boost=1;
                sound(84,230,.67f,.4f,.42f);sound(940,320,.1f,.24f,.63f);break;
            case SWIPE:sound(225,85,.27f,.15f,.94f);break;
            case PAINT:sound(1240,160,.45f,.34f,.93f);break;
            case SHIFT:shiftCursor=0;cut=1;break;
            case LAP:sound(770,1450,.38f,.26f,.09f);break;
            case FINISH:sound(440,1560,.75f,.36f,.15f);sound(120,50,.6f,.28f,.6f);break;
            case HIT:sound(118,26,.42f,.51f,.54f);sound(570,90,.18f,.31f,.8f);break;
            case LIFT:sound(155,57,.22f,.28f,.8f);break;
            case PEDAL:sound(240,58,.09f,.18f,.56f);break;
            case SPLASH:sound(290,85,.43f,.31f,.99f);break;
        }
    }

    private int last=-1,gear;
    private float speed,rev=62,phase,drive,load,cut,boost,wind,road,rumble,
        rain,wet,slip,squeal,kerb,impact,drop,dropPhase,idle;
    private static final int[] LIMIT={48,81,117,150,178,201,224};
    private void events(int f){
        if(f==last)return;
        int mode=f&3, changed=f^last;
        if(last!=-1){
            if((changed&3)!=0){
                // The victory reel sends FINISH when the last letter settles.
                if(mode==2)cue(CLOSE);
                else if(mode==0 || (last&3)==2)cue(OPEN);
            }
            if(mode==1 && (last&3)==1){
                if((changed&(7<<22))!=0 && (f>>22&7)>(last>>22&7))cue(LAP);
                if((changed&(1<<28)&f)!=0)cue(HIT);
                if((changed&(1<<27)&f)!=0)cue(CLICK);
                if((changed&0xc00)!=0)cue((last&1024)!=0 && speed>35?LIFT:PEDAL);
                if((f>>17&15)>8 && (last>>17&15)<=8 && speed>25)cue(SPLASH);
            }
        }
        last=f;
    }

    void render(short[] pcm,int frame,float master,float engine,float fx,float environment,float music){
        events(frame);
        int mode=frame&3;
        boolean racing=mode==1, gas=racing && (frame&1024)!=0, brake=racing && (frame&2048)!=0;
        int target=racing?(frame>>2&255):0;
        float spray=racing?(frame>>17&15)/15f:0;
        float skid=racing?Math.min(1,(frame>>12&31)/18f+(brake?.75f:0)):0;
        boolean edge=racing && (frame&(1<<21))!=0;
        boolean wall=racing && (frame&(1<<28))!=0;
        int nextGear=Math.max(0,(frame>>>29)-1);
        // Fleet order is M4 straight-six, Countach V12, Divo W16.
        int model=Math.min(2,(frame>>>25)&3);
        short[] loop=exhaust[model];
        float pitch=model==0?.79f:model==1?1.58f:1.88f;
        float targetMusic=mode==0?music:0;
        if(racing && gear!=nextGear){
            shiftRate=(model==0?1f:model==1?1.18f:.86f)*(nextGear<gear?.92f:1);
            if(nextGear<gear)boost=.38f;
            gear=nextGear;cue(SHIFT);
        }
        for(int i=0;i<pcm.length;i++){
            float n=noise();
            speed+=(target-speed)*.00048f;
            float velocity=speed/218f;
            drive+=((racing?1:mode==0?.24f:0)-drive)*.00055f;
            load+=((gas&&!brake?1:0)-load)*.00062f;
            cut*=.99935f;boost*=.9998f;
            idle+=1.67f/RATE;if(idle>=1)idle--;
            float hz=(61+3*sine(idle)+speed*336/LIMIT[gear]+load*31+boost*122)*pitch;
            rev+=(hz-rev)*.0009f;
            phase+=rev/RATE;if(phase>=4)phase-=4;
            rumble+=.09f*(n-rumble);
            float motor;
            if(model==1){
                motor=.34f*sine(phase)+.28f*sine(phase*2)+.18f*sine(phase*3)
                    +load*.13f*sine(phase*5)+.17f*sine(phase*.5f)+rumble*.28f;
            }else if(model==2){
                motor=.39f*sine(phase*.25f)+.30f*sine(phase*.5f)+.22f*sine(phase)
                    +.11f*sine(phase*2)+rumble*.65f+load*.05f*(n-road);
            }else{
                motor=.43f*sine(phase+.06f*sine(phase*.5f))+.27f*sine(phase*2)
                    +.16f*sine(phase*3)+.19f*sine(phase*.5f)+rumble*(.42f+.3f*load);
            }
            if(loop.length>1){
                float cursor=cursors[model];
                int idx=(int)cursor;
                int next=idx+1==loop.length?0:idx+1;
                float sample=loop[idx]+(loop[next]-loop[idx])*(cursor-idx);
                cursor+=Math.min(1.85f,.26f+rev/(pitch*310));
                cursors[model]=cursor>=loop.length?cursor-loop.length:cursor;
                motor=motor*.28f+sample*(1.64f/32768);
            }
            motor*=drive*(.32f+.27f*load+.06f*boost)*(1-.78f*cut);

            wind+=.024f*(n-wind);road+=.24f*(n-road);
            rain+=((racing||mode==3?1:mode==0?.17f:0)-rain)*.0003f;
            wet+=(spray-wet)*.00065f;slip+=(skid-slip)*.0009f;
            kerb+=((edge?1:0)-kerb)*.001f;impact+=((wall?1:0)-impact)*.001f;
            if(n>.99955f){drop=.063f;dropPhase=0;}
            dropPhase+=.072f;drop*=.987f;
            float air=rain*((n-road)*.022f+wind*.11f+drop*sine(dropPhase))
                +velocity*(wind*.51f+road*.095f)+wet*(n-road)*velocity*.24f;
            squeal+=(965+160*sine(idle*4)+230*velocity+82*n)/RATE;
            if(squeal>=1)squeal--;
            float tyres=Math.min(1,velocity*3)*(slip*(.08f*sine(squeal)+.13f*(n-road))
                +kerb*(.12f*sine(phase*.25f)+.15f*rumble)+impact*.21f*(road-wind));
            float transients=0;
            for(Voice v:voices)transients+=v.sample(n);
            if(shiftCursor<clutch.length){
                transients+=clutch[(int)shiftCursor]*(.64f/32768);
                shiftCursor+=shiftRate;
            }
            musicGain+=(targetMusic-musicGain)*(targetMusic>musicGain?.00019f:.0006f);
            float bed=0;
            if(theme.length>0 && musicGain>.0001f){
                bed=theme[playhead++]*(musicGain/32768);
                if(playhead==theme.length)playhead=0;
            }
            float sample=master*(bed+engine*motor+fx*(tyres+transients)+environment*air);
            pcm[i]=(short)(31000*sample/(1+Math.abs(sample)));
        }
    }
}
