import java.io.*;
import java.lang.reflect.*;
import java.util.*;

// Oracle: Beta 1.7.3 packet encode. Input JSON-ish simple cases per line.
// Supported: keepalive, handshake, chat, time, spawn, health, respawn, disconnect
public class ProtocolOracle {
    static String hex(byte[] b){ StringBuilder sb=new StringBuilder(); for(byte x:b) sb.append(String.format("%02x",x&255)); return sb.toString(); }
    static String getS(String json, String key){
        String pat="\""+key+"\":\""; int i=json.indexOf(pat); if(i<0) return "";
        i+=pat.length(); int j=json.indexOf("\"",i); return json.substring(i,j);
    }
    static long getL(String json, String key){
        String pat="\""+key+"\":"; int i=json.indexOf(pat); if(i<0) return 0;
        i+=pat.length(); int j=i; while(j<json.length() && (Character.isDigit(json.charAt(j))||json.charAt(j)=='-')) j++;
        return Long.parseLong(json.substring(i,j));
    }
    public static void main(String[] args) throws Exception {
        Class<?> ki = Class.forName("ki");
        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while((line=br.readLine())!=null){
            line=line.trim(); if(line.isEmpty()) continue;
            String type = getS(line,"type");
            Object pkt = null;
            if(type.equals("keepalive")) {
                pkt = Class.forName("lz").getConstructor().newInstance();
            } else if(type.equals("handshake")) {
                pkt = Class.forName("mp").getConstructor().newInstance();
                Field f = Class.forName("mp").getDeclaredField("a"); f.setAccessible(true); f.set(pkt, getS(line,"username"));
            } else if(type.equals("chat")) {
                pkt = Class.forName("pe").getConstructor().newInstance();
                Field f = Class.forName("pe").getDeclaredField("a"); f.setAccessible(true); f.set(pkt, getS(line,"message"));
            } else if(type.equals("time")) {
                pkt = Class.forName("hg").getConstructor().newInstance();
                Field f = Class.forName("hg").getDeclaredField("a"); f.setAccessible(true); f.setLong(pkt, getL(line,"time"));
            } else if(type.equals("spawn")) {
                pkt = Class.forName("rc").getConstructor().newInstance();
                Class<?> c = Class.forName("rc");
                Field a=c.getDeclaredField("a"); a.setAccessible(true); a.setInt(pkt,(int)getL(line,"x"));
                Field b=c.getDeclaredField("b"); b.setAccessible(true); b.setInt(pkt,(int)getL(line,"y"));
                Field d=c.getDeclaredField("c"); d.setAccessible(true); d.setInt(pkt,(int)getL(line,"z"));
            } else if(type.equals("health")) {
                pkt = Class.forName("eu").getConstructor().newInstance();
                Field f = Class.forName("eu").getDeclaredField("a"); f.setAccessible(true); f.setInt(pkt,(int)getL(line,"health"));
            } else if(type.equals("respawn")) {
                pkt = Class.forName("ox").getConstructor().newInstance();
                Field f = Class.forName("ox").getDeclaredField("a"); f.setAccessible(true); f.setByte(pkt,(byte)getL(line,"dimension"));
            } else if(type.equals("disconnect")) {
                pkt = Class.forName("yr").getConstructor().newInstance();
                Field f = Class.forName("yr").getDeclaredField("a"); f.setAccessible(true); f.set(pkt, getS(line,"reason"));
            } else {
                System.out.println("{\"type\":\""+type+"\",\"error\":\"unsupported\"}");
                continue;
            }
            ByteArrayOutputStream baos = new ByteArrayOutputStream();
            DataOutputStream dos = new DataOutputStream(baos);
            ki.getMethod("a", ki, DataOutputStream.class).invoke(null, pkt, dos);
            dos.flush();
            System.out.println("{\"type\":\""+type+"\",\"hex\":\""+hex(baos.toByteArray())+"\"}");
        }
    }
}
