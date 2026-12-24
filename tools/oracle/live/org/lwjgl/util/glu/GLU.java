package org.lwjgl.util.glu;

/** Remembers the field of view. */
public class GLU {
    public static float fov;
    public static void gluPerspective(float fov, float aspect, float near, float far) { GLU.fov = fov; }
}
