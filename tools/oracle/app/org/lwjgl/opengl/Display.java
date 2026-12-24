package org.lwjgl.opengl;

/** Stands in for the LWJGL window, so the jar's input code runs without one. */
public class Display {
    public static boolean active = true;
    public static boolean isActive() { return active; }
}
