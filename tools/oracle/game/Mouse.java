package org.lwjgl.input;

import java.util.ArrayDeque;

/** Stands in for LWJGL's mouse, so that a script can press the buttons. */
public class Mouse {
    /** {button, 1 for down, wheel}, and from scripts that point at screens the place in window pixels from the lower left corner. */
    public static final ArrayDeque<int[]> events = new ArrayDeque<>();
    public static final boolean[] down = new boolean[3];
    static int[] now = {-1, 0, 0};

    public static boolean next() { int[] e = events.poll(); if (e == null) return false; now = e; return true; }
    public static int getEventButton() { return now[0]; }
    public static boolean getEventButtonState() { return now[1] == 1; }
    public static int getEventDWheel() { return now[2]; }
    public static int getEventX() { return now.length > 3 ? now[3] : 0; }
    public static int getEventY() { return now.length > 3 ? now[4] : 0; }
    public static boolean isButtonDown(int b) { return down[b]; }
    public static void setGrabbed(boolean on) { }
}
