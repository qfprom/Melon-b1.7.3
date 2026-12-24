import java.io.*;
import java.lang.reflect.*;
import java.util.*;

/**
 * Runs the real Beta world (class fd) on made-up terrain and prints what it did, one JSON line per
 * checkpoint. crates/core/examples/world_probe.rs does the same with our world. Reads one command per
 * line; tools/test_world_parity.py has the list.
 *
 * Every block is swapped for a recorder with the same material and table values, so only the world
 * itself is compared, not what single blocks do.
 */
public class WorldOracle {
    // --- shared made-up randomness ---

    static int mix(int a, int b, int c, int d) {
        int h = a * 374761393 + b * 668265263 + c * 1274126177 + d * 1911520717;
        h = (h ^ (h >>> 13)) * 1103515245;
        return h ^ (h >>> 16);
    }
    static int pick(int a, int b, int c, int d, int n) { return (mix(a, b, c, d) >>> 1) % n; }

    /** FNV-1a over everything put in. */
    static class Hash {
        long h = 0xcbf29ce484222325L;
        long count = 0;
        void one(int b) { h = (h ^ (b & 255)) * 0x100000001b3L; }
        void i(int v) { for (int s = 0; s < 32; s += 8) one(v >> s); }
        void l(long v) { i((int) v); i((int) (v >> 32)); }
        void f(float v) { i(Float.floatToIntBits(v + 0.0F)); }
        void d(double v) { l(Double.doubleToLongBits(v + 0.0)); }
        void bytes(byte[] b) { for (byte v : b) one(v); }
        public String toString() { return String.format("%016x", h); }
    }

    /** java.util.Random with a state that can be read. */
    static class Rand extends Random {
        long state;
        Rand(long seed) { super(seed); setSeed(seed); }
        @Override public void setSeed(long seed) { state = (seed ^ 0x5DEECE66DL) & ((1L << 48) - 1); }
        @Override protected int next(int bits) {
            state = (state * 0x5DEECE66DL + 0xBL) & ((1L << 48) - 1);
            return (int) (state >>> (48 - bits));
        }
    }

    static StringBuilder line = new StringBuilder();
    static void put(String key, Object value) { line.append(line.length() == 0 ? "" : ",").append("\"").append(key).append("\":\"").append(value).append("\""); }
    static void end() { System.out.println("{" + line + "}"); line.setLength(0); }

    // --- recorder blocks ---

    static Hash calls;
    static StringBuilder text;
    static boolean react;
    static int reactSeed;
    static boolean[] opaque;

    static void log(fd w, char kind, int x, int y, int z, int id, int extra) {
        calls.count++;
        calls.i(kind); calls.i(x); calls.i(y); calls.i(z); calls.i(id); calls.i(extra);
        if (text != null) text.append(kind).append(' ').append(x).append(' ').append(y).append(' ').append(z).append(' ').append(id).append(' ').append(extra).append('\n');
    }

    static class Recorder extends uu {
        final uu real;
        Recorder(int id, uu real) { super(id, real.bA); this.real = real; }
        /** The table is wrong for the double slab, which fills it in before it knows that it is one. Snow asks the block. */
        @Override public boolean c() { return real == null ? opaque[bn] : real.c(); }
        @Override public boolean d() { return real == null || real.d(); }
        @Override public boolean a(int meta, boolean liquids) { return real.a(meta, liquids); }
        @Override public eq e(fd w, int x, int y, int z) { return real.e(w, x, y, z) == null ? null : super.e(w, x, y, z); }
        @Override public void c(fd w, int x, int y, int z) { log(w, 'P', x, y, z, bn, 0); }
        @Override public void b(fd w, int x, int y, int z) { log(w, 'R', x, y, z, bn, 0); }
        @Override public void b(fd w, int x, int y, int z, int from) {
            log(w, 'N', x, y, z, bn, from);
            if (react && pick(reactSeed, x, y, z, 4) == 0) w.c(x, y, z, bn, 1 + pick(reactSeed + 1, x, y, z, 12));
        }
        @Override public void a(fd w, int x, int y, int z, Random r) {
            log(w, 'T', x, y, z, bn, 0);
            if (!react) return;
            int t = (int) w.t();
            if (pick(reactSeed + 2, x ^ t, y, z, 3) != 0) w.c(x, y, z, bn, pick(reactSeed + 3, x, y ^ t, z, 20));
            if (pick(reactSeed + 4, x, y, z ^ t, 6) == 0) w.f(x, y + 1, z, pick(reactSeed + 5, x, y, z, 97));
        }
    }

