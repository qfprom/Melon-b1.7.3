import java.io.*;
import java.lang.reflect.*;
import java.util.*;

/**
 * Oracle for core/src/dimension. Reads one case per line, prints one JSON line per case.
 * Default package so the obfuscated classes can be called directly.
 *
 *   raw DIM SEED CX CZ                 one chunk straight from the generator, no populate
 *   pop SEED WORLDRAND CX CZ CX CZ ... load chunks in order through the chunk cache, dump all of them
 *   ignite CASE | broken CASE          fuzzed portal frames: fire placed inside, or a block removed
 *   travel CASE                        teleporter search and creation on fuzzed terrain
 *   tables | materials                 brightness, block property tables
 *   sky DIM TIME PARTIAL RAIN THUNDER TEMP FLASH   colours and angles, bits
 *   timer CASE                         time in portal on the real player class, driven by a touch pattern
 *   switch CASE                        the client's own dimension switch: scaling, search height, arrival
 *   effects CASE                       shape, visible faces, sound and particles of a portal block
 *   bed CASE                           explosion site of a bed used where respawn is impossible
 *   needle CASE                        compass and clock needle motion
 */
public class DimensionOracle {
    /** Save handler that stores nothing. */
    static class NoSave implements wt {
        public ei c() { return null; }
        public void b() {}
        public bf a(xa p) { return null; }
        public void a(ei i, List l) {}
        public void a(ei i) {}
        public File a(String s) { return null; }
    }

    /** Provider serving fuzzed terrain (all air away from the origin). */
    static class FuzzProvider implements cl {
        final fd w; final Map<Long, byte[]> data = new HashMap<>();
        FuzzProvider(fd w) { this.w = w; }
        public boolean a(int x, int z) { return true; }
        public lm b(int x, int z) {
            byte[] b = data.get(key(x, z));
            return new lm(w, b == null ? new byte[32768] : b.clone(), x, z);
        }
        public lm c(int x, int z) { return b(x, z); }
        public void a(cl p, int x, int z) {}
        public boolean a(boolean b, yb y) { return true; }
        public boolean a() { return false; }
        public boolean b() { return true; }
        public String c() { return "fuzz"; }
        void set(int x, int y, int z, int id) {
            data.computeIfAbsent(key(x >> 4, z >> 4), k -> new byte[32768])[(x & 15) << 11 | (z & 15) << 7 | y] = (byte) id;
        }
    }

    static long key(int x, int z) { return ((long) x << 32) | (z & 0xffffffffL); }

    static Field field(Class<?> c, String n) throws Exception { Field f = c.getDeclaredField(n); f.setAccessible(true); return f; }

    static fd world(int dim, long seed) { return new fd(new NoSave(), "w", xa.a(dim), seed); }

    static fd fuzzWorld(int dim, FuzzProvider[] out) throws Exception {
        fd w = world(dim, 1L);
        FuzzProvider p = new FuzzProvider(w);
        field(fd.class, "v").set(w, new ok(w, null, p));
        out[0] = p;
        return w;
    }

    static String rle(byte[] a) {
        StringBuilder s = new StringBuilder();
        for (int i = 0; i < a.length;) {
            int j = i;
            while (j < a.length && a[j] == a[i]) j++;
            s.append(a[i] & 255).append('*').append(j - i).append(',');
            i = j;
        }
        return s.toString();
    }

    static String chunkJson(lm c) throws Exception {
        byte[] meta = (byte[]) field(wi.class, "a").get(c.e);
        return "{\"cx\":" + c.j + ",\"cz\":" + c.k + ",\"blocks\":\"" + rle(c.b) + "\",\"meta\":\"" + rle(meta)
            + "\",\"height\":\"" + rle(c.h) + "\"}";
    }

    static String chunks(fd w) throws Exception {
        Map<?, ?> m = (Map<?, ?>) field(ok.class, "e").get(w.w());
        List<lm> l = new ArrayList<>();
        for (Object o : m.values()) l.add((lm) o);
        l.sort((a, b) -> a.j != b.j ? Integer.compare(a.j, b.j) : Integer.compare(a.k, b.k));
        StringBuilder s = new StringBuilder("[");
        for (lm c : l) { if (s.length() > 1) s.append(','); s.append(chunkJson(c)); }
        return s.append(']').toString();
    }

