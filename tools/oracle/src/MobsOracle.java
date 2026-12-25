import java.io.*;
import java.lang.reflect.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Oracle for mobs: drives real Beta mobs, the pathfinder, the natural spawner, the bed ambush and spawner blocks
 * inside a small synthetic world. Must be started through DetLoader. The script format is documented in
 * tools/mobs_cases.py; the Rust side is crates/core/examples/mobs_probe.rs.
 */
public class MobsOracle {
    static PrintStream out;
    static MobWorld world;
    static MobPlayer player;
    static boolean full;
    static List<sn> known = new ArrayList<>();
    static List<String> events = new ArrayList<>();
    static boolean quiet;
    static long ticks;

    public static void main(String[] a) throws Exception {
        out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16), false, "UTF-8");
        System.setOut(System.err); // the game's own chatter
        Object warm = uu.m; warm = gm.c;
        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = br.readLine()) != null) {
            line = line.trim();
            if (line.isEmpty() || line.startsWith("#")) continue;
            try { run(line.split("\\s+"), line); }
            catch (Throwable t) { t.printStackTrace(); out.println("ERROR " + line + " " + t); }
        }
        out.flush();
    }

    static int i(String s) { return Integer.parseInt(s); }
    static double d(String s) { return Double.parseDouble(s); }

    /** The game never acts on what has left the world, so a script that names such an entity does nothing. */
    static boolean absent(String[] p) {
        int names = switch (p[0]) { case "hit" -> 4; case "ride" -> 3; case "use", "move", "bolt" -> 2; default -> 0; };
        for (int k = 1; k < names; k++) if (!(p[0].equals("hit") && k == 2) && !p[k].equals("-1") && !world.b.contains(ent(p[k]))) return true;
        return false;
    }

    static void run(String[] p, String line) throws Exception {
        if (absent(p)) { out.println("absent"); return; }
        switch (p[0]) {
            case "case" -> { out.println(line); known.clear(); events.clear(); quiet = false; player = null; ticks = 0; Entities.players = 0; }
            // world <seed> <time> <difficulty> <chunk radius> <base height> <nether 0|1>
            case "world" -> {
                known.clear(); Entities.players = 0;
                Det.reset(77);
                Flat.radius = i(p[4]); Flat.height = i(p[5]);
                world = new MobWorld(Long.parseLong(p[1]), p[6].equals("1"));
                world.x.a(Long.parseLong(p[2]));
                world.q = i(p[3]);
            }
            case "fill" -> {
                for (int x = i(p[1]); x <= i(p[4]); x++) for (int y = i(p[2]); y <= i(p[5]); y++) for (int z = i(p[3]); z <= i(p[6]); z++)
                    Flat.put(x, y, z, i(p[7]), i(p[8]));
            }
            case "go" -> {
                world.v = world.flat; world.flat.finish(world);
                while (world.j()) { }
                world.k();
                world.u.clear(); world.a(new Ears());
                world.a(new br(0, 64, 0));
                long s = Long.parseLong(p[1]);
                Det.reset(s);
                world.r = new Random(s + 1);
                // A second word: the program goes on from the world before, with what it remembers.
                if (p.length < 3) { Field f = cq.class.getDeclaredField("b"); f.setAccessible(true); f.set(null, new HashSet<Object>()); }
            }
            case "player" -> { player = new MobPlayer(world, p.length > 4 ? p[4] : "Player"); player.Y = 1000000; player.c(d(p[1]), d(p[2]), d(p[3]), 0f, 0f); world.b(player); }
            // mob <Kind> x y z yaw [key=value ...]
            case "mob" -> {
                sn e = jc.a(p[1], world);
                for (int k = 6; k < p.length; k++) option(e, p[k]);
                e.c(d(p[2]), d(p[3]), d(p[4]), (float) d(p[5]), 0f);
                world.b(e);
            }
            case "opt" -> option(ent(p[1]), p[2]);
            case "tick" -> { int n = i(p[1]); for (int k = 0; k < n; k++) tick(); }
            // storm: rain and thunder at full strength from now on
            case "storm" -> { for (String n : new String[]{"i", "j", "k", "l"}) { Field f = fd.class.getDeclaredField(n); f.setAccessible(true); f.setFloat(world, 1f); } }
            case "quiet" -> quiet = p[1].equals("1");
            case "state" -> dump(false);
            // hit <mob> <damage> <attacker index or -1>
            case "hit" -> { String r = !world.b.contains(ent(p[1])) ? "gone" : "" + ent(p[1]).a(p[3].equals("-1") ? null : ent(p[3]), i(p[2])); out.println("hit " + r); flush(); }
            case "use" -> { // use <mob> <item> <count> <damage>
                player.c.a[0] = p[2].equals("0") ? null : new iz(i(p[2]), i(p[3]), i(p[4])); player.c.c = 0;
                boolean r = ent(p[1]).a((gs) player);
                iz s = player.c.a[0];
                out.println("use " + r + " " + (s == null || s.a <= 0 ? "none" : s.c + " " + s.a + " " + s.i())); flush();
            }
            case "ride" -> ent(p[1]).i(p[2].equals("-1") ? null : ent(p[2]));
            case "move" -> { sn e = ent(p[1]); e.c(d(p[2]), d(p[3]), d(p[4]), e.aS, e.aT); }
            // remote: from now on this is the world of a client on a server
            case "remote" -> { world.B = true; for (Object o : world.b) if (o instanceof ls && !(o instanceof gs)) ((ls) o).V = true; }
            // status <mob> <n>: what a server's packet does
            case "status" -> { ent(p[1]).a((byte) i(p[2])); dump(false); flush(); }
            case "bolt" -> { int q = world.q; world.q = 0; c b = new c(world, 0, 0, 0); world.q = q; ent(p[1]).a(b); flush(); }
            case "path" -> { // path <mob> x y z range
                dh r = world.a(ent(p[1]), i(p[2]), i(p[3]), i(p[4]), (float) d(p[5])); path(r); }
            case "pathto" -> path(world.a(ent(p[1]), ent(p[2]), (float) d(p[3])));
            case "canspawn" -> { ls e = (ls) ent(p[1]); out.println("canspawn " + e.d() + " " + rng(e.bs)); }
            case "spawn" -> { // spawn <hostile> <peaceful> <rounds>
                for (int k = 0; k < i(p[3]); k++) { world.k(); int n = cq.a(world, p[1].equals("1"), p[2].equals("1")); out.println("spawned " + n + " " + rng(world.r)); dump(true); events.clear(); world.v(); }
            }
            case "ambush" -> { boolean r = cq.a(world, world.d); out.println("ambush " + r + " " + rng(world.r)); dump(true); flush(); }
            // visit x z ...: a round with players at these places and no room for mobs, for the order alone
            case "visit" -> {
                List<Object> all = new ArrayList<Object>(world.d);
                world.d.clear();
                for (int k = 1; k < p.length; k += 2) { MobPlayer who = new MobPlayer(world, "p"); who.c(d(p[k]), 64, d(p[k + 1]), 0f, 0f); world.d.add(who); }
                full = true; cq.a(world, true, true); full = false;
                world.d.clear(); world.d.addAll(all);
                run(new String[]{"order"}, "order");
            }
            case "order" -> {
                Field f = cq.class.getDeclaredField("b"); f.setAccessible(true);
                StringBuilder s = new StringBuilder("order");
                for (Object o : (Set<?>) f.get(null)) s.append(' ').append(((yy) o).a).append(',').append(((yy) o).b);
                out.println(s);
            }
            case "clear" -> { for (Object o : new ArrayList<Object>(world.b)) if (!(o instanceof gs)) world.e((sn) o); world.v(); }
            case "spawner" -> { cy t = (cy) world.b(i(p[1]), i(p[2]), i(p[3])); t.a(p[4]); t.a = i(p[5]); }
            case "save" -> { nu n = new nu(); boolean r = ent(p[1]).c(n); out.println("save " + r + " " + nbt(n)); }
            case "reload" -> { nu n = new nu(); ent(p[1]).c(n); sn e = jc.a(n, world); world.b(e); }
            // math <seed> <n>: fold n angles and logarithms into one number each
            case "math" -> {
                Random r = new Random(Long.parseLong(p[1])); long angles = 0, logs = 0;
                for (int k = 0; k < i(p[2]); k++) {
                    double y = (r.nextDouble() - 0.5) * (1 << r.nextInt(30)), x = (r.nextDouble() - 0.5) * (1 << r.nextInt(30)), u = 1 - r.nextDouble();
                    angles = angles * 31 + Double.doubleToLongBits(Math.atan2(y, x)); logs = logs * 31 + Double.doubleToLongBits(StrictMath.log(k % 3 == 0 ? 1 - u * 1e-6 : u));
                }
                out.println("math " + Long.toHexString(angles) + " " + Long.toHexString(logs));
            }
            default -> throw new IllegalArgumentException(p[0]);
        }
    }

    static sn ent(String s) { return known.size() > i(s) ? known.get(i(s)) : refresh(i(s)); }
    static sn refresh(int k) { index(); return known.get(k); }
    static void index() { for (Object o : world.b) if (!known.contains(o)) known.add((sn) o); }
    static int idx(sn e) { return e == null ? -1 : known.indexOf(e); }

    static void option(sn e, String kv) throws Exception {
        String k = kv.substring(0, kv.indexOf('=')), v = kv.substring(kv.indexOf('=') + 1);
        switch (k) {
            case "size" -> ((uw) e).e(i(v));
            case "saddle" -> ((wh) e).a(v.equals("1"));
            case "powered" -> e.bD.b(17, Byte.valueOf((byte) i(v)));
            case "color" -> ((dl) e).e_(i(v));
            case "tame" -> { ((gi) e).d(true); ((gi) e).a(v); }
            case "sit" -> ((gi) e).b(v.equals("1"));
            case "angry" -> ((gi) e).c(v.equals("1"));
            case "health" -> ((ls) e).Y = i(v);
            case "fire" -> e.bv = i(v);
            case "age" -> ((ls) e).av = i(v);
            case "egg" -> ((ww) e).i = i(v);
            case "seed" -> e.bs = new Random(Long.parseLong(v));
            case "ground" -> e.aX = v.equals("1");
            default -> throw new IllegalArgumentException(k);
        }
    }

    static void tick() throws Exception {
        world.k();
        world.g();
        world.x.a(world.x.f() + 1);
        ticks++;
        dump(false);
        flush();
    }

    static void flush() {
        if (!quiet) for (String s : events) out.println(s);
        events.clear();
    }

    static void dump(boolean onlyNew) throws Exception {
        int before = known.size();
        index();
        out.println("t " + ticks + " " + rng(world.r) + " " + world.b.size());
        for (int k = 0; k < known.size(); k++) {
            sn e = known.get(k);
            if (!world.b.contains(e)) continue;
            boolean mob = e instanceof ls;
            if (!mob && k < before) continue; // drops and projectiles: only as they appear
            if (onlyNew && k < before) continue;
            StringBuilder s = new StringBuilder("e ").append(k).append(' ').append(name(e));
            for (double v : new double[]{e.aM, e.aN, e.aO, e.aP, e.aQ, e.aR}) s.append(' ').append(hx(v));
            s.append(' ').append(hx(e.aS)).append(' ').append(hx(e.aT));
            s.append(" hp=").append(mob ? ((ls) e).Y : 0).append(" fire=").append(e.bv).append(" air=").append(e.bz)
             .append(" fall=").append(hx(e.bk)).append(" gnd=").append(e.aX ? 1 : 0).append(" wet=").append(e.bx ? 1 : 0)
             .append(" ride=").append(idx(e.aH));
            if (e instanceof ls m && !(e instanceof gs)) {
                s.append(" hurt=").append(m.by).append('/').append(m.aa).append(" die=").append(m.ad).append(" atk=").append(m.ae).append(" age=").append(m.av)
                 .append(" body=").append(hx(m.H)).append(" in=").append(hx(m.aw)).append(',').append(hx(m.ax)).append(',').append(hx(m.ay)).append(" jump=").append(m.az ? 1 : 0)
                 .append(" look=").append(idx(m.Z())).append(" w=").append(hx(m.bg)).append(',').append(hx(m.bh));
                iz hand = m.r_();
                s.append(" hand=").append(hand == null ? "-" : hand.c + "," + hand.a + "," + hand.i());
                if (e instanceof ii c) {
                    s.append(" tgt=").append(idx(c.d));
                    Field f = ii.class.getDeclaredField("a"); f.setAccessible(true);
                    dh q = (dh) f.get(c);
                    if (q == null) s.append(" path=-");
                    else { Field pf = dh.class.getDeclaredField("c"); pf.setAccessible(true); s.append(" path=").append(pf.getInt(q)).append('/').append(q.a); }
                }
                extra(s, e);
            }
            if (e instanceof hl t) s.append(" item=").append(t.a.c).append(',').append(t.a.a).append(',').append(t.a.i()).append(" delay=").append(t.c);
            s.append(" rng=").append(rng(e.bs));
            out.println(s);
        }
    }

    static Object priv(Object o, String n) throws Exception { Field f = o.getClass().getDeclaredField(n); f.setAccessible(true); return f.get(o); }

    static void extra(StringBuilder s, sn e) throws Exception {
        if (e instanceof gb c) s.append(" fuse=").append(c.a).append(" swell=").append(c.bD.a(16)).append(" pow=").append(c.s() ? 1 : 0);
        else if (e instanceof uw c) s.append(" size=").append(c.v()).append(" squish=").append(hx(c.a)).append(" wait=").append(priv(c, "c"));
        else if (e instanceof ya c) s.append(" anger=").append(priv(c, "a")).append(" snd=").append(priv(c, "b"));
        else if (e instanceof wh c) s.append(" saddle=").append(c.v() ? 1 : 0);
        else if (e instanceof dl c) s.append(" color=").append(c.r()).append(" shorn=").append(c.s() ? 1 : 0);
        else if (e instanceof ww c) s.append(" egg=").append(c.i).append(" wing=").append(hx(c.b)).append(',').append(hx(c.c)).append(',').append(hx(c.h));
        else if (e instanceof bp c) s.append(" way=").append(hx(c.b)).append(',').append(hx(c.c)).append(',').append(hx(c.d)).append(" charge=").append(c.f).append(" cd=").append(c.a);
        else if (e instanceof xt c) s.append(" swim=").append(hx(c.g)).append(',').append(hx(c.i)).append(',').append(hx(c.a)).append(',').append(hx(c.c));
        else if (e instanceof gi c) s.append(" tame=").append(c.D() ? 1 : 0).append(" sit=").append(c.B() ? 1 : 0).append(" angry=").append(c.C() ? 1 : 0).append(" owner=").append(c.A().isEmpty() ? "-" : c.A()).append(" shake=").append(hx((Float) priv(c, "h"))).append(" beg=").append(hx((Float) priv(c, "b")));
    }

    static String name(sn e) { return e instanceof gs ? "Player" : e instanceof cf ? "Fireball" : jc.b(e); }
    static String hx(double v) { return Long.toHexString(Double.doubleToLongBits(v)); }
    static String hx(float v) { return Integer.toHexString(Float.floatToIntBits(v)); }
    static Field seedField;
    static String rng(Random r) throws Exception {
        if (seedField == null) { seedField = Random.class.getDeclaredField("seed"); seedField.setAccessible(true); }
        return Long.toHexString(((AtomicLong) seedField.get(r)).get());
    }

    static void path(dh p) throws Exception {
        if (p == null) { out.println("path none"); return; }
        Field f = dh.class.getDeclaredField("b"); f.setAccessible(true);
        StringBuilder s = new StringBuilder("path");
        for (d n : (d[]) f.get(p)) s.append(' ').append(n.a).append(',').append(n.b).append(',').append(n.c);
        out.println(s);
    }

    static String nbt(ij t) throws Exception {
        if (t instanceof nu) {
            TreeMap<String, String> m = new TreeMap<>();
            for (Object o : ((nu) t).c()) m.put(((ij) o).b(), nbt((ij) o));
            StringBuilder s = new StringBuilder("{");
            for (var e : m.entrySet()) s.append(s.length() > 1 ? "," : "").append(e.getKey()).append(':').append(e.getValue());
            return s.append('}').toString();
        }
        if (t instanceof sp l) { StringBuilder s = new StringBuilder("["); for (int k = 0; k < l.c(); k++) s.append(k > 0 ? "," : "").append(nbt(l.a(k))); return s.append(']').toString(); }
        if (t instanceof qp v) return v.a + "b";
        if (t instanceof ul v) return v.a + "s";
        if (t instanceof pp v) return v.a + "i";
        if (t instanceof mi v) return v.a + "l";
        if (t instanceof p v) return hx(v.a) + "f";
        if (t instanceof sz v) return hx(v.a) + "d";
        if (t instanceof xb v) return "\"" + v.a + "\"";
        return "?" + t.a();
    }

    /** Hears every sound and particle the world hands to its listeners. */
    static class Ears implements pm {
        public void a(int x, int y, int z) { }
        public void b(int a, int b, int c, int d, int e, int f) { }
        public void a(String n, double x, double y, double z, float v, float p) { if (n != null) events.add("S " + n + " " + hx(x) + " " + hx(y) + " " + hx(z) + " " + hx(v) + " " + hx(p)); }
        public void a(String n, double x, double y, double z, double a, double b, double c) { events.add("P " + n + " " + hx(x) + " " + hx(y) + " " + hx(z) + " " + hx(a) + " " + hx(b) + " " + hx(c)); }
        public void a(sn e) { }
        public void b(sn e) { }
        public void e() { }
        public void a(String s, int x, int y, int z) { }
        public void a(int x, int y, int z, ow t) { }
        public void a(gs p, int a, int b, int c, int d, int e) { }
    }
}

