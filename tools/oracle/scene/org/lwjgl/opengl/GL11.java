package org.lwjgl.opengl;

import java.nio.*;
import java.util.*;

/**
 * An OpenGL 1.1 that draws nothing. It keeps matrices, state and display lists, and records every primitive in eye
 * space with its final vertex colours. Anything the world renderer does not use is missing on purpose.
 *
 * Matrices are rounded as the graphics driver rounds them (tools/test_gl_transform_parity.py): far from the middle of a
 * region of terrain that moves a corner by up to 1/5000 of a block, and exact arithmetic would not be what Beta shows.
 */
public class GL11 {
    /** Primitives drawn with one state. Vertices are x y z u v r g b a. */
    public static final class Draw {
        public String state;
        public int size;
        public float[] vert = new float[1024];

        void add(double[] p, float u, float v, float[] c) {
            if (size + 9 > vert.length) vert = Arrays.copyOf(vert, vert.length * 2);
            for (int i = 0; i < 3; i++) vert[size + i] = (float) p[i];
            vert[size + 3] = u;
            vert[size + 4] = v;
            System.arraycopy(c, 0, vert, size + 5, 4);
            size += 9;
        }
    }

    public static final List<Draw> draws = new ArrayList<>();
    public static final Map<Integer, String> textureNames = new HashMap<>();
    public static boolean recording = true;
    /** Projection at each clear of depth alone, which is where the hand comes. */
    public static final List<double[]> projections = new ArrayList<>();
    /** The last texture sent. */
    public static byte[] sent;
    static boolean cleared;
    public static final float[] clearColor = new float[4];

    static final Set<Integer> on = new HashSet<>();
    static int src, dst, texture, shade;
    static boolean depthMask;
    static String colorMask;
    static float alphaRef, lineWidth, offset;
    static float[] color = new float[4];
    static final Map<Integer, Float> fog = new HashMap<>();
    static float[] fogColor = new float[4];
    static double[] view, projection;
    static boolean toProjection;
    static final Deque<double[]> stack = new ArrayDeque<>();
    static final Map<Integer, List<Runnable>> lists = new HashMap<>();
    static List<Runnable> compiling;
    static int nextList = 1;

    /** Forgets all display lists, for a new renderer. */
    public static void dropLists() { lists.clear(); }

    /** State a frame starts with. */
    public static void reset() {
        on.clear();
        on.addAll(Arrays.asList(3553, 2929, 3008, 2884));
        src = 1; dst = 0; texture = 0; shade = 7425;
        depthMask = recording = true; colorMask = "111"; cleared = false; projections.clear();
        alphaRef = .1f; lineWidth = 1; offset = 0;
        color = new float[] { 1, 1, 1, 1 };
        fog.clear();
        view = identity(); projection = identity();
        toProjection = false;
        stack.clear();
        draws.clear();
    }

    static double[] identity() { return new double[] { 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1 }; }

    public static void multiply(double[] b) {
        double[] a = toProjection ? projection : view, o = new double[16];
        for (int c = 0; c < 4; c++)
            for (int r = 0; r < 4; r++) {
                float[] part = new float[4];
                for (int k = 0; k < 4; k++) part[k] = (float) a[k * 4 + r] * (float) b[c * 4 + k];
                o[c * 4 + r] = (part[0] + part[1]) + (part[2] + part[3]);
            }
        if (toProjection) projection = o; else view = o;
    }

    /** The driver's sine of an angle in radians. */
    static float sine(float x) {
        float turns = (float) Math.rint(x * 0.31830987f), y = x;
        for (float part : new float[] { 3.140625f, 9.676536e-4f, 5.126688e-12f }) y = Math.fma(-turns, part, y);
        float square = y * y, sum = 2.605756e-6f;
        for (float k : new float[] { -1.9809596e-4f, 8.333063e-3f, -0.1666666f }) sum = sum * square + k;
        float s = y + y * (square * sum);
        return turns % 2 == 0 ? s : -s;
    }

    public static double[] viewMatrix() { return view.clone(); }
    public static double[] projectionMatrix() { return projection.clone(); }

    /** Runs a call now, or stores it in the display list being built. */
    static void issue(Runnable r) { if (compiling != null) compiling.add(r); else r.run(); }

