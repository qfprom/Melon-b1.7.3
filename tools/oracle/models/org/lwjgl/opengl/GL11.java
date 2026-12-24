package org.lwjgl.opengl;

import java.nio.*;
import java.util.*;

/**
 * Stand-in for LWJGL's GL11 that performs the fixed-function vertex stage in software and records the result.
 * Put it before the real jars on the classpath: Beta's own renderers then run headless, and every drawn vertex
 * is available as eye-space position, final texture coordinate and lit colour, together with the draw state.
 */
public class GL11 {
    /** One glDrawArrays call. vert: x y z u v r g b a per vertex. */
    public static class Draw {
        public String state;
        public int mode;
        public double[] vert;
    }

    public static final List<Draw> draws = new ArrayList<>();
    public static final Map<Integer, String> textureNames = new HashMap<>();
    /** Every display list called, in order, for tools that need to know what was drawn. */
    public static final List<Integer> calledLists = new ArrayList<>();

    public static final Set<Integer> enabled = new HashSet<>();
    static double[] modelView, texMatrix;
    static final Deque<double[]> stack = new ArrayDeque<>();
    static int matrixMode, blendSrc, blendDst, depthFunc, texture, nextList = 1, nextTex = 100000;
    static boolean depthMask, flat;
    static double[] color = {1, 1, 1, 1}, normal = {0, 0, 1};
    static final double[][] lightPos = new double[2][], lightDiffuse = new double[2][];
    static double[] ambient = {0.2, 0.2, 0.2, 1};
    static final Map<Integer, List<Runnable>> lists = new HashMap<>();
    static List<Runnable> recording;
    static int recordingId;

    static { reset(); }

    /// Whether normals are normalised from the start, as after the first slime.
    public static boolean normalize;

    public static void reset() {
        draws.clear();
        calledLists.clear();
        stack.clear();
        enabled.clear();
        enabled.add(3553); // texture
        enabled.add(2929); // depth test
        enabled.add(2884); // cull
        enabled.add(3008); // alpha test
        if (normalize) enabled.add(2977);
        modelView = identity();
        texMatrix = identity();
        matrixMode = 5888;
        blendSrc = 1; blendDst = 0; depthFunc = 515; depthMask = true; flat = false; texture = 0;
        color = new double[]{1, 1, 1, 1};
        normal = new double[]{0, 0, 1};
    }

    /** The model-view matrix, by columns. */
    public static double[] matrix() { return modelView.clone(); }
    static double[] identity() { double[] m = new double[16]; m[0] = m[5] = m[10] = m[15] = 1; return m; }
    static double[] mul(double[] a, double[] b) {
        double[] r = new double[16];
        for (int c = 0; c < 4; c++) for (int i = 0; i < 4; i++) for (int k = 0; k < 4; k++) r[c * 4 + i] += a[k * 4 + i] * b[c * 4 + k];
        return r;
    }
    static void apply(double[] m) { if (matrixMode == 5890) texMatrix = mul(texMatrix, m); else modelView = mul(modelView, m); }
    static void run(Runnable r) { if (recording != null) recording.add(r); else r.run(); }

