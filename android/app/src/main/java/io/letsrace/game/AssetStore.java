package io.letsrace.game;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import org.json.*;

/** One writer, immutable content files, atomic catalog commit. No UI dependencies. */
final class AssetStore {
    static final String BASE="https://race.hiotaku.in/v1/game/";
    interface Progress { void report(String state,long bytes,long total); }
    interface Connection { HttpURLConnection open(URL url) throws IOException; }
    private final File dir;
    private final String key;
    private final Progress progress;
    private final Connection network;
    private final Set<String> verified=new HashSet<>();
    private final File catalog;
    private long verifiedBytes;
    long verifiedBytes(){return verifiedBytes;}
    static class Failure extends Exception {
        Failure(String reason){super(reason);}
    }
    private static class Refresh extends Failure {
        Refresh(){super("Catalog changed or a file failed verification");}
    }
    AssetStore(File dir,String key,Progress progress,Connection network){
        this.dir=dir;
        this.key=key;
        this.progress=progress;
        this.network=network;
        catalog=new File(dir,"catalog.json");
    }
    private static String text(InputStream in) throws IOException {
        try(InputStream source=in; ByteArrayOutputStream out=new ByteArrayOutputStream()){
            byte[] buf=new byte[8192];
            int n;
            while((n=source.read(buf))!=-1){
                if(out.size()+n>1048576)throw new IOException();
                out.write(buf,0,n);
            }
            return out.toString("UTF-8");
        }
    }
    static final class Entry {
        final String id,hash,url,filename;
        final long size;
        final boolean car;
        Entry(JSONObject obj,boolean car)throws Exception{
            this.car=car;
            id=obj.getString("id");
            hash=obj.getString("sha256");
            size=obj.getLong("size");
            url=obj.getString("url");
            obj.getInt("version");
            obj.getString("name");
            if(!id.matches("[A-Za-z0-9_-][A-Za-z0-9_.-]{0,95}")||
                !hash.matches("[a-f0-9]{64}")||size<=0||
                !url.equals(BASE+"download?id="+id))throw new Failure("Invalid asset entry");
            filename=id+"."+hash+(car?".glb":".bin");
        }
    }
    static List<Entry> parse(String json)throws Exception{
        JSONObject root=new JSONObject(json);
        root.getInt("version");
        List<Entry> entries=new ArrayList<>();
        Set<String> ids=new HashSet<>();
        for(String group:new String[]{"cars","resources"}){
            JSONArray list=root.getJSONArray(group);
            for(int i=0;i<list.length();i++){
                Entry e=new Entry(list.getJSONObject(i),group.equals("cars"));
                if(!ids.add(e.id))throw new Failure("Duplicate asset ID");
                entries.add(e);
            }
        }
        return entries;
    }
    private boolean valid(File file,Entry e)throws Exception{
        if(!file.isFile()||file.length()!=e.size)return false;
        if(verified.contains(file.getName()))return true;
        MessageDigest digest=MessageDigest.getInstance("SHA-256");
        try(InputStream in=new FileInputStream(file)){
            byte[] buf=new byte[65536];
            int n;
            while((n=in.read(buf))!=-1)digest.update(buf,0,n);
        }
        StringBuilder hex=new StringBuilder();
        for(byte b:digest.digest())hex.append(String.format(Locale.ROOT,"%02x",b&255));
        if(!e.hash.contentEquals(hex))return false;
        verified.add(file.getName());
        return true;
    }
    // Return only verified local paths. Never forward a manifest URL to a loader.
    String local(){
        verifiedBytes=0;
        long bytes=0;
        JSONObject paths=new JSONObject();
        if(!catalog.exists())return "{}";
        try{
            for(Entry e:parse(text(new FileInputStream(catalog)))){
                File f=new File(dir,e.filename);
                if(valid(f,e)){
                    bytes=Math.addExact(bytes,e.size);
                    if(e.car)paths.put(e.id,f.getAbsolutePath());
                }
            }
        }catch(Exception invalid){return "{}";}
        verifiedBytes=bytes;
        return paths.toString();
    }
    private HttpURLConnection request(String url)throws Exception{
        if(key.isEmpty())throw new Failure("Missing asset key");
        if(Thread.currentThread().isInterrupted())throw new InterruptedException();
        HttpURLConnection c=network.open(new URL(url));
        c.setInstanceFollowRedirects(false);
        c.setUseCaches(false);
        c.setConnectTimeout(7000);
        c.setReadTimeout(18000);
        c.setRequestProperty("Accept-Encoding","identity");
        c.setRequestProperty("Authorization","Bearer "+key);
        return c;
    }
    private static void check(int status)throws Exception{
        if(status==401||status==403)throw new Failure("Asset key rejected");
        if(status==404)throw new Refresh();
        if(status>=500||status==408||status==429)throw new IOException();
        throw new Failure("Asset request failed ("+status+")");
    }
    private interface Operation<T>{T run()throws Exception;}
    private <T> T retry(Operation<T> op)throws Exception{
        for(int i=0;;i++){
            try{return op.run();}
            catch(IOException ex){
                if(i==3)throw new Failure("Connection or storage unavailable");
                Thread.sleep(1000L<<i);
            }
        }
    }
    private String manifest()throws Exception{
        HttpURLConnection c=request(BASE+"assets");
        try{
            int code=c.getResponseCode();
            if(code!=200)check(code);
            return text(c.getInputStream());
        }finally{c.disconnect();}
    }
    private File partial(Entry e){return new File(dir,e.id+"."+e.hash+".part");}
    private static void commit(File src,File dst)throws IOException{
        Files.move(src.toPath(),dst.toPath(),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
    }
    private void transfer(Entry e,long before,long total)throws Exception{
        File part=partial(e);
        long offset=part.length();
        if(offset>e.size){Files.delete(part.toPath());offset=0;}
        if(offset<e.size){
            String tag="\""+e.hash+"\"";
            HttpURLConnection c=request(e.url);
            try{
                if(offset>0){
                    c.setRequestProperty("Range","bytes="+offset+"-");
                    c.setRequestProperty("If-Range",tag);
                }
                int code=c.getResponseCode();
                if(code==416){
                    if(!("bytes */"+e.size).equals(c.getHeaderField("Content-Range")))throw new Refresh();
                    Files.deleteIfExists(part.toPath());
                    throw new IOException();
                }
                if(code==200)offset=0;
                else if(code==206){
                    String range="bytes "+offset+"-"+(e.size-1)+"/"+e.size;
                    if(!range.equals(c.getHeaderField("Content-Range"))||!tag.equals(c.getHeaderField("ETag"))){
                        Files.deleteIfExists(part.toPath());
                        throw new Refresh();
                    }
                }else check(code);
                if(c.getContentLengthLong()>=0&&c.getContentLengthLong()!=e.size-offset)throw new Refresh();
                String label="Downloading "+e.id;
                progress.report(label,before+offset,total);
                try(InputStream in=c.getInputStream();FileOutputStream out=new FileOutputStream(part,offset>0)){
                    byte[] buf=new byte[65536];
                    long last=0;
                    for(int n;(n=in.read(buf))!=-1;){
                        if(Thread.currentThread().isInterrupted())throw new InterruptedException();
                        if(n>e.size-offset)throw new Refresh();
                        out.write(buf,0,n);
                        offset+=n;
                        long now=System.nanoTime();
                        if(now-last>80000000L){progress.report(label,before+offset,total);last=now;}
                    }
                    out.getFD().sync();
                }
                if(offset!=e.size)throw new IOException();
            }finally{c.disconnect();}
        }
        progress.report("Verifying "+e.id,before+e.size,total);
        if(!valid(part,e)){
            Files.deleteIfExists(part.toPath());
            throw new Refresh();
        }
        commit(part,new File(dir,e.filename));
        verified.remove(part.getName());
        verified.add(e.filename);
    }
    synchronized String sync()throws Exception{
        Files.createDirectories(dir.toPath());
        for(int refresh=0;;refresh++){
            try{
                progress.report("Checking catalog",0,0);
                String raw=retry(this::manifest);
                List<Entry> files=parse(raw);
                long total=0,needed=0;
                List<Entry> changed=new ArrayList<>();
                Set<String> keep=new HashSet<>();
                for(Entry e:files){
                    keep.add(e.filename);
                    if(valid(new File(dir,e.filename),e))continue;
                    changed.add(e);
                    total=Math.addExact(total,e.size);
                    long len=partial(e).length();
                    needed=Math.addExact(needed,e.size-(len>e.size?0:len));
                }
                if(needed>dir.getUsableSpace()-2097152)throw new Failure("Not enough free storage");
                long before=total-needed;
                for(Entry e:changed){
                    long existing=partial(e).length();
                    if(existing<=e.size)before-=existing;
                    final long start=before, sum=total;
                    retry(()->{transfer(e,start,sum);return true;});
                    before+=e.size;
                }
                File tmp=new File(dir,"catalog.tmp");
                try(FileOutputStream out=new FileOutputStream(tmp)){
                    out.write(raw.getBytes(StandardCharsets.UTF_8));
                    out.getFD().sync();
                }
                commit(tmp,catalog);
                File[] old=dir.listFiles();
                if(old!=null)for(File f:old){
                    String name=f.getName();
                    if(name.matches(".+\\.[a-f0-9]{64}\\.(glb|bin|part)")&&!keep.contains(name))f.delete();
                }
                return local();
            }catch(Refresh stale){if(refresh!=0)throw stale;}
        }
    }
}