    // state
    public static void glEnable(int c) { issue(() -> on.add(c)); }
    public static void glDisable(int c) { issue(() -> on.remove(c)); }
    public static void glBlendFunc(int a, int b) { issue(() -> { src = a; dst = b; }); }
    public static void glDepthMask(boolean b) { issue(() -> depthMask = b); }
    public static void glColorMask(boolean r, boolean g, boolean b, boolean a) { issue(() -> colorMask = (r ? "1" : "0") + (g ? "1" : "0") + (b ? "1" : "0")); }
    public static void glAlphaFunc(int f, float v) { issue(() -> alphaRef = v); }
    public static void glShadeModel(int m) { issue(() -> shade = m); }
    public static void glLineWidth(float w) { issue(() -> lineWidth = w); }
    public static void glPolygonOffset(float a, float b) { issue(() -> offset = a); }
    public static void glColor4f(float r, float g, float b, float a) { issue(() -> color = new float[] { r, g, b, a }); }
    public static void glColor3f(float r, float g, float b) { glColor4f(r, g, b, 1); }
    public static void glNormal3f(float x, float y, float z) { }
    public static void glColorMaterial(int a, int b) { }
    public static void glLight(int a, int b, FloatBuffer c) { }
    public static void glLightModel(int a, FloatBuffer b) { }
    public static void glViewport(int a, int b, int c, int d) { }
    public static void glBindTexture(int t, int id) { issue(() -> texture = id); }
    public static void glClearColor(float r, float g, float b, float a) { clearColor[0] = r; clearColor[1] = g; clearColor[2] = b; clearColor[3] = a; }
    /** Everything after the first clear of a frame starts a fresh depth range. */
    public static void glClear(int bits) {
        if (bits == 256) projections.add(projection.clone());
        else if (bits != 16640) throw new IllegalStateException("clear " + bits);
        if (cleared) {
            Draw d = new Draw();
            d.state = "clear";
            draws.add(d);
        }
        cleared = true;
    }
    public static void glTexParameteri(int a, int b, int c) { }
    public static void glTexImage2D(int t, int level, int kind, int w, int h, int border, int format, int type, ByteBuffer b) { keep(b); }
    public static void glTexSubImage2D(int t, int level, int x, int y, int w, int h, int format, int type, ByteBuffer b) { keep(b); }
    static void keep(ByteBuffer b) { sent = new byte[b.remaining()]; b.duplicate().get(sent); }
    public static void glFogi(int p, int v) { fog.put(p, (float) v); }
    public static void glFogf(int p, float v) { fog.put(p, v); }
    public static void glFog(int p, FloatBuffer b) { if (p == 2918) b.duplicate().get(fogColor); }
    public static int glGetError() { return 0; }

    // matrices
    public static void glMatrixMode(int m) { toProjection = m == 5889; }
    public static void glLoadIdentity() { if (toProjection) projection = identity(); else view = identity(); }
    public static void glPushMatrix() { issue(() -> stack.push(view.clone())); }
    public static void glPopMatrix() { issue(() -> view = stack.pop()); }
    public static void glTranslatef(float x, float y, float z) {
        issue(() -> multiply(new double[] { 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1 }));
    }
    public static void glScalef(float x, float y, float z) {
        issue(() -> multiply(new double[] { x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1 }));
    }
    public static void glRotatef(float d, float ax, float ay, float az) {
        issue(() -> {
            double n = Math.sqrt((double) ax * ax + (double) ay * ay + (double) az * az), x = ax / n, y = ay / n, z = az / n;
            float angle = d * (float) (Math.PI / 180);
            double c = d == 0 ? 1 : sine(Math.abs(angle) + (float) (Math.PI / 2)), s = d == 0 ? 0 : sine(angle), i = 1 - c;
            multiply(new double[] { x * x * i + c, y * x * i + z * s, x * z * i - y * s, 0, x * y * i - z * s, y * y * i + c, y * z * i + x * s, 0,
                x * z * i + y * s, y * z * i - x * s, z * z * i + c, 0, 0, 0, 0, 1 });
        });
    }
    public static void glGetFloat(int what, FloatBuffer b) {
        double[] m = what == 2983 ? projection : view;
        for (int i = 0; i < 16; i++) b.put(b.position() + i, (float) m[i]);
    }

    // display lists
    public static int glGenLists(int n) { int l = nextList; nextList += n; return l; }
    public static void glNewList(int l, int mode) { compiling = new ArrayList<>(); lists.put(l, compiling); }
    public static void glEndList() { compiling = null; }
    public static void glCallList(int l) { for (Runnable r : lists.getOrDefault(l, Collections.emptyList())) r.run(); }
    public static void glCallLists(IntBuffer b) { for (int i = b.position(); i < b.limit(); i++) glCallList(b.get(i)); }
    public static void glDeleteLists(int l, int n) { }
    public static void glGenTextures(IntBuffer b) { }
    public static void glDeleteTextures(IntBuffer b) { }

