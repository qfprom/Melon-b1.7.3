package org.lwjgl.input;

import java.util.ArrayDeque;

/** Stands in for LWJGL's keyboard, so that a script can press the keys. */
public class Keyboard {
    /** {key, 1 for down, and the character if it types one} */
    public static final ArrayDeque<int[]> events = new ArrayDeque<>();
    public static final java.util.Set<Integer> down = new java.util.HashSet<>();
    static int[] now = {0, 0};

    public static boolean next() { int[] e = events.poll(); if (e == null) return false; now = e; return true; }
    public static int getEventKey() { return now[0]; }
    public static boolean getEventKeyState() { return now[1] == 1; }
    public static char getEventCharacter() { return now.length > 2 ? (char) now[2] : 0; }
    public static boolean isKeyDown(int key) { return down.contains(key); }
    public static void enableRepeatEvents(boolean on) { }
    public static String getKeyName(int key) { return "" + key; }
}
