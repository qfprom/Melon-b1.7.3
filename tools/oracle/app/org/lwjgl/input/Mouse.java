package org.lwjgl.input;

import java.util.ArrayDeque;

/** Scripted mouse. An event is {button, down, wheel}. */
public class Mouse {
    public static int dx, dy;
    public static final ArrayDeque<int[]> events = new ArrayDeque<>();
    public static final boolean[] down = new boolean[8];
    private static int[] current = {-1, 0, 0};

    public static int getDX() { int v = dx; dx = 0; return v; }
    public static int getDY() { int v = dy; dy = 0; return v; }
    public static boolean next() {
        if (events.isEmpty()) return false;
        current = events.poll();
        return true;
    }
    public static int getEventButton() { return current[0]; }
    public static boolean getEventButtonState() { return current[1] != 0; }
    public static int getEventDWheel() { return current[2]; }
    public static int getEventX() { return 0; }
    public static int getEventY() { return 0; }
    public static boolean isButtonDown(int b) { return down[b]; }
    public static void setGrabbed(boolean on) {}
}