    static String ticks(fd w) throws Exception {
        StringBuilder s = new StringBuilder("[");
        for (Object o : (TreeSet<?>) field(fd.class, "E").get(w)) {
            qy t = (qy) o;
            if (s.length() > 1) s.append(',');
            s.append("[").append(t.a).append(',').append(t.b).append(',').append(t.c).append(',').append(t.d).append(',').append(t.e).append(']');
        }
        return s.append(']').toString();
    }

    static String bits(float f) { return Integer.toString(Float.floatToIntBits(f)); }
    static String bits(double d) { return Long.toString(Double.doubleToLongBits(d)); }
    static String vec(bt v) { return "[" + bits(v.a) + "," + bits(v.b) + "," + bits(v.c) + "]"; }

    /** Blocks of a small box, written x, z, y. */
    static String box(fd w, int x0, int y0, int z0, int x1, int y1, int z1) {
        byte[] b = new byte[(x1 - x0 + 1) * (y1 - y0 + 1) * (z1 - z0 + 1)];
        int i = 0;
        for (int x = x0; x <= x1; x++) for (int z = z0; z <= z1; z++) for (int y = y0; y <= y1; y++) b[i++] = (byte) w.a(x, y, z);
        return rle(b);
    }

    // Fuzz builders. The Rust probe draws the same numbers from the same generator.
    static final int[] FILL = {87, 87, 87, 88, 13, 11, 49, 89, 1, 51};

    static void terrain(FuzzProvider p, Random r, int radius) {
        int style = r.nextInt(4);
        int base = 5 + r.nextInt(90);
        int rough = 1 + r.nextInt(12);
        for (int x = -radius; x <= radius; x++) for (int z = -radius; z <= radius; z++) {
            int top = base + r.nextInt(rough);
            if (style == 3 && r.nextInt(3) != 0) top = 1;
            for (int y = 0; y < top; y++) p.set(x, y, z, y == 0 ? 7 : 87);
            if (style == 1 || style == 2) {
                int ceil = Math.min(126, top + 1 + r.nextInt(style == 1 ? 6 : 14));
                for (int y = ceil; y < 128; y++) p.set(x, y, z, y == 127 ? 7 : 87);
            }
            int specks = r.nextInt(3);
            for (int i = 0; i < specks; i++) p.set(x, 1 + r.nextInt(120), z, FILL[r.nextInt(FILL.length)]);
        }
    }

    static final int[] THINGS = {54, 54, 81, 18, 17, 50, 12, 8, 39, 78, 64, 61};

    /** Things that react to a portal being built through them. */
    static void furnish(fd w, Random r) {
        for (int i = 0; i < 120; i++) {
            int x = r.nextInt(24) - 12, z = r.nextInt(24) - 12, y = r.nextInt(118) + 1, id = THINGS[r.nextInt(12)];
            while (y > 1 && w.a(x, y - 1, z) == 0) y--;
            if (w.a(x, y, z) != 0) continue;
            if (id == 81) w.a(x, y - 1, z, 12, 0);
            w.a(x, y, z, id, id == 50 ? 5 : 0);
            if (id == 64) w.a(x, y + 1, z, 64, 8);
            if (id == 54 || id == 61) { lw t = (lw) w.b(x, y, z); t.a(0, new iz(264, 7, 0)); t.a(2, new iz(4, 40, 0)); }
        }
    }

    static void frame(FuzzProvider p, Random r, int x, int y, int z, boolean alongX, int inner, int defects) {
        for (int i = -1; i <= 2; i++) for (int j = -1; j <= 3; j++) {
            boolean edge = i == -1 || i == 2 || j == -1 || j == 3;
            int id = edge ? 49 : inner;
            p.set(x + (alongX ? i : 0), y + j, z + (alongX ? 0 : i), id);
        }
        for (int k = 0; k < defects; k++) {
            int i = r.nextInt(4) - 1, j = r.nextInt(5) - 1;
            int id = new int[] {0, 87, 51, 49, 90}[r.nextInt(5)];
            p.set(x + (alongX ? i : 0), y + j, z + (alongX ? 0 : i), id);
        }
    }

    /** Client that only records dimension switches. Allocated without running its constructor. */
    static class FakeClient extends net.minecraft.client.Minecraft {
        int switches; fd next; boolean real;
        FakeClient() { super(null, null, null, 0, 0, false); }
        public void a(mh c) {}
        public void m() { if (real) super.m(); else switches++; }
        public void a(fd w, String s, gs p) { this.f = next; }
    }

    static class FakeStats extends xi {
        FakeStats() { super(null, null); }
        public boolean a(ny n) { return true; }
    }

