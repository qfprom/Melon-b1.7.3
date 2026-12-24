import java.io.*;
import java.util.*;

/**
 * Replays block scripts in a real Beta world and prints what changed after every tick.
 *
 * Input, one command per line (all numbers decimal):
 *   case NAME              start a new empty world (world random seed 0)
 *   seed N                 reseed the world random
 *   box X0 Y0 Z0 X1 Y1 Z1  inclusive region to report
 *   init X Y Z ID META     store a block with no callbacks
 *   raw X Y Z ID META      store with placed/removed callbacks, no neighbour updates
 *   set X Y Z ID META      store with callbacks and neighbour updates
 *   place X Y Z ID FACE YAW  what a player placing the block does
 *   use X Y Z              right click
 *   hit X Y Z              left click
 *   btick X Y Z            run the block's tick now
 *   ent N KIND X Y Z       put test entity N (item, mob, cart); KIND "none" removes it
 *   touch X Y Z N          entity N is inside the block
 *   tick N                 run N world ticks
 *   power                  report the power queries for the whole box
 *   nether                 use the Nether's rules (lava flows further)
 *   boxes                  report the collision box and the bounds of every cell a piston is moving something through
 *   flow                   report the fluid flow vector for the whole box
 */
@SuppressWarnings({"unchecked", "rawtypes", "deprecation"})
public class CircuitOracle {
    static OWorld w;
    static String name;
    static int[] box = new int[6];
    static int[] last;
    static int tick;
    static StringBuilder log = new StringBuilder();
    static Map<Integer, sn> ents = new TreeMap<>();
    static PrintStream out;

    static void event(String s) {
        if (log.length() > 0) log.append(',');
        log.append('"').append(s).append('"');
    }
    static String hex(double v) { return Long.toHexString(Double.doubleToRawLongBits(v)); }
    static String hex(float v) { return Integer.toHexString(Float.floatToRawIntBits(v)); }

    /** Same generator as java.util.Random, with state that can be copied. */
    static class SRand extends Random {
        long s;
        SRand(long seed) { super(0); setSeed(seed); }
        public void setSeed(long seed) { s = (seed ^ 0x5DEECE66DL) & ((1L << 48) - 1); }
        protected int next(int bits) {
            s = (s * 0x5DEECE66DL + 0xBL) & ((1L << 48) - 1);
            return (int) (s >>> (48 - bits));
        }
        String mark() { SRand c = new SRand(0); c.s = s; return Long.toHexString(c.nextLong()); }
    }

    static class Save implements wt {
        public ei c() { return new ei(0L, "t"); }
        public void b() {}
        public bf a(xa p) { return null; }
        public void a(ei i, List l) {}
        public void a(ei i) {}
        public File a(String s) { return null; }
    }

    static class Chunks implements cl {
        final fd world;
        final Map<Long, lm> map = new HashMap<>();
        Chunks(fd world) { this.world = world; }
        public boolean a(int x, int z) { return x >= -4 && x < 8 && z >= -4 && z < 8; }
        public lm b(int x, int z) {
            long k = ((long) x << 32) ^ (z & 0xffffffffL);
            lm c = map.get(k);
            if (c == null) { c = new lm(world, new byte[32768], x, z); c.c = true; map.put(k, c); }
            return c;
        }
        public lm c(int x, int z) { return b(x, z); }
        public void a(cl c, int x, int z) {}
        public boolean a(boolean b, yb y) { return true; }
        public boolean a() { return false; }
        public boolean b() { return false; }
        public String c() { return "oracle"; }
    }