class Entities { static int players; }

class MobPlayer extends gs {
    MobPlayer(fd w, String name) { super(w); l = name; }
    public void v() { }
}

/** Never touches the disk. */
class NoSave implements wt {
    public ei c() { return null; }
    public void b() { }
    public bf a(xa x) { return null; }
    public void a(ei a, List b) { }
    public void a(ei a) { }
    public File a(String s) { return null; }
}

class MobWorld extends fd {
    Flat flat;
    MobWorld(long seed, boolean nether) { super(new NoSave(), "w", xa.a(nether ? -1 : 0), seed); }
    protected cl b() { flat = new Flat(this); return flat; }
    public int b(Class kind) { return MobsOracle.full ? 1 << 20 : super.b(kind); }
}

/** Flat ground plus whatever `fill` put on top, inside a square of chunks. Everything outside is empty and absent. */
class Flat implements cl {
    static int radius, height;
    static Map<Long, lm> chunks;
    static boolean ready;
    final lm blank;

    Flat(fd w) {
        ready = false; chunks = new HashMap<>();
        blank = new lm(w, new byte[32768], 0, 0);
        for (int cx = -radius; cx <= radius; cx++) for (int cz = -radius; cz <= radius; cz++) {
            byte[] b = new byte[32768];
            for (int x = 0; x < 16; x++) for (int z = 0; z < 16; z++) for (int y = 0; y < height; y++)
                b[x << 11 | z << 7 | y] = (byte) (y == 0 ? 7 : y < height - 4 ? 1 : y < height - 1 ? 3 : 2);
            lm c = new lm(w, b, cx, cz); c.n = true;
            chunks.put(key(cx, cz), c);
        }
    }
    static long key(int x, int z) { return (long) x << 32 | z & 0xffffffffL; }
    static void put(int x, int y, int z, int id, int meta) {
        lm c = chunks.get(key(x >> 4, z >> 4));
        c.b[(x & 15) << 11 | (z & 15) << 7 | y] = (byte) id;
        c.e.a(x & 15, y, z & 15, meta);
    }
    void finish(fd w) {
        ready = true;
        for (int cx = -radius; cx <= radius; cx++) for (int cz = -radius; cz <= radius; cz++) {
            lm c = chunks.get(key(cx, cz));
            c.c();
            // Block light sources are normally announced when the block is placed.
            for (int x = 0; x < 16; x++) for (int z = 0; z < 16; z++) for (int y = 0; y < 128; y++)
                if (uu.s[c.b[x << 11 | z << 7 | y] & 255] > 0) {
                    int wx = cx * 16 + x, wz = cz * 16 + z;
                    w.a(eb.b, wx, y, wz, wx, y, wz);
                }
        }
    }
    public boolean a(int x, int z) { return ready && chunks.containsKey(key(x, z)); }
    public lm b(int x, int z) { lm c = ready ? chunks.get(key(x, z)) : null; return c == null ? blank : c; }
    public lm c(int x, int z) { return b(x, z); }
    public void a(cl p, int x, int z) { }
    public boolean a(boolean all, yb p) { return true; }
    public boolean a() { return false; }
    public boolean b() { return true; }
    public String c() { return "flat"; }
}
