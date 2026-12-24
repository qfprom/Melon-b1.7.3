package org.lwjgl.util.glu;

import org.lwjgl.opengl.GL11;

public class GLU {
    public static void gluPerspective(float fov, float aspect, float near, float far) {
        double f = 1 / Math.tan(Math.toRadians(fov) / 2), d = near - far;
        GL11.multiply(new double[] { f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, ((double) far + near) / d, -1, 0, 0, 2.0 * far * near / d, 0 });
    }
}
