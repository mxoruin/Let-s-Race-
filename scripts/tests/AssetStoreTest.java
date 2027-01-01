package io.letsrace.game;

import java.io.*;
import java.net.*;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.HexFormat;

// Run with assertions enabled and Android org.json on the JVM classpath.
public class AssetStoreTest {
    static String digest(String value)throws Exception{
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(value.getBytes()));
    }
    static class Server implements AssetStore.Connection {
        String hash;
        int downloads, requests;
        int status=206;
        public HttpURLConnection open(URL url){
            requests++;
            boolean manifest=url.getPath().endsWith("/assets");
            return new HttpURLConnection(url){
                public void connect(){}
                public void disconnect(){}
                public boolean usingProxy(){return false;}
                public int getResponseCode(){
                    assert "Bearer test".equals(getRequestProperty("Authorization"));
                    assert !getInstanceFollowRedirects();
                    if(status==401)return 401;
                    if(manifest)return 200;
                    downloads++;
                    if(status==206){
                        assert "bytes=2-".equals(getRequestProperty("Range"));
                        assert ("\""+hash+"\"").equals(getRequestProperty("If-Range"));
                    }
                    return status;
                }
                public String getHeaderField(String key){
                    return switch(key){
                        case "Content-Range" -> "bytes 2-3/4";
                        case "ETag" -> "\""+hash+"\"";
                        default -> null;
                    };
                }
                public InputStream getInputStream(){
                    String body=manifest?"""
                        {"version":1,"resources":[],"cars":[{"id":"test","name":"Test","version":1,
                        "url":"%sdownload?id=test","size":4,"sha256":"%s"}]}
                        """.formatted(AssetStore.BASE,hash):status==206?"cd":"abcd";
                    return new ByteArrayInputStream(body.getBytes());
                }
            };
        }
    }
    public static void main(String[] args)throws Exception{
        for(int code:new int[]{200,206}){
            Path dir=Files.createTempDirectory("garage-test");
            Server server=new Server();
            server.hash=digest("abcd");
            server.status=code;
            Files.writeString(dir.resolve("test."+server.hash+".part"),"ab");
            AssetStore store=new AssetStore(dir.toFile(),"test",(s,b,t)->{},server);
            String installed=store.sync();
            assert store.verifiedBytes()==4;
            assert installed.contains(server.hash);
            assert store.sync().equals(installed)&&server.downloads==1;
            server.hash=digest("efgh");
            server.status=200;
            try{store.sync();throw new AssertionError();}
            catch(AssetStore.Failure expected){assert server.downloads==3;}
            assert store.local().equals(installed);
            assert store.verifiedBytes()==4;
            server.status=401;
            int requests=server.requests;
            try{store.sync();throw new AssertionError();}
            catch(AssetStore.Failure expected){assert server.requests==requests+1;}
            for(File f:dir.toFile().listFiles())Files.delete(f.toPath());
            assert store.local().equals("{}") && store.verifiedBytes()==0;
            Files.delete(dir);
        }
        System.out.println("Asset recovery tests passed");
    }
}
