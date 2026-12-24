package org.lwjgl.input;

import java.util.ArrayDeque;

/** Scripted keyboard. An event is {code, down}. */
public class Keyboard {
    public static final ArrayDeque<int[]> events = new ArrayDeque<>();
    public static final boolean[] down = new boolean[256];
    private static int[] current = {0, 0};

    public static boolean next() {
        if (events.isEmpty()) return false;
        current = events.poll();
        return true;
    }
    public static int getEventKey() { return current[0]; }
    public static boolean getEventKeyState() { return current[1] != 0; }
    public static char getEventCharacter() { return 0; }
    public static boolean isKeyDown(int code) { return down[code]; }
    public static void enableRepeatEvents(boolean on) {}
}