    static class OWorld extends fd {
        OWorld() { super(new Save(), "t", 0L, null); }
        protected cl b() { return new Chunks(this); }
        // light has no effect on fluids or circuits
        public void a(eb kind, int a, int b, int c, int d, int e, int f, boolean g) {}
        public boolean b(sn e) {
            if (e instanceof hl) {
                hl i = (hl) e;
                event("item " + i.a.c + " " + i.a.a + " " + i.a.i() + " " + hex(e.aM) + " " + hex(e.aN) + " " + hex(e.aO));
            } else if (e instanceof qw) event("tnt " + ((qw) e).a + " " + hex(e.aM) + " " + hex(e.aN) + " " + hex(e.aO));
            else event("entity " + e.getClass().getName());
            add(e);
            return true;
        }
        void add(sn e) { super.b(e); }
        void drop(sn e) { b.remove(e); this.c(e.bG, e.bI).b(e); }
        public void d(int x, int y, int z, int a, int b) {
            event("act " + x + " " + y + " " + z + " " + a + " " + b);
            super.d(x, y, z, a, b);
        }
        void step() {
            // same order as Minecraft's own tick: entities and tile entities, then time, then block ticks
            tiles();
            x().a(x().f() + 1L);
            a(false);
        }
        void tiles() {
            List<sn> keep = new ArrayList<>(b);
            b.clear();
            g();
            b.addAll(keep);
        }
    }

    static class Listener implements pm {
        public void a(int x, int y, int z) {}
        public void b(int a, int b, int c, int d, int e, int f) {}
        public void a(String s, double x, double y, double z, float v, float p) {
            event("snd " + s + " " + hex(x) + " " + hex(y) + " " + hex(z) + " " + hex(v) + " " + hex(p));
        }
        public void a(String s, double x, double y, double z, double a, double b, double c) {}
        public void a(sn e) {}
        public void b(sn e) {}
        public void e() {}
        public void a(String s, int x, int y, int z) {}
        public void a(int x, int y, int z, ow t) {}
        public void a(gs p, int k, int x, int y, int z, int d) { event("aux " + k + " " + x + " " + y + " " + z + " " + d); }
    }

    /** Test entities do not tick, so all that moves them is a piston. */
    static sn spawnTest(String kind, double x, double y, double z) {
        sn e = kind.equals("item") ? new hl(w, x, y, z, new iz(1, 1, 0)) : kind.equals("mob") ? new wh(w) : new yl(w);
        e.e(x, y, z);
        return e;
    }

    static void fresh() throws Exception {
        w = new OWorld();
        w.a(new Listener());
        w.r = new SRand(0);
        ents.clear();
        log.setLength(0);
        tick = 0;
        last = null;
        java.lang.reflect.Field f = db.class.getDeclaredField("b");
        f.setAccessible(true);
        ((List) f.get(null)).clear();
        f = sm.class.getDeclaredField("b");
        f.setAccessible(true);
        f.set(uu.m[55], new HashSet());
        f = jq.class.getDeclaredField("b");
        f.setAccessible(true);
        f.setBoolean(uu.m[29], false);
        f.setBoolean(uu.m[33], false);
    }

    static int cells() { return (box[3] - box[0] + 1) * (box[4] - box[1] + 1) * (box[5] - box[2] + 1); }

    static int[] scan() {
        int[] r = new int[cells()];
        int i = 0;
        for (int x = box[0]; x <= box[3]; x++) for (int y = box[1]; y <= box[4]; y++) for (int z = box[2]; z <= box[5]; z++)
            r[i++] = w.a(x, y, z) << 4 | w.e(x, y, z);
        return r;
    }

    static void report() {
        int[] now = scan();
        StringBuilder s = new StringBuilder("{\"c\":\"" + name + "\",\"t\":" + tick + ",\"d\":[");
        int i = 0;
        boolean first = true;
        for (int x = box[0]; x <= box[3]; x++) for (int y = box[1]; y <= box[4]; y++) for (int z = box[2]; z <= box[5]; z++, i++) {
            if (last == null ? now[i] == 0 : now[i] == last[i]) continue;
            if (!first) s.append(',');
            first = false;
            s.append('[').append(x).append(',').append(y).append(',').append(z).append(',').append(now[i] >> 4).append(',').append(now[i] & 15).append(']');
        }
        last = now;
        s.append("],\"r\":\"").append(((SRand) w.r).mark()).append("\",\"e\":[").append(log).append("],\"p\":[");
        first = true;
        for (Map.Entry<Integer, sn> e : ents.entrySet()) {
            if (!first) s.append(',');
            first = false;
            sn n = e.getValue();
            s.append("\"" + e.getKey() + " " + hex(n.aM) + " " + hex(n.aN) + " " + hex(n.aO) + "\"");
        }
        out.println(s.append("]}"));
        log.setLength(0);
    }