    static void installRecorders() throws Exception {
        boolean[] n = uu.n.clone(), o = uu.o.clone(), p = uu.p.clone(), r = uu.r.clone(), t = uu.t.clone();
        int[] q = uu.q.clone(), s = uu.s.clone();
        opaque = o;
        for (int id = 1; id < 256; id++) {
            uu real = uu.m[id];
            if (real == null) continue;
            uu.m[id] = null;
            new Recorder(id, real);
        }
        System.arraycopy(n, 0, uu.n, 0, 256); System.arraycopy(o, 0, uu.o, 0, 256); System.arraycopy(p, 0, uu.p, 0, 256);
        System.arraycopy(r, 0, uu.r, 0, 256); System.arraycopy(t, 0, uu.t, 0, 256);
        System.arraycopy(q, 0, uu.q, 0, 256); System.arraycopy(s, 0, uu.s, 0, 256);
    }

    // --- made-up world ---

    static final int[] CLEAR = {1, 20, 8, 9, 10, 51};

    /** Terrain style 0: any block ID, caves, floating bits. Style 1: only full cubes, liquids and fire, very open. */
    static byte[] terrain(int seed, int style, int cx, int cz) {
        byte[] out = new byte[32768];
        for (int x = 0; x < 16; x++) for (int z = 0; z < 16; z++) {
            int wx = cx * 16 + x, wz = cz * 16 + z;
            int base = 48 + pick(seed, wx >> 2, 0, wz >> 2, 24);
            boolean tall = pick(seed + 5, wx, 0, wz, 60) == 0;
            for (int y = 0; y < 128; y++) {
                int r = pick(seed + 1, wx, y, wz, 400);
                int id;
                if (style == 1) id = r < 60 ? CLEAR[pick(seed + 2, wx, y, wz, CLEAR.length)] : 0;
                else if (y == 0) id = 7;
                else if (y < base) id = r < 280 ? 1 : r < 340 ? 0 : 1 + pick(seed + 2, wx, y, wz, 96);
                else if (y == base) { int k = pick(seed + 3, wx, 0, wz, 8); id = k == 0 ? 12 : k < 3 ? 9 : k == 3 ? 0 : 2; }
                else if (tall && y > 120) id = 1;
                else id = r == 0 ? 1 + pick(seed + 2, wx, y, wz, 96) : 0;
                out[x << 11 | z << 7 | y] = (byte) id;
            }
        }
        return out;
    }

    static class Biome extends kd {
        /** Whose sky colours to use, if not the common ones. */
        kd sky;
        Biome(boolean snows, boolean rains) throws Exception {
            for (Field f : kd.class.getDeclaredFields()) {
                if (Modifier.isStatic(f.getModifiers()) || f.getType() != boolean.class) continue;
                f.setAccessible(true);
                if (f.getName().equals("v")) f.setBoolean(this, snows);
                if (f.getName().equals("w")) f.setBoolean(this, rains);
            }
        }
        @Override public int a(float temperature) { return sky == null ? super.a(temperature) : sky.a(temperature); }
    }

