// Oracle for tools/test_blocks_parity.py. Drives the real Beta 1.7.3 block classes in a small headless world.
// It reads one command per line and prints one result per line, prefixed by the command's line number.
// Names (b1.7.3 client): uu Block, ln Material, ct StepSound, fd World, lm Chunk, cl chunk provider,
// xa WorldProvider, pm world listener, gs EntityPlayer, hl item entity, ju falling block, qw primed TNT.
// It only observes: every printed value is the result of calling the game.
import java.io.*;
import java.lang.reflect.*;
import java.util.*;

public class BlocksOracle {
    /** java.util.Random with a readable state, so both sides can prove they drew the same numbers. */
    static class OpenRandom extends Random {
        long state;
        OpenRandom(long seed) { super(seed); }
        @Override public synchronized void setSeed(long seed) { state = (seed ^ 0x5DEECE66DL) & ((1L << 48) - 1); }
        @Override protected int next(int bits) {
            state = (state * 0x5DEECE66DL + 0xBL) & ((1L << 48) - 1);
            return (int) (state >>> (48 - bits));
        }
    }

    static final int R = 3; // chunks -R..R-1 exist

    /** Remembers which column a block asked the climate of when it picked its tint. */
    static class ClimateSpy extends xv {
        String asked = "";
        ClimateSpy(fd w) { super(w); }
        @Override public kd[] a(int x, int z, int w, int d) { asked = "climate " + x + " " + z; return super.a(x, z, w, d); }
    }

    static class Dimension extends rh {
        ClimateSpy spy;
        @Override public boolean a(int x, int z) { return true; }
        @Override protected void a() { b = spy = new ClimateSpy(a); }
    }

    static class Chunks implements cl {
        final Map<Long, lm> loaded = new HashMap<>();
        fd world;
        lm outside, blank;
        /** With `grow` a chunk outside is made when it is asked for, as in play. In the order made. */
        Map<Long, lm> made;
        String order = "";
        static long key(int x, int z) { return ((long) x << 32) ^ (z & 0xffffffffL); }
        static boolean inside(int x, int z) { return x >= -R && x < R && z >= -R && z < R; }
        /** On a joined client every chunk counts as loaded: its own provider, `uv`, always says yes. */
        public boolean a(int x, int z) { return world.B || inside(x, z) || made != null && made.containsKey(key(x, z)); }
        public lm b(int x, int z) {
            if (!inside(x, z) && world.B) return blank != null ? blank : (blank = new li(world, new byte[32768], 0, 0)); // what `uv` answers
            if (!inside(x, z) && made != null) return made.computeIfAbsent(key(x, z), k -> {
                order += " " + x + "," + z;
                return new lm(world, new byte[32768], x, z);
            });
            if (!inside(x, z)) {
                if (outside == null) outside = new lm(world, new byte[32768], 1 << 20, 1 << 20);
                return outside;
            }
            return loaded.computeIfAbsent(key(x, z), k -> {
                lm made = new lm(world, new byte[32768], x, z);
                made.c = true; // in play; without this it keeps tile entities of removed blocks
                return made;
            });
        }
        public lm c(int x, int z) { return b(x, z); }
        public void a(cl p, int x, int z) {}
        public boolean a(boolean all, yb progress) { return true; }
        public boolean a() { return false; }
        public boolean b() { return false; }
        public String c() { return "oracle"; }
    }

    static class Saves implements InvocationHandler {
        public Object invoke(Object self, Method m, Object[] args) { return null; }
    }

    static class TestWorld extends fd {
        Chunks provider;
        TestWorld() {
            super((wt) Proxy.newProxyInstance(wt.class.getClassLoader(), new Class<?>[] { wt.class }, new Saves()),
                    "oracle", 0L, new Dimension());
        }
        @Override protected cl b() {
            provider = new Chunks();
            provider.world = this;
            return provider;
        }
    }

