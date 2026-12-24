import java.util.*;

/** Takes the place of LWJGL's `Mouse`: a script moves it, and the real pointer is never touched. */
public class HiddenMouse {
    /** {button, 1 for down, wheel, x, y} */
    public static final ArrayDeque<int[]> events = new ArrayDeque<>();
    private static final boolean[] held = new boolean[3];
    private static int[] now = {-1, 0, 0, 0, 0};
    /** Pixels from the bottom left. */
    private static int x, y;

    public static void move(int toX, int toY) { x = toX; y = toY; events.add(new int[]{-1, 0, 0, x, y}); }
    public static void button(int b, boolean down) { held[b] = down; events.add(new int[]{b, down ? 1 : 0, 0, x, y}); }
    public static void wheel(int by) { events.add(new int[]{-1, 0, by, x, y}); }

    public static void create() { }
    public static void destroy() { }
    public static boolean next() { int[] e = events.poll(); if (e == null) return false; now = e; return true; }
    public static int getEventButton() { return now[0]; }
    public static boolean getEventButtonState() { return now[1] == 1; }
    public static int getEventDWheel() { return now[2]; }
    public static int getEventX() { return now[3]; }
    public static int getEventY() { return now[4]; }
    public static int getX() { return x; }
    public static int getY() { return y; }
    public static int getDX() { return 0; }
    public static int getDY() { return 0; }
    public static boolean isButtonDown(int b) { return b < held.length && held[b]; }
    public static void setGrabbed(boolean on) { }
    public static void setCursorPosition(int toX, int toY) { }
}