    static class Biomes extends xv {
        final int seed;
        final Biome[] kinds;
        Biomes(int seed) {
            this.seed = seed;
            try { kinds = new Biome[]{new Biome(true, true), new Biome(false, true), new Biome(false, false), new Biome(true, false)}; }
            catch (Exception e) { throw new RuntimeException(e); }
        }
        @Override public kd a(int x, int z) { return kinds[pick(seed + 9, x >> 3, 0, z >> 3, 4)]; }
        double temperature;
        @Override public double b(int x, int z) { return temperature; }
    }

    static class Terrain implements cl {
        final fd w; final int seed, style;
        Terrain(fd w, int seed, int style) { this.w = w; this.seed = seed; this.style = style; }
        public boolean a(int x, int z) { return true; }
        public lm b(int x, int z) { lm c = new lm(w, terrain(seed, style, x, z), x, z); if (!w.t.e) c.c(); return c; }  // the Nether's generator leaves heights and light at zero
        public lm c(int x, int z) { return b(x, z); }
        public void a(cl from, int cx, int cz) {
            log(w, 'G', cx, 0, cz, 0, 0);
            if (style == 1) return;
            for (int i = 0; i < 40; i++) {
                int x = cx * 16 + 8 + pick(seed + 20, cx, i, cz, 16), z = cz * 16 + 8 + pick(seed + 21, cx, i, cz, 16);
                int y = pick(seed + 22, cx, i, cz, 128), id = pick(seed + 23, cx, i, cz, 97);
                if (i % 2 == 0) w.a(x, y, z, id, pick(seed + 24, cx, i, cz, 16)); else w.c(x, y, z, id);
            }
        }
        public boolean a(boolean all, yb progress) { return true; }
        public boolean a() { return false; }
        public boolean b() { return true; }
        public String c() { return "test"; }
    }

    /** Dimension with the real class's sky, and our terrain and biomes. */
    static xa dimension(int kind, final int seed, final int style) {
        if (kind == -1) return new wd() {
            @Override public void a() { b = new Biomes(seed); c = true; d = true; e = true; g = -1; }
            @Override public cl b() { return new Terrain(a, seed, style); }
        };
        if (kind == 1) return new ay() {
            @Override public void a() { b = new Biomes(seed); g = 1; }
            @Override public cl b() { return new Terrain(a, seed, style); }
        };
        return new rh() {
            @Override protected void a() { b = new Biomes(seed); }
            @Override public cl b() { return new Terrain(a, seed, style); }
        };
    }

    static class NoSave implements wt {
        public ei c() { return null; }
        public void b() {}
        public bf a(xa dim) { return null; }
        public void a(ei info, List players) {}
        public void a(ei info) {}
        public File a(String name) { return null; }
    }

    static class Listener implements pm {
        public void a(int x, int y, int z) {}
        public void b(int a, int b, int c, int d, int e, int f) {}
        public void a(String name, double x, double y, double z, float volume, float pitch) {
            log(null, 'S', (int) Math.floor(x), (int) Math.floor(y), (int) Math.floor(z), Float.floatToIntBits(volume), Float.floatToIntBits(pitch));
        }
        public void a(String name, double a, double b, double c, double d, double e, double f) {}
        public void a(sn e) {}
        public void b(sn e) {}
        public void e() { log(null, 'D', 0, 0, 0, 0, 0); }
        public void a(String name, int x, int y, int z) {}
        public void a(int x, int y, int z, ow tile) {}
        public void a(gs who, int a, int b, int c, int d, int e) {}
    }

    static class FakePlayer extends gs {
        FakePlayer(fd w, double x, double y, double z) { super(w); aM = x; aN = y; aO = z; }
        @Override public void v() {}
    }

    static Object get(fd w, String name) throws Exception { Field f = fd.class.getDeclaredField(name); f.setAccessible(true); return f.get(w); }
    static void set(fd w, String name, Object v) throws Exception { Field f = fd.class.getDeclaredField(name); f.setAccessible(true); f.set(w, v); }

