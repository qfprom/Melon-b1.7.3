package org.lwjgl.input;
public class Mouse {
    public static boolean down;
    /** The event being handled, in window pixels from the bottom left. */
    public static int eventX, eventY, eventButton;
    public static boolean eventDown;
    public static boolean isButtonDown(int b) { return b == 0 && down; }
    public static boolean next() { return false; }
    public static int getX() { return 0; }
    public static int getY() { return 0; }
    public static int getEventX() { return eventX; }
    public static int getEventY() { return eventY; }
    public static int getEventButton() { return eventButton; }
    public static boolean getEventButtonState() { return eventDown; }
}