    static class Listener implements pm {
        final StringBuilder out = new StringBuilder();
        public void a(int x, int y, int z) {}
        public void b(int a, int b, int c, int d, int e, int f) {}
        public void a(String s, double x, double y, double z, float v, float p) {
            // An unseeded coin picks one of the two.
            if (s.startsWith("random.door_")) s = "random.door";
            out.append(";snd ").append(s).append(' ').append(x).append(' ').append(y).append(' ').append(z)
                    .append(' ').append(v).append(' ').append(p);
        }
        public void a(String s, double x, double y, double z, double a, double b, double c) {
            out.append(";par ").append(s).append(' ').append(x).append(' ').append(y).append(' ').append(z)
                    .append(' ').append(a).append(' ').append(b).append(' ').append(c);
        }
        public void a(sn e) {}
        public void b(sn e) {}
        public void e() {}
        public void a(String s, int x, int y, int z) { out.append(";rec ").append(s).append(' ').append(x).append(' ').append(y).append(' ').append(z); }
        public void a(int x, int y, int z, ow t) {}
        public void a(gs p, int id, int x, int y, int z, int d) {
            if (heard && Painter.draws(id)) return; // the renderer's answer says it all
            out.append(";aux ").append(id).append(' ').append(x).append(' ').append(y).append(' ').append(z).append(' ').append(d);
        }
    }

    /** The client's renderer without a screen: it answers numbered effects by playing sounds and smoke. */
    static class Painter extends n {
        Painter() { super(null, null); }
        static Painter of(fd world) throws Exception {
            Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
            f.setAccessible(true);
            Painter made = (Painter) ((sun.misc.Unsafe) f.get(null)).allocateInstance(Painter.class);
            Field w = n.class.getDeclaredField("k");
            w.setAccessible(true);
            w.set(made, world);
            return made;
        }
        @Override public void a(int x, int y, int z) {}
        @Override public void b(int a, int b, int c, int d, int e, int f) {}
        @Override public void a(String s, double x, double y, double z, float v, float p) {}
        @Override public void a(String s, double x, double y, double z, double a, double b, double c) { listener.a(s, x, y, z, a, b, c); }
        @Override public void a(String s, int x, int y, int z) {}
        @Override public void a(sn e) {}
        @Override public void b(sn e) {}
        @Override public void e() {}
        @Override public void a(int x, int y, int z, ow t) {}
        static boolean draws(int id) { return id == 1003 || id == 1004 || id == 2000; }
        @Override public void a(gs p, int id, int x, int y, int z, int d) { if (draws(id)) super.a(p, id, x, y, z, d); }
    }

    static class Player extends gs {
        String opened = "";
        Player(fd w) { super(w); }
        @Override public void v() {}
        @Override public void a(int x, int y, int z) { opened += ";open workbench"; }
        @Override public void a(lw inv) { opened += ";open chest " + inv.a(); }
        @Override public void a(sk f) { opened += ";open furnace"; }
        @Override public void a(az d) { opened += ";open dispenser"; }
        @Override public void b(String s) { opened += ";say " + s; }
    }

    static TestWorld world;
    static Listener listener;
    static OpenRandom rand;
    static boolean showMotion, heard;
    static Player stander;
    static int held;
    static Map<Long, byte[]> seenBlocks, seenMeta;