    static fd world(int seed, int dim, int style) throws Exception {
        calls = new Hash();
        react = false;
        reactSeed = seed;
        fd w = new fd(new NoSave(), "test", dimension(dim, seed, style), (long) seed);
        w.r = new Rand(seed);
        w.g = w.r.nextInt();
        set(w, "Q", w.r.nextInt(12000));
        w.a(false, false);
        w.u.add(new Listener());
        return w;
    }

    static void load(fd w, int x0, int x1, int z0, int z1) { for (int x = x0; x <= x1; x++) for (int z = z0; z <= z1; z++) w.v.c(x, z); }

    // --- checkpoints ---

    static byte[] nibbles(wi n) { return n.a; }

    static void chunks(fd w, int x0, int x1, int z0, int z1) {
        Hash blocks = new Hash(), meta = new Hash(), sky = new Hash(), glow = new Hash(), height = new Hash();
        StringBuilder each = new StringBuilder();
        for (int x = x0; x <= x1; x++) for (int z = z0; z <= z1; z++) {
            lm c = w.c(x, z);
            blocks.bytes(c.b); meta.bytes(nibbles(c.e)); sky.bytes(nibbles(c.f)); glow.bytes(nibbles(c.g)); height.bytes(c.h); height.i(c.i);
            Hash h = new Hash(); h.bytes(nibbles(c.f)); h.bytes(nibbles(c.g)); h.bytes(c.h);
            each.append(h.toString().substring(12));
        }
        put("blocks", blocks); put("meta", meta); put("sky", sky); put("glow", glow); put("height", height); put("each", each);
    }

    static void state(fd w) throws Exception {
        put("calls", calls.count + ":" + calls);
        put("rand", Long.toHexString(((Rand) w.r).state)); put("lcg", w.g); put("wait", get(w, "Q"));
        put("ticks", ((Collection) get(w, "E")).size());
        put("queue", ((List) get(w, "C")).size());
    }

    static void drain(fd w) { while (w.j()) {} }

    // --- commands ---

    static void tables() {
        for (int id = 0; id < 256; id++) {
            uu b = uu.m[id];
            put("id", id); put("opacity", uu.q[id]); put("emission", uu.s[id]);
            put("random", uu.n[id]); put("redraw", uu.t[id]);
            put("tile", uu.p[id]);
            put("blocks", b != null && b.bA.c()); put("liquid", b != null && b.bA.d());
            put("cube", b != null && b.bA.h() && b.d());
            end();
        }
    }

