package org.lwjgl.input;
import java.lang.reflect.*;
public class Keyboard {
    public static boolean shift, repeat;
    public static char eventChar;
    public static int eventKey;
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
    public static void enableRepeatEvents(boolean b) { repeat = b; }
    public static boolean isKeyDown(int k) { return (k == 42 || k == 54) && shift; }
    public static String getKeyName(int k) { return NAMES[k]; }
    public static boolean getEventKeyState() { return true; }
    public static char getEventCharacter() { return eventChar; }
    public static int getEventKey() { return eventKey; }
    public static boolean next() { return false; }
}
