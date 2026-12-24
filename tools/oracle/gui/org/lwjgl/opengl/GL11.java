package org.lwjgl.opengl;

import java.io.DataOutputStream;
import java.nio.*;
import java.util.*;

/**
 * A recording OpenGL 1.1. Tracks the state the Beta GUI touches, runs the fixed-function vertex stage
 * (matrices, colour material, two directional lights, normal rescaling) and keeps every quad that would be drawn.
 */
public class GL11 {
    public static final List<String> log = new ArrayList<>();
    public static final Map<Integer, String> names = new HashMap<>();

    static final class State {
        boolean blend, depth = true, alpha = true, light, cull = true, texture = true, material, rescale;
        final boolean[] lamp = new boolean[2];
        int src = 770, dst = 771, bound;
        boolean mask = true;
        float r = 1, g = 1, b = 1, a = 1;
        float[] ambient = { .2f, .2f, .2f, 1 };
        final float[][] dir = { { 0, 0, 1 }, { 0, 0, 1 } }, diffuse = { { 1, 1, 1 }, { 0, 0, 0 } };
        float nx, ny, nz = 1;
    }

    /** One recorded quad: state plus 4 vertices of x y z u v r g b a. */
    public static final class Quad {
        public String tex;
        public int blend, flags;
        public final float[] v = new float[36];
    }

    /** A marker with a matrix and free floats, for entity renderers outside this harness. */
    public static final class Mark { public float[] m; public float[] extra; }

    public static final List<Object> out = new ArrayList<>();
    static State s = new State();
    static float[] mv = ident();
    static float[] proj = ident();
    static boolean projection;
    static final Deque<float[]> stack = new ArrayDeque<>();
    static final Map<Integer, List<Runnable>> lists = new HashMap<>();
    static List<Runnable> compiling;
    static int nextList = 1, nextTex = 1;
    public static float orthoW, orthoH;

    public static void reset() {
        int b = s.bound;
        s = new State();
        s.bound = b;
        mv = ident();
        stack.clear();
        out.clear();
        projection = false;
        orthoW = orthoH = 0;
    }

    public static void lighting(boolean on) { s.light = on; s.lamp[0] = on; s.lamp[1] = on; s.material = on; }

    static float[] ident() { return new float[] { 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1 }; }