    static class FakeSound extends yo {
        StringBuilder log;
        public void a(String n, float v, float p) { log.append(log.length() > 0 ? "," : "").append("[\"").append(n).append("\",").append(bits(v)).append(',').append(bits(p)).append(']'); }
    }

    static class Stop extends RuntimeException {}

    static FakeClient client() throws Exception {
        FakeClient c = (FakeClient) unsafe().allocateInstance(FakeClient.class);
        c.I = (FakeStats) unsafe().allocateInstance(FakeStats.class);
        FakeSound s = (FakeSound) unsafe().allocateInstance(FakeSound.class);
        s.log = new StringBuilder();
        c.B = s;
        return c;
    }

    static dc player(FakeClient c, fd w, int dim) {
        dc p = new dc(c, w, new gr("", ""), dim);
        c.f = w;
        c.h = p;
        return p;
    }

    static sun.misc.Unsafe unsafe() throws Exception { return (sun.misc.Unsafe) field(sun.misc.Unsafe.class, "theUnsafe").get(null); }

    static String run(String[] a) throws Exception {
        String head = "{\"case\":\"" + String.join(" ", a) + "\",";
        switch (a[0]) {
            case "raw": {
                long seed = Long.parseLong(a[2]);
                fd w = world(Integer.parseInt(a[1]), seed);
                cl gen = w.t.b();
                lm c = gen.b(Integer.parseInt(a[3]), Integer.parseInt(a[4]));
                return head + "\"chunk\":" + chunkJson(c) + "}";
            }
            case "pop": {
                fd w = world(-1, Long.parseLong(a[1]));
                w.r.setSeed(Long.parseLong(a[2]));
                for (int i = 3; i + 1 < a.length; i += 2) w.w().b(Integer.parseInt(a[i]), Integer.parseInt(a[i + 1]));
                return head + "\"chunks\":" + chunks(w) + ",\"ticks\":" + ticks(w) + ",\"rand\":" + w.r.nextInt() + "}";
            }
            case "ignite": case "broken": {
                Random r = new Random(Long.parseLong(a[1]));
                FuzzProvider[] pp = new FuzzProvider[1];
                fd w = fuzzWorld(-1, pp);
                FuzzProvider p = pp[0];
                boolean broken = a[0].equals("broken");
                for (int x = -12; x <= 12; x++) for (int z = -12; z <= 12; z++) for (int y = 0; y < 60; y++) p.set(x, y, z, 87);
                for (int x = -6; x <= 6; x++) for (int z = -6; z <= 6; z++) for (int y = 60; y < 70; y++) p.set(x, y, z, 0);
                boolean ax = r.nextBoolean();
                int px = r.nextInt(5) - 2, py = 60 + r.nextInt(3), pz = r.nextInt(5) - 2;
                int defects = r.nextInt(3) == 0 ? 1 + r.nextInt(2) : 0;
                frame(p, r, px, py, pz, ax, broken ? 90 : 0, defects);
                if (r.nextInt(4) == 0) frame(p, r, px + r.nextInt(5) - 2, py, pz + r.nextInt(5) - 2, r.nextBoolean(), broken ? 90 : 0, 0);
                for (int x = -1; x <= 1; x++) for (int z = -1; z <= 1; z++) w.w().b(x, z);
                w.r.setSeed(7);
                int edits = broken ? 1 + r.nextInt(3) : 1;
                for (int k = 0; k < edits; k++) {
                    int i = r.nextInt(4) - 1, j = r.nextInt(5) - 1;
                    if (!broken) { i = r.nextInt(2); j = r.nextInt(3) == 0 ? r.nextInt(3) : 0; }
                    int id = broken ? new int[] {0, 0, 87, 11, 13}[r.nextInt(5)] : 51;
                    w.f(px + (ax ? i : 0), py + j, pz + (ax ? 0 : i), id);
                }
                return head + "\"box\":\"" + box(w, -7, 57, -7, 7, 72, 7) + "\",\"ticks\":" + ticks(w) + "}";
            }
            case "travel": {
                Random r = new Random(Long.parseLong(a[1]));
                FuzzProvider[] pp = new FuzzProvider[1];
                fd w = fuzzWorld(r.nextBoolean() ? -1 : 0, pp);
                FuzzProvider p = pp[0];
                terrain(p, r, 24);
                int portals = r.nextInt(3) == 0 ? 1 + r.nextInt(2) : 0;
                for (int k = 0; k < portals; k++)
                    frame(p, r, r.nextInt(40) - 20, 3 + r.nextInt(100), r.nextInt(40) - 20, r.nextBoolean(), 90, 0);
                for (int x = -2; x <= 1; x++) for (int z = -2; z <= 1; z++) w.w().b(x, z);
                furnish(w, r);
                w.r.setSeed(7);
                sn e = new hl(w);
                double ex = r.nextDouble() * 12 - 6, ey = r.nextInt(128) + r.nextDouble(), ez = r.nextDouble() * 12 - 6;
                e.c(ex, ey, ez, 45f, 30f);
                double y0 = e.aN;
                ur t = new ur();
                Random tr = new Random(r.nextInt());
                field(ur.class, "a").set(t, tr);
                t.a(w, e);
                byte[] meta = new byte[64 * 64 * 128], heights = new byte[64 * 64];
                int n = 0;
                for (int x = -32; x < 32; x++) for (int z = -32; z < 32; z++) {
                    heights[(x + 32) * 64 + z + 32] = (byte) w.d(x, z);
                    for (int y = 0; y < 128; y++) meta[n++] = (byte) w.e(x, y, z);
                }
                TreeMap<Integer, Integer> spilled = new TreeMap<>();
                for (Object o : w.b) if (o instanceof hl) spilled.merge(((hl) o).a.c, ((hl) o).a.a, Integer::sum);
                StringBuilder items = new StringBuilder();
                for (Map.Entry<Integer, Integer> k : spilled.entrySet()) items.append(items.length() > 0 ? "," : "").append("[").append(k.getKey()).append(",").append(k.getValue()).append("]");
                return head + "\"pos\":[" + bits(e.aM) + "," + bits(e.aN - (double) e.bf) + "," + bits(e.aO) + "],\"yaw\":" + bits(e.aS)
                    + ",\"box\":\"" + box(w, -32, 0, -32, 31, 127, 31) + "\",\"meta\":\"" + rle(meta) + "\",\"height\":\"" + rle(heights)
                    + "\",\"items\":[" + items + "],\"ticks\":" + ticks(w) + ",\"rand\":" + tr.nextInt() + ",\"worldrand\":" + w.r.nextInt() + "}";
            }
            case "tables": {
                StringBuilder s = new StringBuilder(head);
                for (int d = -1; d <= 1; d++) {
                    fd w = world(d, 1);
                    s.append("\"brightness").append(d).append("\":[");
                    for (int i = 0; i < 16; i++) s.append(i > 0 ? "," : "").append(bits(w.t.f[i]));
                    s.append("],\"flags").append(d).append("\":[").append(w.t.c).append(',').append(w.t.d).append(',').append(w.t.e).append(',')
                        .append(w.t.f()).append(',').append(w.t.c()).append(',').append(bits(w.t.d())).append(',').append(w.t.g).append("],");
                    FuzzProvider[] pp = new FuzzProvider[1];
                    fd f = fuzzWorld(d, pp);
                    for (int id = 0; id < 256; id++) if (id == 0 || uu.m[id] != null) { pp[0].set(id, 63, 0, id); }
                    s.append("\"spawn").append(d).append("\":[");
                    for (int id = 0; id < 256; id++) s.append(id > 0 ? "," : "").append((id == 0 || uu.m[id] != null) && f.t.a(id, 0) ? 1 : 0);
                    s.append("],");
                }
                return s.append("\"end\":0}").toString();
            }
            case "materials": {
                int[] burn = (int[]) field(yq.class, "a").get(uu.as);
                StringBuilder s = new StringBuilder(head + "\"ids\":[");
                for (int id = 1; id < 256; id++) if (uu.m[id] != null) {
                    uu b = uu.m[id];
                    if (s.charAt(s.length() - 1) != '[') s.append(',');
                    s.append("[").append(id).append(',').append(b.bA.a()).append(',').append(b.bA.c()).append(',').append(b.bA.h() && b.d())
                        .append(',').append(uu.o[id]).append(',').append(burn[id] > 0).append(']');
                }
                return s.append("]}").toString();
            }
            case "sky": {
                int dim = Integer.parseInt(a[1]);
                long time = Long.parseLong(a[2]);
                float partial = Float.parseFloat(a[3]);
                float rain = Float.parseFloat(a[4]), thunder = Float.parseFloat(a[5]);
                fd w = world(dim, 1);
                w.x().a(time);
                for (String n : new String[] {"i", "j"}) field(fd.class, n).setFloat(w, rain);
                for (String n : new String[] {"k", "l"}) field(fd.class, n).setFloat(w, thunder);
                w.n = Integer.parseInt(a[7]);
                float angle = w.b(partial);
                float[] rise = w.t.a(angle, partial);
                // Sky colour of an explicit biome temperature, so that climate noise stays out of the comparison.
                final float temp = Float.parseFloat(a[6]);
                field(xa.class, "b").set(w.t, new hd(dim == -1 ? kd.l : dim == 1 ? kd.m : kd.d, temp, 0.5));
                sn e = new hl(w);
                e.c(0, 0, 0, 0f, 0f);
                StringBuilder s = new StringBuilder(head);
                s.append("\"angle\":").append(bits(angle)).append(",\"sunrise\":");
                if (rise == null) s.append("null"); else s.append('[').append(bits(rise[0])).append(',').append(bits(rise[1])).append(',').append(bits(rise[2])).append(',').append(bits(rise[3])).append(']');
                s.append(",\"fog\":").append(vec(w.d(partial))).append(",\"sky\":").append(vec(w.a(e, partial))).append(",\"cloud\":").append(vec(w.c(partial)));
                s.append(",\"stars\":").append(bits(w.e(partial))).append(",\"dark\":").append(w.a(partial));
                return s.append('}').toString();
            }
            case "effects": {
                Random r = new Random(Long.parseLong(a[1]));
                final StringBuilder events = new StringBuilder(head + "\"events\":[");
                fd w = new fd(new NoSave(), "w", xa.a(0), 1L) {
                    public void a(double x, double y, double z, String n, float v, float p) { events.append("[").append(bits(v)).append(',').append(bits(p)).append("],"); }
                    public void a(String n, double x, double y, double z, double p, double q, double t) {
                        events.append("[").append(bits(x)).append(',').append(bits(y)).append(',').append(bits(z)).append(',').append(bits(p)).append(',').append(bits(q)).append(',').append(bits(t)).append("],");
                    }
                };
                FuzzProvider p = new FuzzProvider(w);
                field(fd.class, "v").set(w, new ok(w, null, p));
                int x = r.nextInt(200) - 100, z = r.nextInt(200) - 100;
                for (int i = -3; i <= 3; i++) for (int j = -3; j <= 3; j++) if (r.nextInt(3) == 0) p.set(x + i, 64, z + j, 90);
                Random t = new Random(r.nextInt());
                for (int i = 0; i < 100; i++) uu.bf.b(w, x, 64, z, t);
                uu.bf.a((xp) w, x, 64, z);
                events.append("0],\"bounds\":[").append(bits((float) uu.bf.bs)).append(',').append(bits((float) uu.bf.bt)).append(',').append(bits((float) uu.bf.bu)).append(',')
                    .append(bits((float) uu.bf.bv)).append(',').append(bits((float) uu.bf.bw)).append(',').append(bits((float) uu.bf.bx)).append("],\"faces\":[");
                for (int side = 0; side < 6; side++) events.append(side > 0 ? "," : "").append(uu.bf.b((xp) w, x, 64, z, side));
                return events.append("]}").toString();
            }
            case "bed": {
                Random r = new Random(Long.parseLong(a[1]));
                FuzzProvider[] pp = new FuzzProvider[1];
                final double[] boom = new double[5];
                fd w = new fd(new NoSave(), "w", xa.a(-1), 1L) {
                    public qx a(sn s, double x, double y, double z, float p, boolean f) {
                        boom[0] = x; boom[1] = y; boom[2] = z; boom[3] = p; boom[4] = f ? 1 : 0; return null;
                    }
                };
                pp[0] = new FuzzProvider(w);
                field(fd.class, "v").set(w, new ok(w, null, pp[0]));
                for (int x = -8; x <= 8; x++) for (int z = -8; z <= 8; z++) pp[0].set(x, 63, z, 87);
                for (int x = -1; x <= 1; x++) for (int z = -1; z <= 1; z++) w.w().b(x, z);
                int dir = r.nextInt(4), x = r.nextInt(7) - 3, z = r.nextInt(7) - 3;
                int hx = x + ve.a[dir][0], hz = z + ve.a[dir][1];
                w.a(x, 64, z, 26, dir);
                w.a(hx, 64, hz, 26, dir | 8);
                boolean head2 = r.nextBoolean();
                ((ve) uu.m[26]).a(w, head2 ? hx : x, 64, head2 ? hz : z, (gs) null);
                return head + "\"boom\":[" + bits(boom[0]) + "," + bits(boom[1]) + "," + bits(boom[2]) + "," + bits(boom[3]) + "," + bits(boom[4])
                    + "],\"head\":" + w.a(hx, 64, hz) + "}";
            }
            case "timer": {
                Random r = new Random(Long.parseLong(a[1]));
                FakeClient c = client();
                dc p = player(c, fuzzWorld(0, new FuzzProvider[1]), 0);
                ((Random) field(sn.class, "bs").get(p)).setSeed(r.nextInt());
                // Everything after the portal part of the tick is cut off here.
                p.a = new uo() { public void a(gs q) { throw new Stop(); } };
                StringBuilder s = new StringBuilder(head + "\"steps\":[");
                int left = 0;
                boolean inside = false;
                for (int t = 0; t < 600; t++) {
                    if (left-- == 0) { left = r.nextInt(120); inside = r.nextInt(3) != 0; }
                    if (inside) p.S();
                    int before = c.switches;
                    try { p.o(); throw new IllegalStateException("tick ran on"); } catch (Stop e) {}
                    s.append(t > 0 ? "," : "").append('[').append(bits(p.B)).append(',').append(bits(p.C)).append(',').append(p.z).append(',').append(c.switches - before).append(']');
                }
                return s.append("],\"sounds\":[").append(((FakeSound) c.B).log).append("]}").toString();
            }
            case "switch": {
                Random r = new Random(Long.parseLong(a[1]));
                int from = r.nextInt(3) - 1;
                double ex = r.nextDouble() * 400 - 200, ey = r.nextInt(110) + r.nextDouble(), ez = r.nextDouble() * 400 - 200;
                FuzzProvider[] pp = new FuzzProvider[1];
                FakeClient c = client();
                c.real = true;
                c.next = fuzzWorld(from == -1 ? 0 : -1, pp);
                double k = from == -1 ? 8 : 0.125;
                int cx = in.b(ex * k), cz = in.b(ez * k);
                int n = 2 + r.nextInt(4);
                for (int i = 0; i < n; i++) {
                    int x = cx + r.nextInt(9) - 4, y = 2 + r.nextInt(120), z = cz + r.nextInt(9) - 4;
                    frame(pp[0], r, x, y, z, r.nextBoolean(), 90, 0);
                }
                dc p = player(c, fuzzWorld(from, new FuzzProvider[1]), from);
                p.c(ex, ey, ez, 45f, 30f);
                p.m = from;
                c.m();
                return head + "\"dim\":" + p.m + ",\"pos\":[" + bits(p.aM) + "," + bits(p.aN - (double) p.bf) + "," + bits(p.aO) + "]}";
            }
            case "needle": {
                Random r = new Random(Long.parseLong(a[1]));
                FakeClient c = client();
                fd w = fuzzWorld(0, new FuzzProvider[1]);
                dc p = player(c, w, 0);
                ku clock = new ku(c);
                av compass = new av(c);
                StringBuilder s = new StringBuilder(head + "\"steps\":[");
                for (int t = 0; t < 200; t++) {
                    if (t % 40 == 0) {
                        w.x().a((long) r.nextInt(48000));
                        w.x().a(r.nextInt(200) - 100, 64, r.nextInt(200) - 100);
                        p.c(r.nextDouble() * 400 - 200, 64, r.nextDouble() * 400 - 200, r.nextFloat() * 1440 - 720, 0f);
                    }
                    clock.a();
                    compass.a();
                    s.append(t > 0 ? "," : "").append('[').append(bits(field(ku.class, "j").getDouble(clock))).append(',').append(bits(field(av.class, "i").getDouble(compass))).append(']');
                }
                return s.append("]}").toString();
            }
            default: throw new IllegalArgumentException(a[0]);
        }
    }

    public static void main(String[] args) throws Exception {
        PrintStream out = new PrintStream(new FileOutputStream(FileDescriptor.out), false, "UTF-8");
        System.setOut(System.err);
        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = br.readLine()) != null;) {
            line = line.trim();
            if (line.isEmpty()) continue;
            String res;
            try { res = run(line.split("\\s+")); }
            catch (Throwable t) { t.printStackTrace(); res = "{\"case\":\"" + line + "\",\"error\":\"" + t + "\"}"; }
            out.println(res);
            out.flush();
        }
    }
}
