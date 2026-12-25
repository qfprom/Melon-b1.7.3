import java.io.*;
import java.util.*;

/**
 * Replays block scripts in a real Beta world and prints what changed after every tick.
 *
 * Runs through DetLoader, so unseeded randomness replays too.
 *
 * Input, one command per line (all numbers decimal):
 *   case NAME              start a new empty world (world random seed 0)
 *   origin CX CZ           the world lies around this chunk; before any block
 *   seed N                 reseed the world random
 *   box X0 Y0 Z0 X1 Y1 Z1  inclusive region to report
 *   init X Y Z ID META     store a block with no callbacks
 *   raw X Y Z ID META      store with placed/removed callbacks, no neighbour updates
 *   set X Y Z ID META      store with callbacks and neighbour updates
 *   place X Y Z ID FACE YAW  what a player placing the block does
 *   use X Y Z [ITEM]       right click by a player holding ITEM (0 for nothing)
 *   hit X Y Z [ITEM]       left click by such a player
 *   dig X Y Z              break the block as a player does, without harvesting
 *   btick X Y Z            run the block's tick now
 *   ent N KIND X Y Z       put test entity N (item, mob, cart, player). KIND "none": it leaves the game.
 *                          KIND "body": it leaves the entity list only, as a dead player does
 *   put X Y Z SLOT ID COUNT DAMAGE  fill a container slot
 *   spawner X Y Z MOB DELAY  set what a spawner makes and when
 *   ray X Y Z X Y Z LIQUIDS SOLID  report what a ray hits
 *   display X Y Z          one round of idle block effects around a viewer
 *   unload CX CZ, load CX CZ  save a chunk and take it out of the world; bring it back from the save
 *   remote                 from here on act as a client that joined a server does
 *   full                   light everything, then run whole game ticks: entities, weather, light, random block ticks
 *   touch X Y Z N          entity N is inside the block
 *   tick N                 run N world ticks
 *   power                  report the power queries for the whole box
 *   lazy                   from now on a chunk that was unloaded comes back from its save by itself when something looks into it, as in play
 *   nether                 use the Nether's rules (no sky, water boils away, lava flows further); before any block
 *   storm                  rain and thunder at full strength, and one mild climate everywhere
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
    /** What happened since the last report: text, or an entity that is described when the report is made. */
    static List<Object> log = new ArrayList<>();
    static SRand blockRand;
    static boolean full;
    /** The chunk everything lies around. */
    static int ox, oz;
    static Map<Long, nu> away = new HashMap<>();
    /** Do chunks come back by themselves? Not while a report looks at the blocks. */
    static boolean lazy, looking;
    static Map<Integer, sn> ents = new TreeMap<>();
    static PrintStream out;

    static void event(String s) { log.add(s); }

    static String vec(double x, double y, double z) { return hex(x) + " " + hex(y) + " " + hex(z); }

    static String describe(sn e) {
        String kind;
        if (e instanceof hl) { iz i = ((hl) e).a; kind = "item " + i.c + " " + i.a + " " + i.i() + " " + ((hl) e).c; }
        else if (e instanceof qw) kind = "tnt " + ((qw) e).a;
        else if (e instanceof ju) kind = "falling " + ((ju) e).a;
        else if (e instanceof sl) kind = "arrow";
        else if (e instanceof by) kind = "snowball";
        else if (e instanceof vv) kind = "egg";
        else kind = "mob " + jc.b(e);
        return kind + " " + vec(e.aM, e.aN, e.aO) + " " + vec(e.aP, e.aQ, e.aR) + " " + hex(e.aS) + " " + hex(e.aT);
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
        /** With `full`: only chunks already lit. */
        boolean wide;
        lm outside;
        Chunks(fd world) { this.world = world; }
        static long key(int x, int z) { return ((long) x << 32) ^ (z & 0xffffffffL); }
        public boolean a(int x, int z) {
            if (wide) return map.containsKey(key(x, z));
            return x >= ox - 4 && x < ox + 8 && z >= oz - 4 && z < oz + 8 && !away.containsKey(key(x, z));
        }
        public lm b(int x, int z) {
            long k = key(x, z);
            if (lazy && !looking && away.containsKey(k)) load(x, z);
            if (wide && !map.containsKey(k) || away.containsKey(k)) {
                if (outside == null) outside = new li(world, new byte[32768], 0, 0);
                return outside;
            }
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
        public void a(eb kind, int a, int b, int c, int d, int e, int f, boolean g) { if (full) super.a(kind, a, b, c, d, e, f, g); }
        public boolean b(sn e) {
            int at = log.size();
            if (!add(e)) return false;
            log.add(at, e);
            return true;
        }
        boolean add(sn e) { return super.b(e); }
        /** Out of the entity list at once. Unless it is a body, it also gets off its vehicle and leaves the players. */
        void drop(sn e, boolean body) {
            if (!body) this.e(e);
            b.remove(e);
            if (!away.containsKey(Chunks.key(e.bG, e.bI))) this.c(e.bG, e.bI).b(e);
        }
        public void d(int x, int y, int z, int a, int b) {
            event("act " + x + " " + y + " " + z + " " + a + " " + b);
            super.d(x, y, z, a, b);
        }
        void step() {
            if (full) {
                g();
                l();
                while (j()) { }
                return;
            }
            // same order as Minecraft's own tick: entities and tile entities, then time, then block ticks
            tiles();
            x().a(x().f() + 1L);
            a(false);
        }
        void tiles() {
            List<sn> keep = new ArrayList<>(b);
            b.clear();
            g();
            b.addAll(0, keep);
        }
    }

    static class Listener implements pm {
        public void a(int x, int y, int z) {}
        public void b(int a, int b, int c, int d, int e, int f) {}
        public void a(String s, double x, double y, double z, float v, float p) {
            event("snd " + s + " " + hex(x) + " " + hex(y) + " " + hex(z) + " " + hex(v) + " " + hex(p));
        }
        public void a(String s, double x, double y, double z, double a, double b, double c) {
            event("par " + s + " " + vec(x, y, z) + " " + vec(a, b, c));
        }
        public void a(sn e) {}
        public void b(sn e) {}
        public void e() {}
        public void a(String s, int x, int y, int z) {}
        public void a(int x, int y, int z, ow t) {}
        public void a(gs p, int k, int x, int y, int z, int d) { event("aux " + k + " " + x + " " + y + " " + z + " " + d); }
    }

    static class Player extends gs {
        Player(fd w) { super(w); l = "p"; }
        @Override public void v() {}
        @Override public void a(int x, int y, int z) { event("open workbench " + x + " " + y + " " + z); }
        @Override public void a(sk f) { event("open furnace " + at(f)); }
        @Override public void a(az d) { event("open dispenser " + at(d)); }
        @Override public void a(lw c) {
            if (c instanceof ow) { event("open chest " + at((ow) c)); return; }
            StringBuilder s = new StringBuilder("open chest");
            try {
                for (java.lang.reflect.Field f : c.getClass().getDeclaredFields()) {
                    if (f.getType() != lw.class) continue;
                    f.setAccessible(true);
                    s.append(' ').append(at((ow) f.get(c)));
                }
            } catch (IllegalAccessException e) { throw new RuntimeException(e); }
            event(s.toString());
        }
        static String at(ow t) { return t.e + " " + t.f + " " + t.g; }
    }

    static Player hand(int item) {
        Player p = new Player(w);
        if (item != 0) p.c.a[p.c.c] = new iz(item, 1, 0);
        return p;
    }

    /** Without `full` test entities do not tick, so all that moves them is a piston. */
    static sn spawnTest(String kind, double x, double y, double z) {
        sn e = kind.equals("item") ? new hl(w, x, y, z, new iz(1, 1, 0)) : kind.equals("mob") ? new wh(w) : kind.equals("player") ? new Player(w) : new yl(w);
        e.e(x, y, z);
        return e;
    }

    static void fresh() throws Exception {
        ox = oz = 0;
        full = false;
        away.clear();
        lazy = false;
        w = new OWorld();
        w.q = 2;
        w.g = new SRand(0).nextInt();
        java.lang.reflect.Field q = fd.class.getDeclaredField("Q");
        q.setAccessible(true);
        q.setInt(w, 12000);
        w.a(false, false);
        blockRand = new SRand(0);
        for (int id : new int[] {23, 54, 61, 62}) for (java.lang.reflect.Field r : uu.m[id].getClass().getDeclaredFields())
        {
            r.setAccessible(true);
            if (r.getType() == Random.class) r.set(uu.m[id], blockRand);
            // a crash can leave the furnace's own "do not spill" mark set
            else if (r.getType() == boolean.class && java.lang.reflect.Modifier.isStatic(r.getModifiers())) r.setBoolean(null, false);
        }
        for (int id : new int[] {29, 33, 34, 36}) uu.m[id].a(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        w.a(new Listener());
        w.r = new SRand(0);
        ents.clear();
        log.clear();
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
        Det.reset(0L);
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
        looking = true;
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
        s.append("],\"r\":\"").append(((SRand) w.r).mark()).append("\",\"e\":[");
        first = true;
        for (Object o : log) {
            if (o instanceof sn && !w.b.contains(o)) continue; // came and went within the tick
            if (!first) s.append(',');
            first = false;
            s.append('"').append(o instanceof sn ? describe((sn) o) : (String) o).append('"');
        }
        s.append("],\"p\":[");
        first = true;
        for (Map.Entry<Integer, sn> e : ents.entrySet()) {
            if (!first) s.append(',');
            first = false;
            sn n = e.getValue();
            if (!w.b.contains(n)) { first = s.charAt(s.length() - 1) == '['; if (!first) s.setLength(s.length() - 1); continue; }
            s.append("\"" + e.getKey() + " " + hex(n.aM) + " " + hex(n.aN) + " " + hex(n.aO) + "\"");
        }
        s.append(']');
        if (full) {
            long light = 0;
            for (int x = box[0]; x <= box[3]; x++) for (int y = box[1]; y <= box[4]; y++) for (int z = box[2]; z <= box[5]; z++)
                light = light * 31 + w.a(eb.a, x, y, z) * 16 + w.a(eb.b, x, y, z);
            s.append(",\"l\":\"").append(Long.toHexString(light)).append(' ').append(w.g).append(' ').append(w.b.size()).append('"');
        }
        looking = false;
        out.println(s.append('}'));
        log.clear();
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

    static void unload(int x, int z) {
        if (away.containsKey(Chunks.key(x, z))) return;
        lm c = ((Chunks) w.v).map.remove(Chunks.key(x, z));
        log.replaceAll(o -> o instanceof sn ? describe((sn) o) : o);
        nu tag = new nu();
        to.a(c, w, tag);
        c.f();
        for (List l : c.m) for (Object e : l) if (!(e instanceof gs)) w.b.remove(e); // the game never unloads a player's chunk
        away.put(Chunks.key(x, z), tag);
    }

    static void load(int x, int z) {
        if (!away.containsKey(Chunks.key(x, z))) return;
        lm c = to.a((fd) w, away.remove(Chunks.key(x, z)));
        ((Chunks) w.v).map.put(Chunks.key(x, z), c);
        c.e();
    }

    /** Put every chunk in again, one by one, giving each its first light as a new chunk gets it. */
    static void light() {
        full = true;
        Chunks land = (Chunks) w.v;
        Map<Long, lm> old = new HashMap<>(land.map);
        land.map.clear();
        land.wide = true;
        for (int x = -11; x < 12; x++) for (int z = -11; z < 12; z++) {
            if (x >= -4 && x < 8 && z >= -4 && z < 8) continue;
            // empty and bright, and there because random ticks reach nine chunks out, from a player up to two chunks off
            lm c = new lm(w, new byte[32768], ox + x, oz + z);
            c.c = c.n = true;
            Arrays.fill(c.f.a, (byte) -1);
            Arrays.fill(c.h, (byte) 0);
            land.map.put(Chunks.key(ox + x, oz + z), c);
        }
        for (int x = -4; x < 8; x++) for (int z = -4; z < 8; z++) {
            lm c = old.get(Chunks.key(ox + x, oz + z));
            if (c == null) { c = new lm(w, new byte[32768], ox + x, oz + z); c.c = true; }
            c.n = true;
            c.c();
            land.map.put(Chunks.key(ox + x, oz + z), c);
        }
        while (w.j()) { }
    }

    static void ray(String[] p) {
        double[] v = new double[6];
        for (int i = 0; i < 6; i++) v[i] = Double.parseDouble(p[i + 1]);
        vf h = w.a(bt.a(v[0], v[1], v[2]), bt.a(v[3], v[4], v[5]), p[7].equals("1"), p[8].equals("1"));
        out.println("{\"c\":\"" + name + "\",\"t\":" + tick + ",\"ray\":\""
            + (h == null ? "none" : h.b + " " + h.c + " " + h.d + " " + h.e + " " + vec(h.f.a, h.f.b, h.f.c)) + "\"}");
        bt.b();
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
        System.setOut(System.err); // Beta prints warnings, which would land in the middle of a report
        // Some classes draw a random number the first time they are used. Get that over with.
        uu.m[1].getClass();
        uu.L.a(true); // see-through leaves, which the client turns on with fancy graphics, its default
        fresh();
        for (String k : new String[] {"item", "mob", "cart", "player"}) spawnTest(k, 0, 64, 0);
        for (String k : new String[] {"Pig", "Zombie", "Skeleton", "Creeper", "Spider"}) jc.a(k, w);
        new qw(w, 0, 0, 0); new ju(w, 0, 0, 0, 12); new sl(w, 0, 0, 0); new by(w, 0, 0, 0); new vv(w, 0, 0, 0);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        boolean crashed = false;
        for (String line; (line = in.readLine()) != null; ) {
            String[] p = line.trim().split(" ");
            if (p[0].equals("case")) crashed = false;
            if (p[0].isEmpty() || crashed) continue;
            try {
                run(p);
            } catch (NullPointerException | StackOverflowError | ArrayIndexOutOfBoundsException | ClassCastException e) {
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
        uu b = p.length > 3 && !Set.of("ent", "box", "ray", "unload", "load").contains(p[0]) && w != null ? uu.m[w.a(a[1], a[2], a[3])] : null;
        switch (p[0]) {
            case "case": fresh(); name = p[1]; break;
            case "seed": w.r = new SRand(Long.parseLong(p[1])); break;
            case "origin": ox = a[1]; oz = a[2]; break;
            case "nether": {
                xa there = xa.a(-1);
                there.a(w);
                java.lang.reflect.Field t = fd.class.getDeclaredField("t");
                t.setAccessible(true);
                t.set(w, there);
                break;
            }
            case "storm": {
                for (String s : new String[] {"i", "j", "k", "l"}) { java.lang.reflect.Field f = fd.class.getDeclaredField(s); f.setAccessible(true); f.setFloat(w, 1.0F); }
                w.x().a(true); w.x().b(true); w.x().e(6000); w.x().f(6000);
                w.t.b = new xv() { @Override public kd a(int x, int z) { return kd.c; } };
                break;
            }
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
            case "use": if (b != null) b.a(w, a[1], a[2], a[3], hand(p.length > 4 ? a[4] : 0)); break;
            case "hit": if (b != null) b.b(w, a[1], a[2], a[3], hand(p.length > 4 ? a[4] : 0)); break;
            case "dig": {
                int m = w.e(a[1], a[2], a[3]);
                if (b != null && w.f(a[1], a[2], a[3], 0)) b.c(w, a[1], a[2], a[3], m);
                break;
            }
            case "put": if (w.b(a[1], a[2], a[3]) instanceof lw t && a[4] < t.a()) t.a(a[4], new iz(a[5], a[6], a[7])); break;
            case "spawner": if (w.b(a[1], a[2], a[3]) instanceof cy t) { t.a(p[4]); t.a = a[5]; } break;
            case "ray": ray(p); break;
            case "display": w.q(a[1], a[2], a[3]); break;
            case "unload": unload(a[1], a[2]); break;
            case "load": load(a[1], a[2]); break;
            case "lazy": lazy = true; break;
            case "full": light(); break;
            case "remote": w.B = true; break;
            case "btick": if (b != null) b.a(w, a[1], a[2], a[3], w.r); break;
            case "ent": {
                sn old = ents.remove(a[1]);
                if (old != null) w.drop(old, p[2].equals("body"));
                if (p[2].equals("none") || p[2].equals("body")) break;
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