    /** Edits in the middle of a 7x7 area, checked before, during and after light has settled. */
    static void light(int seed, int dim, int steps) throws Exception {
        fd w = world(seed, dim, 0);
        for (int x = -3; x <= 3; x++) for (int z = -3; z <= 3; z++) {
            w.v.c(x, z);
            if (seed % 2 == 0) for (int i = pick(seed + 30, x, 0, z, 3); i > 0; i--) w.j();
        }
        put("light", "loaded"); state(w); chunks(w, -3, 3, -3, 3); end();
        if (seed % 3 == 0) drain(w);
        for (int step = 0; step < steps; step++) {
            for (int i = 0; i < 60; i++) {
                int k = step * 100 + i;
                int x = pick(seed + 40, k, 0, 0, 108) - 46, z = pick(seed + 41, k, 0, 0, 108) - 46;
                if (i % 3 == 0) { x = pick(seed + 42, k, 0, 0, 6) - 3; z = pick(seed + 42, k, 1, 0, 6) - 3; }
                int y = i % 5 == 0 ? w.d(x, z) - 1 + pick(seed + 43, k, 0, 0, 3) : pick(seed + 43, k, 0, 0, 130) - 1;
                int roll = pick(seed + 44, k, 0, 0, 10);
                int id = roll < 4 ? 0 : roll < 6 ? 1 : pick(seed + 45, k, 0, 0, 97);
                int meta = pick(seed + 46, k, 0, 0, 16);
                boolean did = false;
                switch (pick(seed + 47, k, 0, 0, 6)) {
                    case 0: did = w.a(x, y, z, id, meta); break;
                    case 1: did = w.c(x, y, z, id); break;
                    case 2: did = w.b(x, y, z, id, meta); break;
                    case 3: did = w.f(x, y, z, id); break;
                    case 4: w.d(x, y, z, meta); break;
                    case 5: did = w.e(x, y, z, meta); did = false; break;
                }
                calls.i(did ? 1 : 0);
            }
            put("light", "edited " + step); state(w); chunks(w, -3, 3, -3, 3); end();
            for (int i = pick(seed + 48, step, 0, 0, 4); i > 0; i--) w.j();
            put("light", "partly " + step); state(w); chunks(w, -3, 3, -3, 3); end();
            if (step % 3 == 2) { drain(w); put("light", "settled " + step); state(w); chunks(w, -3, 3, -3, 3); end(); }
        }
        drain(w);
        for (int dark = 0; dark <= 11; dark += 11) {
            w.f = dark;
            Hash value = new Hash(), stored = new Hash(), open = new Hash(), drawn = new Hash();
            for (int x = -46; x <= 61; x++) for (int z = -46; z <= 61; z++) for (int y = -2; y <= 129; y++) {
                value.i(w.n(x, y, z)); stored.i(w.m(x, y, z));
                stored.i(w.a(eb.a, x, y, z)); stored.i(w.a(eb.b, x, y, z));
                if (y >= 0 && y < 128) open.i(w.l(x, y, z) ? 1 : 0);
                drawn.f(w.c(x, y, z)); drawn.f(w.a(x, y, z, 7));
            }
            put("light", "read " + dark); put("value", value); put("stored", stored); put("open", open); put("drawn", drawn);
            put("outside", w.n(40000000, 64, 0) + " " + w.a(eb.a, 40000000, 64, 0) + " " + w.a(eb.b, 40000000, 64, 0) + " " + w.a(eb.a, 900, 64, 900) + " " + w.a(eb.b, 900, 64, 900));
            end();
        }
    }

    /** Scheduled ticks that schedule more ticks and change blocks. */
    static void ticks(int seed, int count, int length) throws Exception {
        fd w = world(seed, 0, 0);
        load(w, -3, 3, -3, 3);
        drain(w);
        react = true;
        for (int i = 0; i < count; i++) {
            int x = pick(seed + 50, i, 0, 0, 100) - 42, z = pick(seed + 51, i, 0, 0, 100) - 42, y = pick(seed + 52, i, 0, 0, 128);
            int id = i % 9 == 0 ? pick(seed + 53, i, 0, 0, 97) : w.a(x, y, z);
            w.c(x, y, z, id, pick(seed + 54, i, 0, 0, 40));
            if (i % 7 == 0) w.c(x, y, z, id, 1);
        }
        put("ticks", "queued"); state(w); end();
        for (int t = 0; t < length; t++) {
            w.l();
            put("ticks", t); state(w); end();
        }
        react = false;
        for (int i = 0; i < 3; i++) { put("ticks", "all " + w.a(true)); state(w); end(); }
        w.a = true;
        for (int i = 0; i < 200; i++) {
            int x = pick(seed + 55, i, 0, 0, 100) - 42, z = pick(seed + 56, i, 0, 0, 100) - 42, y = pick(seed + 57, i, 0, 0, 80);
            w.c(x, y, z, w.a(x, y, z), 5);
        }
        put("ticks", "immediate"); state(w); chunks(w, -3, 3, -3, 3); end();
    }

