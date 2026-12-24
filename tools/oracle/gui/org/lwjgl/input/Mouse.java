package org.lwjgl.input;
public class Mouse {
    public static boolean down;
    public static boolean isButtonDown(int b) { return b == 0 && down; }
    public static boolean next() { return false; }
    public static int getX() { return 0; }
    public static int getY() { return 0; }
}