    static void power() {
        StringBuilder s = new StringBuilder("{\"c\":\"" + name + "\",\"t\":" + tick + ",\"power\":\"");
        for (int x = box[0]; x <= box[3]; x++) for (int y = box[1]; y <= box[4]; y++) for (int z = box[2]; z <= box[5]; z++) {
            int m = 0;
            for (int side = 0; side < 6; side++) {
                if (w.j(x, y, z, side)) m |= 1 << side;
                if (w.k(x, y, z, side)) m |= 1 << 6 + side;
                uu b = uu.m[w.a(x, y, z)];
                if (b != null && b.c((xp) w, x, y, z, side)) m |= 1 << 14 + side;
            }
            if (w.r(x, y, z)) m |= 1 << 12;
            if (w.s(x, y, z)) m |= 1 << 13;
            s.append(Integer.toHexString(m)).append(' ');
        }
        out.println(s.append("\"}"));
    }

    static void boxes() {
        StringBuilder s = new StringBuilder("{\"c\":\"" + name + "\",\"t\":" + tick + ",\"boxes\":\"");
        for (int x = box[0]; x <= box[3]; x++) for (int y = box[1]; y <= box[4]; y++) for (int z = box[2]; z <= box[5]; z++) {
            if (w.a(x, y, z) != 36) continue;
            eq b = uu.m[36].e(w, x, y, z);
            if (b == null) s.append("none ");
            else for (double v : new double[] {b.a, b.b, b.c, b.d, b.e, b.f}) s.append(hex(v)).append(' ');
            ow t = w.b(x, y, z);
            if (!(t instanceof uk) || ((uk) t).a() == 0 || ((uk) t).a() == 36) continue;
            // Asking for bounds writes them into the inner block's shared fields, where later collision
            // boxes would read them. Put them back, so that looking changes nothing.
            uu m = uu.m[36], in = uu.m[((uk) t).a()];
            double[] old = {in.bs, in.bt, in.bu, in.bv, in.bw, in.bx};
            m.a((xp) w, x, y, z);
            in.a((float) old[0], (float) old[1], (float) old[2], (float) old[3], (float) old[4], (float) old[5]);
            // compared as floats: Beta keeps some sums in doubles that no reader needs exactly
            for (double v : new double[] {m.bs, m.bt, m.bu, m.bv, m.bw, m.bx}) s.append(hex((float) v)).append(' ');
        }
        out.println(s.append("\"}"));
    }

