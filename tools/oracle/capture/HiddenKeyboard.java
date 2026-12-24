import java.util.*;

/** Takes the place of LWJGL's `Keyboard`: a script presses the keys, and the real keyboard is never opened. */
public class HiddenKeyboard {
    /** {key, 1 for down, character} */
    public static final ArrayDeque<int[]> events = new ArrayDeque<>();
    private static final Set<Integer> held = new HashSet<>();
    private static int[] now = {0, 0, 0};

    public static void press(int key, char c) { held.add(key); events.add(new int[]{key, 1, c}); }
    public static void release(int key) { held.remove(key); events.add(new int[]{key, 0, 0}); }

    public static void create() { }
    public static void destroy() { }
    public static boolean next() { int[] e = events.poll(); if (e == null) return false; now = e; return true; }
    public static int getEventKey() { return now[0]; }
    public static boolean getEventKeyState() { return now[1] == 1; }
    public static char getEventCharacter() { return (char) now[2]; }
    public static boolean isKeyDown(int key) { return held.contains(key); }
    public static void enableRepeatEvents(boolean on) { }
    /** The real names; this call needs no device. */
    public static String getKeyName(int key) { return org.lwjgl.input.Keyboard.getKeyName(key); }
    public static int getKeyIndex(String name) { return org.lwjgl.input.Keyboard.getKeyIndex(name); }
}
