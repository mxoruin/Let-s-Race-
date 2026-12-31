package io.letsrace.game;

import android.content.Context;
import android.media.*;
import android.os.Process;
import java.util.concurrent.atomic.AtomicInteger;

/** AudioTrack runs independently of the graphics frame rate. */
final class GameAudio {
    private final AudioManager manager;
    private final AudioAttributes attrs=new AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_GAME).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build();
    private final AudioFocusRequest focus;
    volatile int frame;
    volatile boolean garageReady;
    private volatile float music;
    private final android.content.res.Resources resources;
    private volatile float master,engine,fx,environment;
    private volatile boolean active,focused;
    private final AtomicInteger pending=new AtomicInteger();
    private Thread worker;

    GameAudio(Context c){
        resources=c.getResources();
        manager=c.getSystemService(AudioManager.class);
        focus=new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attrs).setOnAudioFocusChangeListener(change->focused=change>0).build();
        volumes(Preferences.read(c));
    }
    void volumes(Preferences.Draft d){
        master=d.get(Preferences.MASTER)/100f;
        engine=d.get(Preferences.ENGINE)/100f;
        music=d.get(Preferences.MUSIC)/100f;
        fx=d.get(Preferences.EFFECTS)/100f;
        environment=d.get(Preferences.ENVIRONMENT)/100f;
    }
    void cue(int id){ pending.getAndUpdate(old->old|(1<<id)); }
    void resume(){
        active=true;
        focused=manager.requestAudioFocus(focus)==AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
        if(worker==null||!worker.isAlive()){
            worker=new Thread(this::stream,"RaceAudio"); worker.start();
        }
    }
    void pause(){
        active=false;focused=false;pending.set(0);
        manager.abandonAudioFocusRequest(focus);
    }
    void destroy(){pause();if(worker!=null)worker.interrupt();}
    // Decode mono PCM once on the worker, never on a gear change.
    private short[] clip(int id){
        try(java.io.InputStream in=resources.openRawResource(id);
            java.io.ByteArrayOutputStream data=new java.io.ByteArrayOutputStream()){
            byte[] buf=new byte[16384];
            for(int n;(n=in.read(buf))!=-1;)data.write(buf,0,n);
            short[] samples=new short[data.size()/2];
            java.nio.ByteBuffer.wrap(data.toByteArray()).order(java.nio.ByteOrder.LITTLE_ENDIAN)
                .asShortBuffer().get(samples);
            return samples;
        }catch(java.io.IOException e){
            android.util.Log.w("RaceAudio","Sample unavailable",e);
            return new short[0];
        }
    }
    private void stream(){
        RaceMixer mixer=new RaceMixer(clip(R.raw.dusk),clip(R.raw.clutch),
            clip(R.raw.six),clip(R.raw.twelve),clip(R.raw.sixteen));
        Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO);
        int mono=AudioFormat.CHANNEL_OUT_MONO, pcm=AudioFormat.ENCODING_PCM_16BIT;
        AudioTrack track=null;
        try {
            int min=AudioTrack.getMinBufferSize(RaceMixer.RATE,mono,pcm);
            track=new AudioTrack.Builder().setAudioAttributes(attrs)
                .setAudioFormat(new AudioFormat.Builder().setSampleRate(RaceMixer.RATE)
                .setChannelMask(mono).setEncoding(pcm).build())
                .setBufferSizeInBytes(Math.max(3840,min)).build();
            short[] samples=new short[480];
            while(!Thread.currentThread().isInterrupted()){
                if(!active||!focused){
                    if(track.getPlayState()==AudioTrack.PLAYSTATE_PLAYING){track.pause();track.flush();}
                    Thread.sleep(30);continue;
                }
                if(track.getPlayState()!=AudioTrack.PLAYSTATE_PLAYING)track.play();
                for(int mask=pending.getAndSet(0);mask!=0;mask&=mask-1)
                    mixer.cue(Integer.numberOfTrailingZeros(mask));
                mixer.render(samples,frame,master,engine,fx,environment,garageReady?music:0);
                int offset=0;
                while(offset<samples.length){
                    int n=track.write(samples,offset,samples.length-offset);
                    if(n<=0)return;
                    offset+=n;
                }
            }
        }catch(InterruptedException stopped){Thread.currentThread().interrupt();}
        catch(RuntimeException failure){android.util.Log.e("RaceAudio","Audio output unavailable",failure);}
        finally{if(track!=null)track.release();}
    }
}