    static void flow() {
        StringBuilder s = new StringBuilder("{\"c\":\"" + name + "\",\"t\":" + tick + ",\"flow\":\"");
        for (int x = box[0]; x <= box[3]; x++) for (int y = box[1]; y <= box[4]; y++) for (int z = box[2]; z <= box[5]; z++) {
            uu b = uu.m[w.a(x, y, z)];
            if (!(b instanceof rp)) continue;
            bt v = bt.a(0.0D, 0.0D, 0.0D);
            b.a(w, x, y, z, (sn) null, v);
            s.append(hex(v.a)).append(' ').append(hex(v.b)).append(' ').append(hex(v.c)).append(' ')
             .append(hex(rp.a((xp) w, x, y, z, b.bA))).append(' ');
            bt.b();
        }
        out.println(s.append("\"}"));
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16), false);
        uu.m[1].getClass();
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        boolean crashed = false;
        for (String line; (line = in.readLine()) != null; ) {
            String[] p = line.trim().split(" ");
            if (p[0].equals("case")) crashed = false;
            if (p[0].isEmpty() || crashed) continue;
            try {
                run(p);
            } catch (NullPointerException | StackOverflowError | ArrayIndexOutOfBoundsException e) {
                // the real game would have crashed here: say so and skip the rest of the case
                crashed = true;
                out.println("{\"c\":\"" + name + "\",\"t\":" + tick + ",\"crash\":\"" + why(e) + "\"}");
            }
        }
        out.flush();
    }

    static String why(Throwable e) {
        StackTraceElement[] t = e.getStackTrace();
        String s = e.getClass().getSimpleName();
        for (int i = 0; i < 3 && i < t.length; i++) s += " < " + t[i].getClassName() + "." + t[i].getMethodName();
        return s;
    }

    static void run(String[] p) throws Exception {
        int[] a = new int[p.length];
        for (int i = 1; i < p.length; i++) try { a[i] = Integer.parseInt(p[i]); } catch (NumberFormatException e) { }
        uu b = p.length > 3 && !p[0].equals("ent") && !p[0].equals("box") && w != null ? uu.m[w.a(a[1], a[2], a[3])] : null;
        switch (p[0]) {
            case "case": fresh(); name = p[1]; break;
            case "seed": w.r = new SRand(Long.parseLong(p[1])); break;
            case "nether": w.t.d = true; break;
            case "box": for (int i = 0; i < 6; i++) box[i] = a[i + 1]; break;
            case "init": {
                lm c = w.c(a[1] >> 4, a[3] >> 4);
                c.b[(a[1] & 15) << 11 | (a[3] & 15) << 7 | a[2]] = (byte) a[4];
                c.e.a(a[1] & 15, a[2], a[3] & 15, a[5]);
                break;
            }
            case "raw": w.a(a[1], a[2], a[3], a[4], a[5]); break;
            case "set": w.b(a[1], a[2], a[3], a[4], a[5]); break;
            case "place":
                if (w.a(a[4], a[1], a[2], a[3], true, a[5]) && w.f(a[1], a[2], a[3], a[4])) {
                    ls m = (ls) spawnTest("mob", a[1] + 0.5D, a[2], a[3] + 0.5D);
                    m.aS = a[6];
                    uu.m[a[4]].e(w, a[1], a[2], a[3], a[5]);
                    if (uu.m[a[4]] instanceof jq) w.d(a[1], a[2], a[3], a[5]);
                    else uu.m[a[4]].a(w, a[1], a[2], a[3], m);
                }
                break;
            // these two need a real player: dispensers and chests open their window, TNT looks at the held item
            case "use": if (b != null && !(b instanceof xq) && !(b instanceof e)) b.a(w, a[1], a[2], a[3], (gs) null); break;
            case "hit": if (b != null && !(b instanceof ah)) b.b(w, a[1], a[2], a[3], (gs) null); break;
            case "btick": if (b != null) b.a(w, a[1], a[2], a[3], w.r); break;
            case "ent": {
                sn old = ents.remove(a[1]);
                if (old != null) w.drop(old);
                if (p[2].equals("none")) break;
                double x = Double.parseDouble(p[3]), y = Double.parseDouble(p[4]), z = Double.parseDouble(p[5]);
                sn e = spawnTest(p[2], x, y, z);
                ents.put(a[1], e);
                w.add(e);
                break;
            }
            case "touch": if (b != null && ents.get(a[4]) != null) b.a(w, a[1], a[2], a[3], ents.get(a[4])); break;
            case "tick": for (int i = 0; i < a[1]; i++) { report(); w.step(); tick++; } report(); break;
            case "power": power(); break;
            case "flow": flow(); break;
            case "boxes": boxes(); break;
            default: throw new IllegalArgumentException(p[0]);
        }
    }
}