    static Object field(Object o, Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static void reset(long seed) throws Exception {
        world = new TestWorld();
        listener = new Listener();
        world.a(listener);
        heard = false;
        rand = new OpenRandom(seed);
        world.r = rand;
        seenBlocks = new HashMap<>();
        seenMeta = new HashMap<>();
    }

    static void raw(int x, int y, int z, int id, int meta) throws Exception {
        lm c = world.provider.b(x >> 4, z >> 4);
        world.p(x, y, z);
        c.b[(x & 15) << 11 | (z & 15) << 7 | y] = (byte) id;
        c.e.a(x & 15, y, z & 15, meta);
        if (uu.m[id] instanceof rw holder && id != 36) {
            java.lang.reflect.Method make = rw.class.getDeclaredMethod("a_");
            make.setAccessible(true);
            world.a(x, y, z, (ow) make.invoke(holder));
        }
    }

    static void light() {
        for (int x = -R; x < R; x++) for (int z = -R; z < R; z++) world.provider.b(x, z);
        for (int x = -R; x < R; x++) for (int z = -R; z < R; z++) {
            lm c = world.provider.b(x, z);
            c.c();
            for (int i = 0; i < 32768; i++) {
                int id = c.b[i] & 255;
                if (uu.s[id] > 0) {
                    int bx = x * 16 + (i >> 11), bz = z * 16 + (i >> 7 & 15), by = i & 127;
                    world.a(eb.b, bx, by, bz, bx, by, bz);
                }
            }
        }
        settle();
    }

    static void settle() { for (int i = 0; i < 100000 && world.j(); i++) {} }

    /** Everything that changed since the last call: blocks, random state, new entities, effects. */
    static String delta() throws Exception {
        String made = world.provider.order; // before light looks around
        settle();
        world.provider.order = "";
        StringBuilder s = new StringBuilder(made.isEmpty() ? "" : ";made" + made);
        for (int cx = -R; cx < R; cx++) for (int cz = -R; cz < R; cz++) {
            long k = Chunks.key(cx, cz);
            lm c = world.provider.b(cx, cz);
            byte[] ob = seenBlocks.get(k), om = seenMeta.get(k);
            if (ob != null && Arrays.equals(ob, c.b) && Arrays.equals(om, c.e.a)) continue;
            if (ob != null) {
                for (int i = 0; i < 32768; i++) {
                    int m = (c.e.a[i >> 1] >> ((i & 1) * 4)) & 15, o = (om[i >> 1] >> ((i & 1) * 4)) & 15;
                    if (ob[i] != c.b[i] || m != o)
                        s.append(' ').append(cx * 16 + (i >> 11)).append(',').append(i & 127).append(',')
                                .append(cz * 16 + (i >> 7 & 15)).append('=').append(c.b[i] & 255).append(':').append(m);
                }
            }
            seenBlocks.put(k, c.b.clone());
            seenMeta.put(k, c.e.a.clone());
        }
        s.append(";rng ").append(rand.state);
        for (Object o : world.b) s.append(';').append(describe((sn) o));
        for (Object o : world.e) s.append(";bolt");
        world.b.clear();
        world.e.clear();
        for (lm c : world.provider.loaded.values()) for (List<?> inChunk : c.m) inChunk.clear(); // or plates still feel them
        s.append(listener.out);
        listener.out.setLength(0);
        return s.toString();
    }

    static void setRandom(Object owner, Class<?> c, long seed) throws Exception {
        for (Field f : c.getDeclaredFields()) {
            if (f.getType() != Random.class) continue;
            f.setAccessible(true);
            f.set(owner, new Random(seed));
        }
    }

    static String tile(ow t) {
        if (t == null) return "none";
        if (t instanceof tn) return "note " + ((tn) t).a + " " + ((tn) t).b;
        if (t instanceof eg) return "record " + ((eg) t).a;
        if (t instanceof lw) {
            StringBuilder s = new StringBuilder("slots");
            lw inv = (lw) t;
            for (int i = 0; i < inv.a(); i++) { iz k = inv.f_(i); if (k != null) s.append(' ').append(i).append('=').append(k.c).append('x').append(k.a).append(':').append(k.i()); }
            return s.toString();
        }
        return t instanceof yk ? "sign" : t instanceof cy ? "spawner" : t.getClass().getName();
    }

    static Player player() {
        Player who = new Player(world);
        if (held != 0) who.c.a[who.c.c] = new iz(held, 1, 0);
        return who;
    }

    static String describe(sn e) {
        String at = e.aM + " " + e.aN + " " + e.aO + (showMotion ? " v " + e.aP + " " + e.aQ + " " + e.aR : "");
        if (e instanceof hl) { iz i = ((hl) e).a; return "item " + i.c + "x" + i.a + ":" + i.i() + " " + at + " " + ((hl) e).c; }
        if (e instanceof ju) return "fall " + ((ju) e).a + " " + at;
        if (e instanceof qw) return "tnt " + ((qw) e).a + " " + at;
        if (e instanceof sl || e instanceof vv || e instanceof by)
            return "shot " + (e instanceof sl ? 262 : e instanceof vv ? 344 : 332) + " " + e.aM + " " + e.aN + " " + e.aO;
        return "entity " + e.getClass().getName() + " " + at;
    }

    static String box(eq b) {
        if (b == null) return "null";
        return "[" + b.a + " " + b.b + " " + b.c + " " + b.d + " " + b.e + " " + b.f + "]";
    }

    static String statics(int id) throws Exception {
        uu b = uu.m[id];
        if (b == null) return "none";
        StringBuilder s = new StringBuilder();
        int mat = -1, n = 0;
        for (Field f : ln.class.getDeclaredFields()) {
            if (!Modifier.isStatic(f.getModifiers()) || f.getType() != ln.class) continue;
            if (f.get(null) == b.bA) mat = n;
            n++;
        }
        b.g();
        s.append(b.o()).append(" mat=").append(mat).append(" hard=").append(field(b, uu.class, "bo"))
                .append(" res=").append(b.a((sn) null)).append(" slip=").append(b.bB)
                .append(" opacity=").append(uu.q[id]).append(" light=").append(uu.s[id])
                .append(" opaque=").append(uu.o[id]).append(" tile=").append(uu.p[id])
                .append(" grassy=").append(uu.r[id]).append(" ticks=").append(uu.n[id]).append(" self=").append(uu.t[id])
                .append(" place=").append(b.by.a()).append(" step=").append(b.by.d())
                .append(" vol=").append(b.by.b()).append(" pitch=").append(b.by.c())
                .append(" render=").append(b.b()).append(" normal=").append(b.d()).append(" pass=").append(b.b_())
                .append(" push=").append(b.h()).append(" rate=").append(b.e()).append(" hit=").append(b.v_())
                .append(" hit0=").append(b.a(0, false)).append(" hit0l=").append(b.a(0, true))
                .append(" power=").append(b.f()).append(" stats=").append(b.p())
                .append(" item=[").append(b.bs).append(' ').append(b.bt).append(' ').append(b.bu).append(' ')
                .append(b.bv).append(' ').append(b.bw).append(' ').append(b.bx).append(']');
        s.append(" fire=").append(((int[]) field(uu.as, yq.class, "a"))[id]).append('/').append(((int[]) field(uu.as, yq.class, "b"))[id]);
        ln m = b.bA;
        s.append(" M ").append(m.d()).append(' ').append(m.a()).append(' ').append(m.b()).append(' ').append(m.c()).append(' ')
                .append(m.e()).append(' ').append(m.g()).append(' ').append(m.h()).append(' ').append(m.i()).append(' ').append(m.j());
        return s.toString();
    }

    static String run(String[] p) throws Exception {
        int[] a = new int[p.length];
        for (int i = 1; i < p.length; i++) try { a[i] = Integer.parseInt(p[i]); } catch (NumberFormatException e) {}
        int x = p.length > 1 ? a[1] : 0, y = p.length > 2 ? a[2] : 0, z = p.length > 3 ? a[3] : 0;
        int here = p.length > 3 && world != null ? world.a(x, y, z) : 0;
        uu b = uu.m[here];
        switch (p[0]) {
            case "static": return statics(a[1]);
            case "tex": {
                b = uu.m[a[1]];
                b.g();
                StringBuilder s = new StringBuilder();
                for (int f = 0; f < 6; f++) s.append(b.a(f, a[2])).append(' ');
                return s.append('#').append(b.b(a[2])).toString();
            }
            case "world": reset(Long.parseLong(p[1])); return "ok";
            case "raw": raw(x, y, z, a[4], a[5]); return "ok";
            case "fill":
                for (int i = a[1]; i <= a[4]; i++) for (int j = a[2]; j <= a[5]; j++) for (int k = a[3]; k <= a[6]; k++) raw(i, j, k, a[7], a[8]);
                return "ok";
            case "base": delta(); return "ok";
            case "light": light(); delta(); return "ok";
            case "seed": world.r = rand = new OpenRandom(Long.parseLong(p[1])); return "ok";
            case "grow": world.provider.made = new HashMap<>(); return "ok";
            case "motion": showMotion = a[1] != 0; return "ok";
            case "rain": world.h(a[1]); return "ok";
            case "hold": held = a[1]; return "ok";
            case "note": { tn t = (tn) world.b(x, y, z); t.a = (byte) a[4]; t.b = a[5] != 0; return "ok"; }
            case "record": { eg t = (eg) world.b(x, y, z); t.a = a[4]; return "ok"; }
            case "slot": ((lw) world.b(x, y, z)).a(a[4], new iz(a[5], a[6], a[7])); return "ok";
            case "privaterand": {
                // Chests, furnaces and dispensers spill with an unseeded generator of their own.
                Object owner = b;
                Class<?> c = b.getClass();
                setRandom(owner, c, Long.parseLong(p[4]));
                if (world.b(x, y, z) instanceof az) setRandom(world.b(x, y, z), az.class, Long.parseLong(p[4]));
                return "ok";
            }
            case "heard": world.a((pm) Painter.of(world)); heard = true; return "ok";
            case "effect": world.a((gs) null, a[4], x, y, z, a[5]); return delta();
            case "tile": return tile(world.b(x, y, z));
            case "tint": {
                ClimateSpy spy = ((Dimension) world.t).spy;
                spy.asked = "";
                int c = b.b((xp) world, x, y, z);
                return spy.asked.isEmpty() ? "" + c : spy.asked;
            }
            case "time": { ei info = world.x(); info.a(Long.parseLong(p[1])); return "ok"; }
            case "set": return world.b(x, y, z, a[4], a[5]) + delta();
            case "meta": world.d(x, y, z, a[4]); return delta();
            case "tick": if (b == null) return "air"; b.a(world, x, y, z, rand); return delta();
            case "display": if (b == null) return "air"; b.b(world, x, y, z, rand); return delta();
            case "notify": if (b == null) return "air"; b.b(world, x, y, z, a[4]); return delta();
            case "dropid": uu.m[a[4]].a(world, x, y, z, a[5], Float.parseFloat(p[6])); return delta();
            case "harvest": {
                held = a[6];
                Player who = player();
                held = 0;
                uu.m[a[4]].a(world, who, x, y, z, a[5]);
                return delta();
            }
            case "broken": { int m = world.e(x, y, z); if (b == null) return "air"; world.b(x, y, z, 0, 0); b.c(world, x, y, z, m); return delta(); }
            case "exploded": if (b == null) return "air"; b.d(world, x, y, z); return delta();
            case "nether": world.t.d = world.t.e = true; return "ok";
            case "remote": world.B = a[1] != 0; return "ok";
            // item x y z id damage face yaw: five such items in the hand of a player far away, used on the block
            case "item": {
                Player who = player();
                who.c(0.5, 100, 0.5, Float.parseFloat(p[7]), 0f);
                iz stack = new iz(a[4], 5, a[5]);
                Field shared = gm.class.getDeclaredField("b");
                shared.setAccessible(true);
                ((Random) shared.get(null)).setSeed(a[4] * 31L + x);
                boolean used = stack.a(who, world, x, y, z, a[6]);
                return used + " " + stack.a + ":" + stack.i() + delta();
            }
            // heights x y z: around that column, with the light above and below the cell
            case "heights": {
                settle();
                StringBuilder s = new StringBuilder();
                for (int i = -2; i <= 2; i++) for (int j = -2; j <= 2; j++) s.append(world.d(x + i, z + j)).append(' ');
                for (int j = -2; j <= 2; j++) s.append(world.a(eb.a, x, y + j, z)).append('/').append(world.a(eb.b, x, y + j, z)).append(' ');
                return s.toString();
            }
            case "stand": {
                if (stander == null || stander.aI != world) { stander = new Player(world); stander.c(x + a[4] / 16.0, y, z + a[5] / 16.0, 0f, 0f); world.b(stander); }
                else stander.c(x + a[4] / 16.0, y, z + a[5] / 16.0, 0f, 0f);
                return box(stander.aW);
            }
            case "canplace": return world.a(a[4], x, y, z, a[6] != 0, a[5]) + " " + uu.m[a[4]].a(world, x, y, z) + " " + uu.m[a[4]].a(world, x, y, z, a[5]);
            case "canstay": return b == null ? "air" : "" + b.g(world, x, y, z);
            case "place": {
                uu n = uu.m[a[4]];
                if (!world.b(x, y, z, a[4], a[7])) return "no" + delta();
                n.e(world, x, y, z, a[5]);
                Player who = player();
                who.aS = Float.parseFloat(p[6]);
                n.a(world, x, y, z, (ls) who);
                return delta();
            }
            case "use": case "click": {
                if (b == null) return "air";
                Player who = player();
                who.Y = 10;
                String r = "";
                if (p[0].equals("use")) r += b.a(world, x, y, z, (gs) who); else b.b(world, x, y, z, (gs) who);
                return r + " hp" + who.Y + who.opened + delta();
            }
            case "walk": if (b == null) return "air"; b.b(world, x, y, z, (sn) player()); return delta();
            case "inside": {
                if (b == null) return "air";
                Player who = player();
                who.Y = 20;
                who.aP = 0.3; who.aQ = -0.1; who.aR = -0.2;
                b.a(world, x, y, z, (sn) who);
                listener.out.setLength(0); // the cry of a hurt player is not the block's doing
                return who.aP + " " + who.aQ + " " + who.aR + " hp" + who.Y + " web" + field(who, sn.class, "bc") + delta();
            }
            case "run": {
                StringBuilder s = new StringBuilder();
                for (int i = 0; i < a[1]; i++) {
                    world.x().a(world.t() + 1);
                    world.a(false);
                    settle();
                    String d = delta();
                    s.append(" |").append(d);
                }
                return s.toString();
            }
            case "shape": {
                if (b == null) return "air";
                b.a(world, x, y, z, bt.a(x - 1, y - 1, z - 1), bt.a(x - 1, y - 1, z - 1));
                String s = "sel" + box(b.f(world, x, y, z)) + " all";
                ArrayList<Object> l = new ArrayList<>();
                b.a(world, x, y, z, eq.a(x - 2, y - 2, z - 2, x + 3, y + 3, z + 3), l);
                for (Object o : l) s += box((eq) o);
                // Asked last: pistons answer with whatever box the previous question left behind.
                return s + " one" + box(b.e(world, x, y, z));
            }
            case "look": {
                StringBuilder s = new StringBuilder();
                if (b == null) return "air";
                b.a((xp) world, x, y, z);
                for (int f = 0; f < 6; f++) s.append(b.a((xp) world, x, y, z, f)).append(' ');
                for (int f = 0; f < 6; f++) {
                    int nx = x + (f == 5 ? 1 : f == 4 ? -1 : 0), ny = y + (f == 1 ? 1 : f == 0 ? -1 : 0), nz = z + (f == 3 ? 1 : f == 2 ? -1 : 0);
                    s.append(b.b((xp) world, nx, ny, nz, f) ? '1' : '0');
                }
                return s.toString();
            }
            case "trace": {
                if (b == null) return "air";
                double d = 1 / 16.0;
                vf h = b.a(world, x, y, z, bt.a(x + a[4] * d, y + a[5] * d, z + a[6] * d), bt.a(x + a[7] * d, y + a[8] * d, z + a[9] * d));
                return h == null ? "miss" : h.e + " " + h.f.a + " " + h.f.b + " " + h.f.c;
            }
            case "outline": return b == null ? "air" : box(b.f(world, x, y, z));
            case "collide": {
                ArrayList<Object> l = new ArrayList<>();
                if (b != null) b.a(world, x, y, z, eq.a(x - 2, y - 2, z - 2, x + 3, y + 3, z + 3), l);
                String s = "all";
                for (Object o : l) s += box((eq) o);
                return s;
            }
            // ray x y z, from and to in sixteenths of a block from there, liquids, solid only
            case "ray": {
                double d = 1 / 16.0;
                vf h = world.a(bt.a(x + a[4] * d, y + a[5] * d, z + a[6] * d), bt.a(x + a[7] * d, y + a[8] * d, z + a[9] * d), a[10] != 0, a[11] != 0);
                return h == null ? "miss" : h.b + " " + h.c + " " + h.d + " " + h.e + " " + h.f.a + " " + h.f.b + " " + h.f.c;
            }
            case "portal": return uu.bf.a_(world, x, y, z) + delta();
            case "lit": return world.n(x, y, z) + " " + world.a(eb.a, x, y, z) + " " + world.a(eb.b, x, y, z);
            default: return "?" + p[0];
        }
    }

    public static void main(String[] args) throws Exception {
        PrintStream out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16), false);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        String line;
        uu.L.a(true); // the client turns see-through leaves on with fancy graphics, its default
        for (int n = 1; (line = in.readLine()) != null; n++) {
            line = line.trim();
            if (line.isEmpty()) continue;
            eq.b();
            bt.b();
            String r;
            try { r = run(line.split("\\s+")); }
            catch (Exception e) { r = "threw " + e.toString().replace('"', '\''); if (args.length > 0) e.printStackTrace(); }
            if (!r.equals("ok")) out.println("[" + n + ",\"" + r + "\"]");
        }
        out.flush();
    }
}
