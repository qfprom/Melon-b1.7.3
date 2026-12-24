package org.lwjgl.input;
import java.lang.reflect.*;
public class Keyboard {
    public static boolean shift;
    private static final String[] NAMES = new String[256];
    static {
        // Key names come from the real LWJGL jar, loaded beside this stub.
        try {
            java.net.URL[] u = { new java.io.File(System.getProperty("melon.lwjgl")).toURI().toURL() };
            Class<?> real = Class.forName("org.lwjgl.input.Keyboard", false, new java.net.URLClassLoader(u, null));
            Method m = real.getMethod("getKeyName", int.class);
            for (int i = 0; i < 256; i++) NAMES[i] = (String) m.invoke(null, i);
        } catch (Exception e) { throw new RuntimeException(e); }
    }
    public static void enableRepeatEvents(boolean b) { }
    public static boolean isKeyDown(int k) { return (k == 42 || k == 54) && shift; }
    public static String getKeyName(int k) { return NAMES[k]; }
    public static boolean next() { return false; }
}
