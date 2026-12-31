package io.letsrace.game;

import java.nio.*;
import java.nio.file.*;
import java.util.*;

/** Render deterministic samples without starting Android or a speaker. */
public class RaceMixerTest {
    static short[] load(String name)throws Exception {
        byte[] bytes=Files.readAllBytes(Paths.get("android/app/src/main/res/raw/"+name+".pcm"));
        short[] samples=new short[bytes.length/2];
        ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(samples);
        return samples;
    }
    static boolean silent(short[] samples){
        for(short s:samples)if(s!=0)return false;
        return true;
    }
    public static void main(String[] args)throws Exception{
        short[] music=load("dusk"), shift=load("clutch"), block=new short[480];
        short[] six=load("six"),twelve=load("twelve"),sixteen=load("sixteen");
        RaceMixer mixer=new RaceMixer(music,shift,six,twelve,sixteen);
        for(int i=0;i<2410;i++)mixer.render(block,0,1,0,0,0,1);
        if(silent(block))throw new AssertionError("Music loop");
        for(int i=0;i<60;i++)mixer.render(block,1,1,0,0,0,1);
        if(!silent(block))throw new AssertionError("Music leaked into race");
        Set<Integer> engines=new HashSet<>();
        ByteBuffer preview=ByteBuffer.allocate(3*RaceMixer.RATE*2*2).order(ByteOrder.LITTLE_ENDIAN);
        for(int model=0;model<3;model++){
            mixer=new RaceMixer(music,shift,six,twelve,sixteen);
            for(int i=0;i<100;i++){
                int word=1|(model<<25)|(i<<2)|1024|((i<48?1:2)<<29);
                mixer.render(block,word,1,1,1,0,0);
                if(i==42)engines.add(Arrays.hashCode(block));
                for(short s:block)preview.putShort(s);
            }
        }
        if(engines.size()!=3)throw new AssertionError("Engine profiles");
        if(args.length>0)Files.write(Paths.get(args[0]),preview.array());
        System.out.println("Loop, race fade and three engine profiles passed");
    }
}