    public static void glEnable(int c) { run(() -> enabled.add(c)); }
    public static void glDisable(int c) { run(() -> enabled.remove(c)); }
    public static void glPushMatrix() { run(() -> stack.push(modelView)); }
    public static void glPopMatrix() { run(() -> modelView = stack.pop()); }
    public static void glMatrixMode(int m) { run(() -> matrixMode = m); }
    public static void glLoadIdentity() { run(() -> { if (matrixMode == 5890) texMatrix = identity(); else modelView = identity(); }); }
    public static void glTranslatef(float x, float y, float z) { run(() -> { double[] m = identity(); m[12] = x; m[13] = y; m[14] = z; apply(m); }); }
    public static void glScalef(float x, float y, float z) { run(() -> { double[] m = identity(); m[0] = x; m[5] = y; m[10] = z; apply(m); }); }
    public static void glScaled(double x, double y, double z) { run(() -> { double[] m = identity(); m[0] = x; m[5] = y; m[10] = z; apply(m); }); }
    public static void glRotatef(float deg, float ax, float ay, float az) {
        run(() -> {
            double l = Math.sqrt((double) ax * ax + ay * ay + az * az);
            if (l == 0) return;
            double x = ax / l, y = ay / l, z = az / l, a = Math.toRadians(deg), s = Math.sin(a), c = Math.cos(a), t = 1 - c;
            apply(new double[]{t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0, t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0,
                t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0, 0, 0, 0, 1});
        });
    }
    public static void glColor4f(float r, float g, float b, float a) { run(() -> color = new double[]{r, g, b, a}); }
    public static void glColor3f(float r, float g, float b) { glColor4f(r, g, b, 1); }
    public static void glNormal3f(float x, float y, float z) { run(() -> normal = new double[]{x, y, z}); }
    public static void glBindTexture(int t, int id) { run(() -> texture = id); }
    public static void glBlendFunc(int s, int d) { run(() -> { blendSrc = s; blendDst = d; }); }
    public static void glDepthFunc(int f) { run(() -> depthFunc = f); }
    public static void glShadeModel(int m) { run(() -> flat = m == 7424); }
    public static void glDepthMask(boolean b) { run(() -> depthMask = b); }
    public static void glColorMaterial(int f, int m) { }
    public static void glLight(int light, int what, FloatBuffer v) {
        int i = light - 16384;
        double[] p = {v.get(v.position()), v.get(v.position() + 1), v.get(v.position() + 2), v.get(v.position() + 3)};
        run(() -> {
            if (what == 4611) {
                double[] e = new double[3];
                for (int r = 0; r < 3; r++) e[r] = modelView[r] * p[0] + modelView[4 + r] * p[1] + modelView[8 + r] * p[2];
                lightPos[i] = e;
            } else if (what == 4609) lightDiffuse[i] = p;
        });
    }
    public static void glLightModel(int what, FloatBuffer v) {
        double[] p = {v.get(v.position()), v.get(v.position() + 1), v.get(v.position() + 2), v.get(v.position() + 3)};
        run(() -> ambient = p);
    }

    public static int glGenLists(int n) { int r = nextList; nextList += n; return r; }
    public static void glNewList(int id, int mode) { recording = new ArrayList<>(); recordingId = id; }
    public static void glEndList() { lists.put(recordingId, recording); recording = null; }
    public static void glCallList(int id) {
        run(() -> { calledLists.add(id); List<Runnable> l = lists.get(id); if (l != null) for (Runnable r : l) r.run(); });
    }
    public static void glCallLists(IntBuffer ids) { for (int i = ids.position(); i < ids.limit(); i++) glCallList(ids.get(i)); }
    public static void glDeleteLists(int id, int n) { }

    // Vertex arrays: the tessellator interleaves everything at a 32-byte stride.
    static FloatBuffer posPtr, uvPtr;
    static ByteBuffer colorPtr, normalPtr;
    static final Set<Integer> arrays = new HashSet<>();
    public static void glEnableClientState(int a) { arrays.add(a); }
    public static void glDisableClientState(int a) { arrays.remove(a); }
    public static void glVertexPointer(int n, int stride, FloatBuffer b) { posPtr = b.slice(); }
    public static void glTexCoordPointer(int n, int stride, FloatBuffer b) { uvPtr = b.slice(); }
    public static void glColorPointer(int n, boolean unsigned, int stride, ByteBuffer b) { colorPtr = b.slice(); }
    public static void glNormalPointer(int stride, ByteBuffer b) { normalPtr = b.slice(); }

    /** What NVIDIA's driver makes of a normal given as a byte. tools/test_gl_lighting.py measures it. */
    public static double byteNormal(byte b, boolean inList) { return inList ? (2 * b + 1) / 255.0 : (short) ((b & 255) * 257) / 32767.0; }

    static double clamp(double v) { return v < 0 ? 0 : Math.min(v, 1); }

    public static void glDrawArrays(int mode, int first, int count) {
        boolean hasUv = arrays.contains(32888), hasColor = arrays.contains(32886), hasNormal = arrays.contains(32885);
        double[][] in = new double[count][12];
        for (int i = 0; i < count; i++) {
            int f = (first + i) * 8, b = (first + i) * 32;
            double[] v = in[i];
            for (int k = 0; k < 3; k++) v[k] = posPtr.get(f + k);
            if (hasUv) { v[3] = uvPtr.get(f); v[4] = uvPtr.get(f + 1); }
            if (hasColor) for (int k = 0; k < 4; k++) v[5 + k] = (colorPtr.get(b + k) & 255) / 255.0;
            if (hasNormal) for (int k = 0; k < 3; k++) v[9 + k] = byteNormal(normalPtr.get(b + k), recording != null);
        }
        run(() -> emit(mode, in, hasColor, hasNormal));
    }