    // vertex arrays: the tessellator interleaves 32 byte vertices
    static FloatBuffer pos, uv;
    static ByteBuffer col, nor;
    static final Set<Integer> arrays = new HashSet<>();
    public static void glEnableClientState(int c) { arrays.add(c); }
    public static void glDisableClientState(int c) { arrays.remove(c); }
    public static void glVertexPointer(int n, int stride, FloatBuffer b) { pos = b.slice(); }
    public static void glTexCoordPointer(int n, int stride, FloatBuffer b) { uv = b.slice(); }
    public static void glColorPointer(int n, boolean unsigned, int stride, ByteBuffer b) { col = b.slice(); }
    public static void glNormalPointer(int stride, ByteBuffer b) { nor = b.slice(); }

    public static void glDrawArrays(int mode, int first, int count) {
        float[] p = new float[count * 5];
        float[][] c = arrays.contains(32886) ? new float[count][4] : null;
        boolean mapped = arrays.contains(32888);
        for (int i = 0; i < count; i++) {
            for (int k = 0; k < 3; k++) p[i * 5 + k] = pos.get(i * 8 + k);
            if (mapped) for (int k = 0; k < 2; k++) p[i * 5 + 3 + k] = uv.get(i * 8 + k);
            if (c != null) for (int k = 0; k < 4; k++) c[i][k] = (col.get(i * 32 + k) & 255) / 255f;
        }
        issue(() -> draw(mode, p, c, count));
    }

    static void draw(int mode, float[] p, float[][] c, int count) {
        if (!recording) return;
        boolean line = mode == 1 || mode == 3;
        List<int[]> prims = new ArrayList<>();
        switch (mode) {
            case 1: for (int i = 0; i + 1 < count; i += 2) prims.add(new int[] { i, i + 1 }); break;
            case 3: for (int i = 0; i + 1 < count; i++) prims.add(new int[] { i, i + 1 }); break;
            case 4: for (int i = 0; i + 2 < count; i += 3) prims.add(new int[] { i, i + 1, i + 2 }); break;
            case 6: for (int i = 1; i + 1 < count; i++) prims.add(new int[] { 0, i, i + 1 }); break;
            default: throw new IllegalStateException("draw mode " + mode);
        }
        String s = state(line);
        Draw d = draws.isEmpty() ? null : draws.get(draws.size() - 1);
        if (d == null || !d.state.equals(s)) {
            d = new Draw();
            d.state = s;
            draws.add(d);
        }
        boolean textured = on.contains(3553);
        double[][] eye = new double[count][];
        for (int[] prim : prims) for (int i : prim) {
            if (eye[i] == null) {
                float x = p[i * 5], y = p[i * 5 + 1], z = p[i * 5 + 2];
                eye[i] = new double[3];
                for (int r = 0; r < 3; r++)
                    eye[i][r] = Math.fma(z, (float) view[8 + r], Math.fma(y, (float) view[4 + r], x * (float) view[r])) + (float) view[12 + r];
            }
            int from = shade == 7424 ? prim[prim.length - 1] : i; // flat shading: the last corner decides
            float[] now = c == null ? color : c[from], out = new float[4];
            for (int k = 0; k < 4; k++) out[k] = Math.max(0, Math.min(1, now[k]));
            d.add(eye[i], textured ? p[i * 5 + 3] : 0, textured ? p[i * 5 + 4] : 0, out);
        }
    }

    static String state(boolean line) {
        boolean depth = on.contains(2929);
        StringBuilder s = new StringBuilder(line ? "lines " + lineWidth : "triangles");
        s.append(" tex=").append(on.contains(3553) ? textureNames.get(texture) : "");
        s.append(" blend=").append(on.contains(3042) ? src + "," + dst : "off");
        s.append(" depth=").append(depth ? 1 : 0).append(depth && depthMask ? 1 : 0);
        s.append(" color=").append(colorMask);
        s.append(" cull=").append(!line && on.contains(2884) ? 1 : 0);
        s.append(" offset=").append(on.contains(32823) ? (int) offset : 0);
        s.append(" alpha=").append(on.contains(3008) ? String.format(Locale.ROOT, "%.4f", alphaRef) : "off");
        s.append(" fog=");
        if (!on.contains(2912)) s.append("off");
        else {
            boolean linear = fog.get(2917) == 9729;
            s.append(linear ? "linear" : "exp");
            for (float f : linear ? new float[] { fog.get(2915), fog.get(2916) } : new float[] { fog.get(2914) })
                s.append(String.format(Locale.ROOT, " %.4f", f));
            for (int i = 0; i < 3; i++) s.append(String.format(Locale.ROOT, " %.5f", fogColor[i]));
            if (linear && fog.getOrDefault(34138, 0f) != 34139) s.append(" flat");
        }
        return s.toString();
    }
}
