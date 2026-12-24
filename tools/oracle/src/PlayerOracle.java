import java.io.*;
import java.lang.reflect.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicLong;
import net.minecraft.client.Minecraft;

/**
 * Oracle for the entity base, living entities and the player: steps the real EntityPlayerSP, a plain
 * EntityLiving and the real survival PlayerController in a small synthetic world and prints every field as raw
 * bits. Must be started through DetLoader. The script format is documented in tools/player_cases.py; the Rust
 * side is crates/core/examples/player_probe.rs.
 */
public class PlayerOracle {
    static PrintStream out;
    static World world;
    static Mc mc;
    static List<sn> known = new ArrayList<>();
    static List<String> events = new ArrayList<>();
    static List<int[]> dirty = new ArrayList<>();
    static boolean quiet;

    public static void main(String[] a) throws Exception {
        out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16), false, "UTF-8");
        System.setOut(System.err);
        Object warm = uu.m; warm = gm.c; warm = ep.f;
        world = new World();
        world.v = world.land;
        for (lm c : world.land.chunks.values()) c.c();
        world.u.clear();
        world.a(new Ears());
        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = br.readLine()) != null) {
            line = line.trim();
            if (line.isEmpty()) continue;
            try { run(line.split("\\s+"), line); }
            catch (Throwable t) { t.printStackTrace(); out.println("ERROR " + line + " " + t); }
        }
        out.flush();
    }

    static int i(String s) { return Integer.parseInt(s); }
    static double d(String s) { return Double.parseDouble(s); }

    static void run(String[] p, String line) throws Exception {
        switch (p[0]) {
            // case <name> <seed> <difficulty>
            case "case" -> {
                out.println(line);
                for (Object o : new ArrayList<Object>(world.b)) drop((sn) o);
                world.b.clear(); world.d.clear(); known.clear();
                for (int[] c : dirty) world.land.put(c[0], c[1], c[2], c[1] < 60 ? 1 : 0, 0);
                dirty.clear();
                long s = Long.parseLong(p[2]);
                Det.reset(s);
                world.r = new Random(s + 1);
                world.q = i(p[3]); world.f = 0; quiet = false;
                mc = Mc.make();
                mc.f = world;
                events.clear();
            }
            // fill x0 y0 z0 x1 y1 z1 id meta
            case "fill" -> { for (int x = i(p[1]); x <= i(p[4]); x++) for (int y = i(p[2]); y <= i(p[5]); y++) for (int z = i(p[3]); z <= i(p[6]); z++) put(x, y, z, i(p[7]), i(p[8])); }
            // blocks x,y,z,id,meta ...
            case "blocks" -> { for (int k = 1; k < p.length; k++) { String[] b = p[k].split(","); put(i(b[0]), i(b[1]), i(b[2]), i(b[3]), i(b[4])); } }
            case "dark" -> world.f = i(p[1]);
            case "player" -> {
                Me e = new Me(mc, world, p.length > 5 ? p[5] : "Tester");
                e.a = new lr(new kv());
                mc.h = e; mc.i = e; mc.c = new os(mc);
                e.c(d(p[1]), d(p[2]), d(p[3]), (float) d(p[4]), 0f);
                world.b(e); known.add(e);
            }
            case "mob" -> { Dummy e = new Dummy(world); e.c(d(p[1]), d(p[2]), d(p[3]), (float) d(p[4]), 0f); world.b(e); known.add(e); }
            // set <entity> key=value ...
            case "set" -> { for (int k = 2; k < p.length; k++) option(known.get(i(p[1])), p[k]); }
            // slot <slot> <id> <count> <damage>; slots 100 and up are armour
            case "slot" -> { iz s = i(p[2]) == 0 ? null : new iz(i(p[2]), i(p[3]), i(p[4])); if (i(p[1]) >= 100) mc.h.c.b[i(p[1]) - 100] = s; else mc.h.c.a[i(p[1])] = s; }
            case "select" -> mc.h.c.c = i(p[1]);
            // keys <subset of fblrjs>
            case "keys" -> { String k = p.length > 1 ? p[1] : ""; int[] codes = {17, 31, 30, 32, 57, 42}; for (int n = 0; n < 6; n++) mc.h.a(codes[n], k.indexOf("fblrjs".charAt(n)) >= 0); }
            case "turn" -> mc.h.d((float) d(p[1]), (float) d(p[2]));
            case "tick" -> { for (int n = 0; n < i(p[1]); n++) tick(); }
            // live <ticks>: the same, but only while the player is in the world
            case "live" -> { for (int n = 0; n < i(p[1]) && world.b.contains(mc.h); n++) tick(); }
            case "quiet" -> quiet = p[1].equals("1");
            // hit <entity> <none|mob|monster|arrow|arrowof|player> x z damage
            case "hit" -> { sn by = attacker(p[2], d(p[3]), d(p[4])); boolean r = known.get(i(p[1])).a(by, i(p[5])); out.println("hit " + r); dump(); }
            case "attack" -> { sn e = known.get(i(p[1])); if (!world.b.contains(e)) return; mc.h.d(e); out.println("attack"); dump(); }
            case "mount" -> { mc.h.i(p[1].equals("-1") ? null : known.get(i(p[1]))); dump(); }
            case "strength" -> {
                StringBuilder s = new StringBuilder("strength");
                for (uu b : uu.m) if (b != null) s.append(' ').append(hx(b.a(mc.h))).append(mc.h.b(b) ? "+" : "-");
                out.println(s);
            }
            // dig x y z face ticks: click once, then hold the button
            case "dig" -> {
                int x = i(p[1]), y = i(p[2]), z = i(p[3]), f = i(p[4]);
                mc.c.a(x, y, z, f);
                int n = 0;
                while (n < i(p[5]) && world.a(x, y, z) != 0) { mc.c.c(); mc.c.c(x, y, z, f); n++; if (!quiet) out.println("dug " + hx((Float) priv(mc.c, os.class, "f"))); }
                for (Object o : new ArrayList<Object>(world.b)) if (o instanceof hl) { world.b.remove(o); drop((sn) o); }
                Det.reset(5); world.r = new Random(6);
                events.clear();
                out.println("broke " + n + " " + world.a(x, y, z)); dump();
            }
            // rest: the tick after letting go, or the pause between blocks
            case "release" -> mc.c.a();
            case "bed" -> { boolean r = uu.m[26].a(world, i(p[1]), i(p[2]), i(p[3]), mc.h); out.println("bed " + r); block(i(p[1]), i(p[2]), i(p[3])); dump(); }
            case "block" -> block(i(p[1]), i(p[2]), i(p[3]));
            case "slept" -> { boolean r = true; for (Object o : world.d) r &= ((gs) o).O(); out.println("slept " + r); }
            case "wakeall" -> { world.z(); dump(); }
            case "beside" -> { br b = ve.f(world, i(p[1]), i(p[2]), i(p[3]), i(p[4])); out.println("beside " + (b == null ? "none" : b.a + " " + b.b + " " + b.c)); }
            case "throw" -> { mc.h.D(); dump(); }
            case "heal" -> { ((ls) known.get(i(p[1]))).c(i(p[2])); dump(); }
            case "aim" -> aim((float) d(p[1]));
            case "inventory" -> inventory();
            case "stats" -> { if (!world.b.contains(mc.h)) return; StringBuilder s = new StringBuilder("stats"); for (vr v : Me.WATCHED) s.append(' ').append(((Me) mc.h).stats.getOrDefault(v, 0)); out.println(s); }
            case "math" -> math(i(p[1]), Long.parseLong(p[2]));
            default -> throw new IllegalArgumentException(p[0]);
        }
    }

    static void put(int x, int y, int z, int id, int meta) { world.land.put(x, y, z, id, meta); dirty.add(new int[]{x, y, z}); }
    static void drop(sn e) { if (e.bF && world.land.a(e.bG, e.bI)) world.land.b(e.bG, e.bI).a(e, e.bH); }
    static void block(int x, int y, int z) { out.println("block " + world.a(x, y, z) + " " + world.e(x, y, z)); }

    static void tick() throws Exception {
        List<Object> before = new ArrayList<Object>(world.b);
        world.g();
        for (Object o : before) if (!world.b.contains(o)) out.println("gone " + known.indexOf(o));
        dump();
    }

    static sn attacker(String kind, double x, double z) {
        sn e = switch (kind) {
            case "none" -> null;
            case "monster" -> new uz(world);
            case "mob" -> new Dummy(world);
            case "arrow" -> new sl(world);
            case "arrowof" -> { sl a = new sl(world); a.c = new Dummy(world); yield a; }
            case "player" -> { Me m = new Me(mc, world, "Other"); yield m; }
            default -> throw new IllegalArgumentException(kind);
        };
        if (e != null) e.c(x, 60, z, 0f, 0f);
        return e;
    }

    static void option(sn e, String kv) throws Exception {
        String k = kv.substring(0, kv.indexOf('=')), v = kv.substring(kv.indexOf('=') + 1);
        switch (k) {
            case "health" -> ((ls) e).Y = i(v);
            case "fire" -> e.bv = i(v);
            case "air" -> e.bz = i(v);
            case "fall" -> e.bk = (float) d(v);
            case "ground" -> e.aX = v.equals("1");
            case "mx" -> e.aP = d(v);
            case "my" -> e.aQ = d(v);
            case "mz" -> e.aR = d(v);
            case "yaw" -> e.aS = (float) d(v);
            case "pitch" -> e.aT = (float) d(v);
            case "resist" -> e.by = i(v);
            case "immune" -> e.bC = v.equals("1");
            case "slides" -> e.bd = v.equals("1");
            case "ticks" -> e.bt = i(v);
            case "dimension" -> ((gs) e).m = i(v);
            case "seed" -> e.bs = new Random(Long.parseLong(v));
            default -> throw new IllegalArgumentException(k);
        }
    }

    static void flush() { if (!quiet) for (String s : events) out.println(s); events.clear(); }

    static void dump() throws Exception {
        for (Object o : world.b) if (!known.contains(o)) {
            known.add((sn) o);
            if (o instanceof hl t) { StringBuilder s = new StringBuilder("item ").append(t.a.c).append(' ').append(t.a.a).append(' ').append(t.a.i()).append(' ').append(t.c);
                doubles(s, t.aM, t.aN, t.aO, t.aP, t.aQ, t.aR); floats(s, t.aS, t.d); out.println(s); }
        }
        for (Object o : new ArrayList<Object>(world.b)) if (o instanceof hl) { world.b.remove(o); drop((sn) o); }
        flush();
        if (quiet) return;
        for (int k = 0; k < known.size(); k++) {
            if (!(known.get(k) instanceof ls e) || !world.b.contains(e)) continue;
            StringBuilder s = new StringBuilder("e ").append(k).append(" at");
            doubles(s, e.aM, e.aN, e.aO); s.append(" motion"); doubles(s, e.aP, e.aQ, e.aR);
            s.append(" view"); floats(s, e.aS, e.aT, e.aU, e.aV);
            s.append(" box"); doubles(s, e.aW.a, e.aW.b, e.aW.c, e.aW.d, e.aW.e, e.aW.f);
            s.append(" size"); floats(s, e.bg, e.bh, e.bf, e.bo);
            s.append(" touch"); bits(s, e.aX, e.aY, e.aZ, e.bc, e.bx);
            s.append(" fall"); floats(s, e.bk, e.bj); s.append(' ').append(priv(e, sn.class, "b"));
            s.append(" fire ").append(e.bv).append(" air ").append(e.bz).append(" resist ").append(e.by).append(" flags ").append(e.bD.a(0));
            s.append(" health ").append(e.Y).append(' ').append(e.Z).append(' ').append(e.au).append(" hurt ").append(e.aa).append(' ').append(e.ab); floats(s, e.ac);
            s.append(" dying ").append(e.ad).append(' ').append(e.ae).append(" idle ").append(e.av).append(' ').append(priv(e, ls.class, "a"));
            s.append(" wish"); floats(s, e.aw, e.ax, e.ay); bits(s, e.az);
            s.append(" limbs"); floats(s, e.ak, e.al, e.am, e.H, e.I, e.J, e.K, e.W, e.X, e.af, e.ag);
            s.append(" look ").append(e.Z() == null ? -1 : known.indexOf(e.Z())).append(' ').append(e.aC);
            s.append(" ride ").append(e.aH == null ? -1 : known.indexOf(e.aH)); 
            if (e instanceof Me g) {
                s.append(" bob"); floats(s, g.h, g.i);
                s.append(" swing ").append(g.k).append(" sleep ").append(g.u ? 1 : 0).append(' ').append(priv(g, gs.class, "a"));
                floats(s, g.w, g.y);
                br b = g.v; s.append(" bed ").append(b == null ? "-" : b.a + "," + b.b + "," + b.c);
                b = g.Q(); s.append(" spawn ").append(b == null ? "-" : b.a + "," + b.b + "," + b.c);
                s.append(" portal"); floats(s, g.B, g.C); s.append(' ').append(g.z).append(" armour ").append(priv(g, gs.class, "bO")).append(' ').append(g.c.f());
                s.append(" cape"); doubles(s, g.o, g.p, g.q, g.r, g.s, g.t);
            }
            s.append(" rng ").append(rng(e.bs));
            out.println(s);
        }
    }

    static void inventory() {
        StringBuilder s = new StringBuilder("inventory");
        for (iz[] row : new iz[][]{mc.h.c.a, mc.h.c.b}) for (iz t : row) s.append(' ').append(t == null ? "-" : t.c + "," + t.a + "," + t.i());
        out.println(s);
    }

    static void aim(float partial) throws Exception {
        px view = (px) Mc.blank(px.class);
        Field f = px.class.getDeclaredField("j"); f.setAccessible(true); f.set(view, mc);
        mc.t = view;
        view.a(partial);
        vf y = mc.y;
        if (y == null) out.println("aim none");
        else if (y.a == jg.b) out.println("aim entity " + known.indexOf(y.g));
        else { StringBuilder s = new StringBuilder("aim block ").append(y.b).append(' ').append(y.c).append(' ').append(y.d).append(' ').append(y.e); doubles(s, y.f.a, y.f.b, y.f.c); out.println(s); }
    }

    static void math(int n, long seed) {
        Random r = new Random(seed);
        for (int k = 0; k < n; k++) {
            float f = (r.nextFloat() - 0.5f) * 5000f;
            double x = (r.nextDouble() - 0.5) * Math.pow(10, r.nextInt(8) - 3), y = (r.nextDouble() - 0.5) * Math.pow(10, r.nextInt(8) - 3);
            StringBuilder s = new StringBuilder("math");
            floats(s, in.a(f), in.b(f), in.a(Math.abs(x)), in.c((float) Math.abs(x)));
            doubles(s, Math.atan2(y, x), Math.atan(x), in.a(x, y));
            s.append(' ').append(in.b(x)).append(' ').append(in.d((float) x));
            out.println(s);
        }
    }

    static Object priv(Object o, Class<?> c, String n) throws Exception { Field f = c.getDeclaredField(n); f.setAccessible(true); return f.get(o); }
    static void doubles(StringBuilder s, double... v) { for (double x : v) s.append(' ').append(Long.toHexString(Double.doubleToLongBits(x))); }
    static void floats(StringBuilder s, float... v) { for (float x : v) s.append(' ').append(hx(x)); }
    static void bits(StringBuilder s, boolean... v) { s.append(' '); for (boolean b : v) s.append(b ? 1 : 0); }
    static String hx(float v) { return Integer.toHexString(Float.floatToIntBits(v)); }
    static String rng(Random r) throws Exception { return Long.toHexString(((AtomicLong) priv(r, Random.class, "seed")).get()); }

    /** The local player with its statistics kept in a map. */
    static class Me extends dc {
        static final vr[] WATCHED = {jl.k, jl.l, jl.m, jl.n, jl.o, jl.p, jl.q, jl.r, jl.s, jl.t, jl.u, jl.v, jl.w, jl.x, jl.y, jl.z, jl.A, ep.q, ep.s};
        Map<vr, Integer> stats = new HashMap<>();
        Me(Minecraft mc, fd w, String name) { super(mc, w, new gr(name, ""), 0); }
        public void a(vr v, int n) { if (stats != null && v != null) stats.merge(v, n, Integer::sum); }
        public void b(String key) { events.add("chat " + key); }
    }

    /** Nothing but the rules every living entity has. */
    static class Dummy extends ls { Dummy(fd w) { super(w); } }

    /** Just enough of the client for the local player and the digging controller. Never started. */
    static class Mc extends Minecraft {
        Mc() { super(null, null, null, 1, 1, false); }
        public void a(mh x) { }
        public void m() { events.add("travel"); }
        static Object blank(Class<?> c) throws Exception {
            Class<?> u = Class.forName("sun.misc.Unsafe");
            Field f = u.getDeclaredField("theUnsafe"); f.setAccessible(true);
            return u.getMethod("allocateInstance", Class.class).invoke(f.get(null), c);
        }
        static Mc make() throws Exception {
            Mc m = (Mc) blank(Mc.class);
            m.I = (xi) blank(xi.class);
            Field f = xi.class.getDeclaredField("a"); f.setAccessible(true);
            f.set(m.I, new HashMap<Object, Object>(Map.of(ep.f, 1)));
            m.B = (yo) blank(yo.class);
            return m;
        }
    }

    static class Ears implements pm {
        public void a(int x, int y, int z) { }
        public void b(int a, int b, int c, int d, int e, int f) { }
        public void a(String n, double x, double y, double z, float v, float p) { StringBuilder s = new StringBuilder("sound ").append(n); doubles(s, x, y, z); floats(s, v, p); events.add(s.toString()); }
        public void a(String n, double x, double y, double z, double a, double b, double c) { StringBuilder s = new StringBuilder("particle ").append(n); doubles(s, x, y, z, a, b, c); events.add(s.toString()); }
        public void a(sn e) { }
        public void b(sn e) { }
        public void e() { }
        public void a(String s, int x, int y, int z) { }
        public void a(int x, int y, int z, ow t) { }
        public void a(gs p, int k, int x, int y, int z, int data) { events.add("aux " + k + " " + x + " " + y + " " + z + " " + data); }
    }

    /** Never touches the disk. */
    static class NoSave implements wt {
        public ei c() { return null; }
        public void b() { }
        public bf a(xa x) { return null; }
        public void a(ei a, List b) { }
        public void a(ei a) { }
        public File a(String s) { return null; }
    }

    static class World extends fd {
        Land land;
        World() { super(new NoSave(), "w", xa.a(0), 1L); }
        protected cl b() { return land = new Land(this); }
        public void z() { super.z(); }
    }

    /** Stone up to y=59 in 9x9 chunks around the origin, and no world beyond. */
    static class Land implements cl {
        static final int RADIUS = 4;
        final Map<Long, lm> chunks = new HashMap<>();
        final lm blank;
        Land(fd w) {
            blank = new lm(w, new byte[32768], 0, 0);
            for (int cx = -RADIUS; cx <= RADIUS; cx++) for (int cz = -RADIUS; cz <= RADIUS; cz++) {
                byte[] b = new byte[32768];
                for (int k = 0; k < b.length; k++) if ((k & 127) < 60) b[k] = 1;
                lm c = new lm(w, b, cx, cz); c.n = true;
                chunks.put(key(cx, cz), c);
            }
        }
        static long key(int x, int z) { return (long) x << 32 | z & 0xffffffffL; }
        void put(int x, int y, int z, int id, int meta) {
            lm c = chunks.get(key(x >> 4, z >> 4));
            c.b[(x & 15) << 11 | (z & 15) << 7 | y] = (byte) id;
            c.e.a(x & 15, y, z & 15, meta);
        }
        public boolean a(int x, int z) { return chunks.containsKey(key(x, z)); }
        public lm b(int x, int z) { return chunks.getOrDefault(key(x, z), blank); }
        public lm c(int x, int z) { return b(x, z); }
        public void a(cl p, int x, int z) { }
        public boolean a(boolean all, yb p) { return true; }
        public boolean a() { return false; }
        public boolean b() { return true; }
        public String c() { return "land"; }
    }
}