    /** The whole world tick with players around, in a storm. */
    static void play(int seed, int dim, int length) throws Exception {
        fd w = world(seed, dim, 0);
        load(w, -11, 14, -13, 11);
        drain(w);
        put("play", "loaded"); state(w); end();
        w.d.add(new FakePlayer(w, 8.5, 60.0, 8.5));
        w.d.add(new FakePlayer(w, 60.3, 40.0, -40.7));
        w.x.b(true); w.x.f(length * 2 / 3); w.x.a(true); w.x.e(length * 3 / 4);
        set(w, "Q", 5);
        w.x.a(11500L);
        for (int t = 0; t < length; t++) {
            if (t % 400 == 390) set(w, "Q", 5);
            w.l();
            if (t % 20 == 0) for (int i = 0; i < 3; i++) w.j();
            if (t % 10 == 9) {
                Hash bolts = new Hash();
                for (Object o : w.e) { sn b = (sn) o; bolts.d(b.aM); bolts.d(b.aN); bolts.d(b.aO); }
                put("play", t); state(w); put("bolts", w.e.size() + ":" + bolts); put("time", w.t()); put("dark", w.f); put("since", w.m); end();
            }
        }
        put("play", "end"); chunks(w, -11, 14, -13, 11); end();
    }

    static void weatherInto(Hash h, fd w) {
        h.i(w.x.o() ? 1 : 0); h.i(w.x.p()); h.i(w.x.m() ? 1 : 0); h.i(w.x.n());
        h.f(w.g(1)); h.f(w.g(0)); h.f(w.g(0.5F)); h.f(w.f(1)); h.f(w.f(0)); h.f(w.f(0.5F)); h.i(w.B() ? 1 : 0); h.i(w.C() ? 1 : 0);
        h.i(w.f); h.l(w.t());
    }

    static void weather(int seed, int dim, int length) throws Exception {
        fd w = world(seed, dim, 0);
        Hash h = new Hash();
        for (int t = 1; t <= length; t++) {
            w.l();
            weatherInto(h, w);
            if (t % 5000 == 0) { put("weather", t); put("hash", h); put("rain", w.x.o() + " " + w.x.p()); put("thunder", w.x.m() + " " + w.x.n()); state(w); end(); }
        }
    }

    static void color(Hash h, bt c) { h.f((float) c.a); h.f((float) c.b); h.f((float) c.c); }

    /** Sun, darkness and colours for every tick of a day in several kinds of weather. */
    static void sky(int dim) throws Exception {
        fd w = world(1, dim, 0);
        FakePlayer eye = new FakePlayer(w, 0, 64, 0);
        if (dim == 1) for (Biome b : ((Biomes) w.t.b).kinds) b.sky = kd.m;
        float[] strengths = {0.0F, 0.13F, 0.5F, 1.0F};
        for (int mode = 0; mode < 6; mode++) {
            float rain = strengths[Math.min(mode, 3)], thunder = mode < 3 ? 0 : strengths[mode - 2];
            w.i = rain * 0.9F; w.j = rain; w.k = thunder * 0.9F; w.l = thunder;
            w.n = mode == 5 ? 2 : 0;
            Hash angle = new Hash(), dark = new Hash(), star = new Hash(), sky = new Hash(), cloud = new Hash(), fog = new Hash(), glow = new Hash();
            for (int t = 0; t <= 24000; t++) for (int p = 0; p < 3; p++) {
                float partial = p * 0.5F;
                w.x.a((long) t * (mode == 1 ? 7919L : 1L));
                ((Biomes) w.t.b).temperature = pick(t, p, mode, 0, 1001) / 1000.0;
                angle.f(w.b(partial)); dark.i(w.a(partial)); star.f(w.e(partial));
                color(sky, w.a(eye, partial)); color(cloud, w.c(partial)); color(fog, w.d(partial));
                float[] g = w.t.a(w.b(partial), partial);
                glow.i(g == null ? 0 : 1);
                if (g != null) for (float v : g) glow.f(v);
                bt.b();
                if ((t % 1000 == 0 || t % 1000 == 500) && p == 2) {
                    put("sky", mode + " " + t); put("angle", angle); put("dark", dark); put("star", star); put("color", sky); put("cloud", cloud); put("fog", fog); put("glow", glow); end();
                }
            }
        }
        StringBuilder table = new StringBuilder();
        for (float v : w.t.f) table.append(Integer.toHexString(Float.floatToIntBits(v))).append(' ');
        put("sky", "brightness"); put("table", table); end();
    }