    static float[] mul(float[] a, float[] b) {
        float[] o = new float[16];
        for (int c = 0; c < 4; c++)
            for (int r = 0; r < 4; r++)
                for (int k = 0; k < 4; k++) o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k];
        return o;
    }

    static boolean rec(Runnable r) {
        if (compiling == null) return false;
        compiling.add(r);
        return true;
    }

    public static void mark(float... extra) {
        Mark m = new Mark();
        m.m = mv.clone();
        m.extra = extra;
        out.add(m);
    }

    /** A marker that also carries the light directions, the colour and the state a model would be drawn with. */
    public static void markLit(float... extra) {
        float[] all = Arrays.copyOf(extra, extra.length + 6 + 4 + 8);
        int n = extra.length;
        for (float[] d : s.dir) for (float x : d) all[n++] = x;
        for (float x : new float[] { s.r, s.g, s.b, s.a }) all[n++] = x;
        for (boolean b : new boolean[] { s.light, s.lamp[0], s.lamp[1], s.material, s.rescale, s.depth && s.mask, s.alpha, s.cull }) all[n++] = b ? 1 : 0;
        if (blendId() != 0) throw new IllegalStateException("blending");
        mark(all);
    }

    // state
    static void cap(int c, boolean on) {
        switch (c) {
            case 3042: s.blend = on; break;
            case 2929: s.depth = on; break;
            case 3008: s.alpha = on; break;
            case 2896: s.light = on; break;
            case 2884: s.cull = on; break;
            case 3553: s.texture = on; break;
            case 2903: s.material = on; break;
            case 32826: s.rescale = on; break;
            case 16384: s.lamp[0] = on; break;
            case 16385: s.lamp[1] = on; break;
            default: break;
        }
    }
    public static void glEnable(int c) { if (!rec(() -> cap(c, true))) cap(c, true); }
    public static void glDisable(int c) { if (!rec(() -> cap(c, false))) cap(c, false); }
    public static void glBlendFunc(int a, int b) { s.src = a; s.dst = b; }
    public static void glDepthMask(boolean b) { s.mask = b; }
    public static void glDepthFunc(int f) { func = f; }
    static int func = 515;
    public static void glAlphaFunc(int f, float v) { }
    public static void glShadeModel(int m) { }
    public static void glColorMaterial(int a, int b) { }
    public static void glCullFace(int f) { }
    public static void glClear(int m) { }
    public static void glClearColor(float r, float g, float b, float a) { }
    public static void glClearDepth(double d) { }
    public static void glViewport(int a, int b, int c, int d) { }
    public static void glLineWidth(float w) { }
    public static void glColorMask(boolean a, boolean b, boolean c, boolean d) { }
    public static void glPolygonOffset(float a, float b) { }
    public static int glGetError() { return 0; }
    public static void glColor4f(float r, float g, float b, float a) {
        if (rec(() -> glColor4f(r, g, b, a))) return;
        s.r = r; s.g = g; s.b = b; s.a = a;
    }
    public static void glColor3f(float r, float g, float b) { glColor4f(r, g, b, 1); }
    public static void glNormal3f(float x, float y, float z) {
        if (rec(() -> glNormal3f(x, y, z))) return;
        s.nx = x; s.ny = y; s.nz = z;
    }

    // light
    public static void glLight(int l, int p, FloatBuffer b) {
        float x = b.get(0), y = b.get(1), z = b.get(2);
        if (p == 4611) {
            float ex = mv[0] * x + mv[4] * y + mv[8] * z, ey = mv[1] * x + mv[5] * y + mv[9] * z, ez = mv[2] * x + mv[6] * y + mv[10] * z;
            float n = (float) Math.sqrt(ex * ex + ey * ey + ez * ez);
            s.dir[l - 16384] = new float[] { ex / n, ey / n, ez / n };
        } else if (p == 4609) s.diffuse[l - 16384] = new float[] { x, y, z };
    }
    public static void glLightModel(int p, FloatBuffer b) { s.ambient = new float[] { b.get(0), b.get(1), b.get(2), 1 }; }

    // matrices
    public static void glMatrixMode(int m) { projection = m == 5889; }
    public static void glLoadIdentity() { if (projection) return; mv = ident(); }
    public static void glOrtho(double l, double r, double b, double t, double n, double f) { orthoW = (float) r; orthoH = (float) b; }
    public static void glPushMatrix() { if (!rec(GL11::glPushMatrix)) stack.push(mv.clone()); }
    public static void glPopMatrix() { if (!rec(GL11::glPopMatrix)) mv = stack.pop(); }
    public static void glTranslatef(float x, float y, float z) {
        if (rec(() -> glTranslatef(x, y, z))) return;
        if (z == -2000 || z == -200 && Arrays.equals(mv, ident()) && orthoW > 0 && !keep200) return; // view offset, not part of the GUI space
        float[] t = ident();
        t[12] = x; t[13] = y; t[14] = z;
        mv = mul(mv, t);
    }
    public static boolean keep200;
    public static void glScalef(float x, float y, float z) {
        if (rec(() -> glScalef(x, y, z))) return;
        float[] t = ident();
        t[0] = x; t[5] = y; t[10] = z;
        mv = mul(mv, t);
    }
    public static void glRotatef(float d, float ax, float ay, float az) {
        if (rec(() -> glRotatef(d, ax, ay, az))) return;
        float n = (float) Math.sqrt(ax * ax + ay * ay + az * az);
        float x = ax / n, y = ay / n, z = az / n;
        float c = (float) Math.cos(Math.toRadians(d)), q = (float) Math.sin(Math.toRadians(d)), i = 1 - c;
        mv = mul(mv, new float[] { x * x * i + c, y * x * i + z * q, x * z * i - y * q, 0, x * y * i - z * q, y * y * i + c, y * z * i + x * q, 0,
            x * z * i + y * q, y * z * i - x * q, z * z * i + c, 0, 0, 0, 0, 1 });
    }

    // lists
    public static int glGenLists(int n) { int l = nextList; nextList += n; return l; }
    public static void glNewList(int l, int mode) { compiling = new ArrayList<>(); lists.put(l, compiling); }
    public static void glEndList() { compiling = null; }
    public static void glCallList(int l) {
        List<Runnable> x = lists.get(l);
        if (x != null) for (Runnable r : x) r.run();
    }
    public static void glCallLists(IntBuffer b) { for (int i = b.position(); i < b.limit(); i++) glCallList(b.get(i)); }
    public static void glDeleteLists(int l, int n) { }

    // textures
    public static void glGenTextures(IntBuffer b) { for (int i = b.position(); i < b.limit(); i++) b.put(i, nextTex++); }
    public static void glBindTexture(int t, int id) { if (!rec(() -> glBindTexture(t, id))) s.bound = id; }
    public static void bindName(String n) {
        for (Map.Entry<Integer, String> e : names.entrySet()) if (e.getValue().equals(n)) { s.bound = e.getKey(); return; }
        names.put(nextTex, n);
        s.bound = nextTex++;
    }
    public static void glTexParameteri(int a, int b, int c) { }
    public static void glTexImage2D(int a, int b, int c, int d, int e, int f, int g, int h, ByteBuffer x) { }
    public static void glTexSubImage2D(int a, int b, int c, int d, int e, int f, int g, int h, ByteBuffer x) { }
    public static void glDeleteTextures(IntBuffer b) { }

    // arrays (the tessellator interleaves 32 byte vertices)
    static FloatBuffer pos, uv;
    static ByteBuffer col, nor;
    static final boolean[] on = new boolean[4];
    public static void glEnableClientState(int c) { on[c == 32884 ? 0 : c == 32888 ? 1 : c == 32886 ? 2 : 3] = true; }
    public static void glDisableClientState(int c) { on[c == 32884 ? 0 : c == 32888 ? 1 : c == 32886 ? 2 : 3] = false; }
    public static void glVertexPointer(int n, int stride, FloatBuffer b) { pos = b.slice(); }
    public static void glTexCoordPointer(int n, int stride, FloatBuffer b) { uv = b.slice(); }
    public static void glColorPointer(int n, boolean unsigned, int stride, ByteBuffer b) { col = b.slice(); }
    public static void glNormalPointer(int stride, ByteBuffer b) { nor = b.slice(); }

    /** What NVIDIA's driver makes of a normal given as a byte. tools/test_gl_lighting.py measures it. */
    static float byteNormal(byte b, boolean inList) { return inList ? (2 * b + 1) / 255f : (short) ((b & 255) * 257) / 32767f; }

    public static void glDrawArrays(int mode, int first, int count) {
        if (mode != 4 || count % 6 != 0) throw new IllegalStateException("mode " + mode + " x" + count);
        float[][] data = new float[count][];
        boolean hasUv = on[1], hasCol = on[2], hasNor = on[3];
        for (int i = 0; i < count; i++) {
            float[] d = new float[12];
            for (int k = 0; k < 3; k++) d[k] = pos.get(i * 8 + k);
            if (hasUv) { d[3] = uv.get(i * 8); d[4] = uv.get(i * 8 + 1); }
            if (hasCol) for (int k = 0; k < 4; k++) d[5 + k] = (col.get(i * 32 + k) & 255) / 255f;
            if (hasNor) for (int k = 0; k < 3; k++) d[9 + k] = byteNormal(nor.get(i * 32 + k), compiling != null);
            data[i] = d;
        }
        if (!rec(() -> draw(data, hasUv, hasCol, hasNor))) draw(data, hasUv, hasCol, hasNor);
    }

    static final int[] CORNER = { 0, 1, 2, 5 };

    static int blendId() {
        if (!s.blend) return 0;
        if (s.src == 770 && s.dst == 771) return 1;
        if (s.src == 770 && s.dst == 1) return 2;
        if (s.src == 1 && s.dst == 1) return 3;
        if (s.src == 774 && s.dst == 768) return 4;
        if (s.src == 775 && s.dst == 769) return 5;
        if (s.src == 0 && s.dst == 769) return 6;
        return 99;
    }

    static void draw(float[][] d, boolean hasUv, boolean hasCol, boolean hasNor) {
        for (int q = 0; q < d.length; q += 6) {
            Quad o = new Quad();
            o.tex = s.texture ? names.getOrDefault(s.bound, "#" + s.bound) : "";
            o.blend = blendId();
            boolean always = func == 518; // GEQUAL over an already filled screen: passes everywhere
            o.flags = (s.depth && !always ? 1 : 0) | (s.depth && s.mask ? 2 : 0) | (s.alpha ? 4 : 0) | (s.light && s.cull ? 8 : 0);
            for (int c = 0; c < 4; c++) vertex(d[q + CORNER[c]], o.v, c * 9, hasUv && s.texture, hasCol, hasNor);
            out.add(o);
        }
    }

    static float clamp(float x) { return x < 0 ? 0 : x > 1 ? 1 : x; }

    static void vertex(float[] in, float[] o, int at, boolean hasUv, boolean hasCol, boolean hasNor) {
        for (int r = 0; r < 3; r++) o[at + r] = mv[r] * in[0] + mv[4 + r] * in[1] + mv[8 + r] * in[2] + mv[12 + r];
        if (hasUv) { o[at + 3] = in[3]; o[at + 4] = in[4]; }
        float r = hasCol ? in[5] : s.r, g = hasCol ? in[6] : s.g, b = hasCol ? in[7] : s.b, a = hasCol ? in[8] : s.a;
        if (s.light) {
            if (!s.material) { r = g = b = .8f; a = 1; }
            float[] n = hasNor ? new float[] { in[9], in[10], in[11] } : new float[] { s.nx, s.ny, s.nz };
            float[] e = eyeNormal(n);
            float lr = s.ambient[0], lg = s.ambient[1], lb = s.ambient[2];
            for (int l = 0; l < 2; l++) {
                if (!s.lamp[l]) continue;
                float dot = Math.max(0, e[0] * s.dir[l][0] + e[1] * s.dir[l][1] + e[2] * s.dir[l][2]);
                lr += s.diffuse[l][0] * dot; lg += s.diffuse[l][1] * dot; lb += s.diffuse[l][2] * dot;
            }
            r *= lr; g *= lg; b *= lb;
        }
        o[at + 5] = clamp(r); o[at + 6] = clamp(g); o[at + 7] = clamp(b); o[at + 8] = clamp(a);
    }

    /** Normal times the inverse model-view, rescaled by the length of that inverse's third row when enabled. */
    static float[] eyeNormal(float[] n) {
        double a = mv[0], b = mv[4], c = mv[8], d = mv[1], e = mv[5], f = mv[9], g = mv[2], h = mv[6], i = mv[10];
        double det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
        double[][] v = { { (e * i - f * h) / det, (c * h - b * i) / det, (b * f - c * e) / det },
            { (f * g - d * i) / det, (a * i - c * g) / det, (c * d - a * f) / det },
            { (d * h - e * g) / det, (b * g - a * h) / det, (a * e - b * d) / det } };
        double k = 1;
        if (s.rescale) k = 1 / Math.sqrt(v[2][0] * v[2][0] + v[2][1] * v[2][1] + v[2][2] * v[2][2]);
        float[] o = new float[3];
        for (int col = 0; col < 3; col++) o[col] = (float) (k * (n[0] * v[0][col] + n[1] * v[1][col] + n[2] * v[2][col]));
        return o;
    }

    public static void write(DataOutputStream w) throws java.io.IOException {
        w.writeInt(out.size());
        for (Object x : out) {
            if (x instanceof Mark) {
                Mark m = (Mark) x;
                w.writeByte(1);
                for (float f : m.m) w.writeFloat(f);
                w.writeByte(m.extra.length);
                for (float f : m.extra) w.writeFloat(f);
            } else {
                Quad q = (Quad) x;
                w.writeByte(0);
                w.writeUTF(q.tex);
                w.writeByte(q.blend);
                w.writeByte(q.flags);
                for (float f : q.v) w.writeFloat(f);
            }
        }
    }
}