    static void emit(int mode, double[][] in, boolean hasColor, boolean hasNormal) {
        Draw d = new Draw();
        d.mode = mode;
        d.vert = new double[in.length * 9];
        double[] m = modelView;
        double det = m[0] * (m[5] * m[10] - m[9] * m[6]) - m[4] * (m[1] * m[10] - m[9] * m[2]) + m[8] * (m[1] * m[6] - m[5] * m[2]);
        // rows of inverse-transpose, i.e. cofactors / det
        double[] it = {(m[5] * m[10] - m[9] * m[6]) / det, (m[9] * m[2] - m[1] * m[10]) / det, (m[1] * m[6] - m[5] * m[2]) / det,
            (m[8] * m[6] - m[4] * m[10]) / det, (m[0] * m[10] - m[8] * m[2]) / det, (m[4] * m[2] - m[0] * m[6]) / det,
            (m[4] * m[9] - m[8] * m[5]) / det, (m[8] * m[1] - m[0] * m[9]) / det, (m[0] * m[5] - m[4] * m[1]) / det};
        double rescale = 1;
        if (enabled.contains(32826)) rescale = 1 / Math.sqrt(it[2] * it[2] + it[5] * it[5] + it[8] * it[8]);
        for (int i = 0; i < in.length; i++) {
            double[] v = in[i];
            int o = i * 9;
            for (int r = 0; r < 3; r++) d.vert[o + r] = m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r];
            d.vert[o + 3] = texMatrix[0] * v[3] + texMatrix[4] * v[4] + texMatrix[12];
            d.vert[o + 4] = texMatrix[1] * v[3] + texMatrix[5] * v[4] + texMatrix[13];
            double[] c = hasColor ? new double[]{v[5], v[6], v[7], v[8]} : color.clone();
            if (enabled.contains(2896)) {
                double[] n = hasNormal ? new double[]{v[9], v[10], v[11]} : normal;
                double[] e = new double[3];
                for (int r = 0; r < 3; r++) e[r] = (it[r * 3] * n[0] + it[r * 3 + 1] * n[1] + it[r * 3 + 2] * n[2]) * rescale;
                if (enabled.contains(2977)) {
                    double size = Math.sqrt(e[0] * e[0] + e[1] * e[1] + e[2] * e[2]);
                    if (size > 0) for (int r = 0; r < 3; r++) e[r] /= size;
                }
                double[] sum = {ambient[0], ambient[1], ambient[2]};
                for (int l = 0; l < 2; l++) {
                    double[] p = lightPos[l];
                    double len = Math.sqrt(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
                    double dot = Math.max(0, (e[0] * p[0] + e[1] * p[1] + e[2] * p[2]) / len);
                    for (int k = 0; k < 3; k++) sum[k] += dot * lightDiffuse[l][k];
                }
                for (int k = 0; k < 3; k++) c[k] = clamp(clamp(c[k]) * sum[k]);
            }
            for (int k = 0; k < 4; k++) d.vert[o + 5 + k] = clamp(c[k]);
        }
        // Flat shading takes the last vertex of each triangle. Beta relies on it: when the tessellator splits a quad
        // it leaves the normals of the two repeated vertices unset.
        if (flat && mode == 4) {
            for (int i = 0; i + 2 < in.length; i += 3)
                for (int j = 0; j < 2; j++) System.arraycopy(d.vert, (i + 2) * 9 + 5, d.vert, (i + j) * 9 + 5, 4);
        }
        StringBuilder s = new StringBuilder();
        s.append(enabled.contains(3553) ? textureNames.getOrDefault(texture, "#" + texture) : "").append('|');
        s.append(enabled.contains(3042) ? blendSrc + "," + blendDst : "off").append('|');
        s.append(enabled.contains(2929) ? (depthFunc == 514 ? "equal" : "lequal") : "off").append('|');
        s.append(depthMask ? "write" : "nowrite").append('|');
        s.append(enabled.contains(3008) ? "alpha" : "noalpha").append('|');
        s.append(enabled.contains(2884) ? "cull" : "nocull");
        d.state = s.toString();
        draws.add(d);
    }

    // Calls with no effect on the recorded vertices.
    public static void glAlphaFunc(int f, float r) { }
    public static void glColorMask(boolean r, boolean g, boolean b, boolean a) { }
    public static void glClear(int m) { }
    public static void glLineWidth(float w) { }
    public static void glTexParameteri(int a, int b, int c) { }
    public static void glPolygonOffset(float a, float b) { }
    public static void glGenTextures(IntBuffer b) { for (int i = b.position(); i < b.limit(); i++) b.put(i, nextTex++); }
    public static void glDeleteTextures(IntBuffer b) { }
}