    static double real(int a, int b, int c, double lo, double hi) { return lo + (hi - lo) * pick(a, b, c, 0, 100003) / 100003.0; }

    /** Rays and box queries through open terrain. */
    static void trace(int seed, int count) throws Exception {
        fd w = world(seed, 0, 1);
        load(w, -4, 4, -4, 4);
        int hits = 0;
        Hash h = new Hash();
        for (int i = 0; i < count; i++) {
            double x = real(seed + 60, i, 0, -20, 20), y = real(seed + 60, i, 1, 5, 120), z = real(seed + 60, i, 2, -20, 20);
            double reach = i % 4 == 0 ? 40 : 6;
            double tx = x + real(seed + 60, i, 3, -reach, reach), ty = y + real(seed + 60, i, 4, -6, 6), tz = z + real(seed + 60, i, 5, -reach, reach);
            if (i % 11 == 0) tx = x;
            if (i % 13 == 0) { y = Math.floor(y); ty = y; }
            if (i % 17 == 0) x = Math.floor(x);
            vf hit = w.a(bt.b(x, y, z), bt.b(tx, ty, tz), i % 3 == 0, i % 5 == 0);
            if (hit == null) h.i(-1); else { hits++; h.i(hit.b); h.i(hit.c); h.i(hit.d); h.i(hit.e); h.d(hit.f.a); h.d(hit.f.b); h.d(hit.f.c); }
            double sx = real(seed + 61, i, 0, 0.1, 3), sy = real(seed + 61, i, 1, 0.1, 3), sz = real(seed + 61, i, 2, 0.1, 3);
            eq box = eq.a(x, y, z, x + sx, y + sy, z + sz);
            List found = w.a((sn) null, box);
            h.i(found.size());
            for (Object o : found) { eq b = (eq) o; h.d(b.a); h.d(b.b); h.d(b.c); h.d(b.d); h.d(b.e); h.d(b.f); }
            h.i(w.b(box) ? 1 : 0); h.i(w.c(box) ? 1 : 0);
            if (i % 8 == 0) h.f(w.a(bt.b(tx, ty, tz), box));
            bt.b(); eq.b();
            if (i % 100 == 99) { put("trace", i); put("hits", hits); put("hash", h); end(); }
        }
    }

    static class SpawnWorld extends fd {
        SpawnWorld(int seed) { super(new NoSave(), "test", dimension(0, seed, 0), (long) seed); }
        void search() { c(); }
    }

    static void spawn(int seed) throws Exception {
        calls = new Hash();
        SpawnWorld w = new SpawnWorld(seed);
        w = new SpawnWorld(seed);
        w.r = new Rand(seed);
        w.search();
        put("spawn", w.x.c() + " " + w.x.d() + " " + w.x.e()); put("rand", Long.toHexString(((Rand) w.r).state)); end();
        for (int i = 0; i < 20; i++) {
            w.x.a(pick(seed + 70, i, 0, 0, 400) - 200, i % 4 == 0 ? 0 : 70, pick(seed + 71, i, 0, 0, 400) - 200);
            w.d();
            put("moved", w.x.c() + " " + w.x.d() + " " + w.x.e()); put("rand", Long.toHexString(((Rand) w.r).state)); end();
        }
    }

    /** Real Nether chunks with real blocks, in a scrambled order, light partly drained in between. */
    static void nether(int seed, int radius) throws Exception {
        calls = new Hash();
        fd w = new fd(new NoSave(), "test", xa.a(-1), (long) seed);
        w.r = new Rand(seed);
        w.g = w.r.nextInt();
        set(w, "Q", w.r.nextInt(12000));
        int side = radius * 2 + 1;
        for (int i = 0; i < side * side; i++) {
            int n = i * 31 % (side * side);
            w.v.c(n / side - radius, n % side - radius);
            for (int k = pick(seed + 90, i, 0, 0, 4); k > 0; k--) w.j();
            if (i % 20 == 19) { put("nether", i); state(w); end(); }
        }
        put("nether", "loaded"); state(w); chunks(w, -radius, radius, -radius, radius); end();
        drain(w);
        put("nether", "settled"); state(w); chunks(w, -radius, radius, -radius, radius); end();
    }

    static class Thing extends sn {
        Thing(fd w) { super(w); }
        @Override protected void b() {}
        @Override protected void a(nu n) {}
        @Override protected void b(nu n) {}
    }

    /** Which entities a box finds, and in what order, while they wander between chunk sections. */
    static void entities(int seed, int steps) throws Exception {
        fd w = world(seed, 0, 1);
        load(w, -3, 3, -3, 3);
        List<Thing> all = new ArrayList<>();
        for (int i = 0; i < 80; i++) {
            Thing e = new Thing(w);
            e.bg = 0.6F; e.bh = 1.8F;
            e.e(real(seed + 80, i, 0, -40, 55), real(seed + 80, i, 1, -30, 150), real(seed + 80, i, 2, -40, 55));
            w.b(e);
            all.add(e);
        }
        for (int step = 0; step < steps; step++) {
            for (int i = 0; i < all.size(); i++) {
                Thing e = all.get(i);
                if (pick(seed + 81, step, i, 0, 3) == 0) e.e(e.aM + real(seed + 82, step, i, -9, 9), e.aN + real(seed + 83, step, i, -9, 9), e.aO + real(seed + 84, step, i, -9, 9));
                if (e.aM > -45 && e.aM < 60 && e.aO > -45 && e.aO < 60) w.a(e, false);
            }
            StringBuilder s = new StringBuilder();
            for (int q = 0; q < 6; q++) {
                double x = real(seed + 85, step, q, -30, 40), y = real(seed + 86, step, q, -20, 140), z = real(seed + 87, step, q, -30, 40);
                int skip = pick(seed + 88, step, q, 0, 80);
                for (Object o : w.b(all.get(skip), eq.a(x, y, z, x + 25, y + 30, z + 25))) s.append(all.indexOf(o)).append(' ');
                s.append("/ ");
            }
            put("entities", step); put("found", s); end();
        }
    }

    public static void main(String[] args) throws Exception {
        // Beta's own prints must not get between the JSON lines.
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        List<String[]> todo = new ArrayList<>();
        for (String s; (s = in.readLine()) != null; ) if (!s.trim().isEmpty()) todo.add(s.trim().split(" "));
        if (todo.isEmpty()) throw new IllegalArgumentException("no commands");
        boolean ready = false;
        if (System.getenv("MELON_TRACE") != null) text = new StringBuilder();
        for (String[] c : todo) {
            if (c[0].equals("tables")) { if (ready) throw new IllegalStateException("tables must come first"); uu.u.hashCode(); tables(); continue; }
            if (c[0].equals("nether")) {
                if (ready) throw new IllegalStateException("nether needs the real blocks");
                uu.u.hashCode(); nether(Integer.parseInt(c[1]), Integer.parseInt(c[2])); continue;
            }
            if (!ready) { uu.u.hashCode(); installRecorders(); ready = true; }
            int[] n = new int[c.length - 1];
            for (int i = 0; i < n.length; i++) n[i] = Integer.parseInt(c[i + 1]);
            switch (c[0]) {
                case "light": light(n[0], n[1], n[2]); break;
                case "ticks": ticks(n[0], n[1], n[2]); break;
                case "play": play(n[0], n[1], n[2]); break;
                case "weather": weather(n[0], n[1], n[2]); break;
                case "sky": sky(n[0]); break;
                case "trace": trace(n[0], n[1]); break;
                case "spawn": spawn(n[0]); break;
                case "entities": entities(n[0], n[1]); break;
                default: throw new IllegalArgumentException("unknown command " + c[0]);
            }
        }
        if (text != null) System.err.print(text);
    }
}
