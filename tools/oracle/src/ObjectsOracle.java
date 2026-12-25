import java.io.*;
import java.util.*;

/**
 * Runs the real non-living entities, explosions and paintings in an empty in-memory world.
 * Cases come on stdin (see tools/objects_cases.py); output is one JSON line per tick.
 * Doubles are printed as raw bits so the comparison is exact. Run through DetLoader.
 */
public class ObjectsOracle {
    /** 16x16 chunks of air around the origin; nothing is generated, loaded or saved. */
    static class VoidChunks implements cl {
        final Map<Long, lm> chunks = new HashMap<>();
        fd world;
        public boolean a(int x, int z) { return x >= ox - 8 && x < ox + 8 && z >= oz - 8 && z < oz + 8; }
        public lm b(int x, int z) {
            return chunks.computeIfAbsent(((long) x << 32) ^ (z & 0xffffffffL), k -> new lm(world, new byte[32768], x, z));
        }
        public lm c(int x, int z) { return b(x, z); }
        public void a(cl c, int x, int z) {}
        public boolean a(boolean all, yb progress) { return true; }
        public boolean a() { return false; }
        public boolean b() { return false; }
        public String c() { return "void"; }
    }

    static class NoSave implements wt {
        public ei c() { return null; }
        public void b() {}
        public bf a(xa p) { return null; }
        public void a(ei i, List l) {}
        public void a(ei i) {}
        public File a(String s) { return null; }
    }

    static class TestWorld extends fd {
        TestWorld() { super(new NoSave(), "t", 0L, new rh()); }
        protected cl b() { VoidChunks v = new VoidChunks(); v.world = this; return v; }
        protected void c() {}
        void put(int x, int y, int z, int id, int meta) {
            lm c = this.c(x >> 4, z >> 4);
            c.b[(x & 15) << 11 | (z & 15) << 7 | y] = (byte) id;
            c.e.a(x & 15, y, z & 15, meta);
        }
    }

    static class Player extends gs {
        Player(fd w) { super(w); l = "p"; }
        public void v() {}
    }

    /** Records sounds and particles as text in call order. */
    static class Listener implements pm {
        final List<String> sounds = new ArrayList<>();
        int particles; long hash; StringBuilder text;
        public void a(int x, int y, int z) {}
        public void b(int a, int b, int c, int d, int e, int f) {}
        public void a(String n, double x, double y, double z, float v, float p) {
            if (n == null) return; // A squid is hurt: the sound system plays nothing.
            sounds.add("[\"" + n + "\"," + d(x) + "," + d(y) + "," + d(z) + "," + f(v) + "," + f(p) + "]");
        }
        public void a(String n, double x, double y, double z, double vx, double vy, double vz) {
            particles++;
            if (text != null) text.append(",[\"" + n + "\"," + d(x) + "," + d(y) + "," + d(z) + "," + d(vx) + "," + d(vy) + "," + d(vz) + "]");
            for (char ch : n.toCharArray()) mix(ch);
            for (double q : new double[]{x, y, z, vx, vy, vz}) mix(Double.doubleToLongBits(q));
        }
        void mix(long v) { hash = (hash ^ v) * 1099511628211L; hash ^= hash >>> 29; }
        public void a(sn e) {} public void b(sn e) {} public void e() {}
        public void a(String s, int x, int y, int z) { sounds.add("[\"record\",\"" + s + "\"," + x + "," + y + "," + z + "]"); }
        public void a(int x, int y, int z, ow t) {}
        public void a(gs p, int a, int b, int c, int d, int e) { sounds.add("[\"aux\"," + (p != null) + "," + a + "," + b + "," + c + "," + d + "," + e + "]"); }
    }

    static String d(double v) { return "\"" + Long.toHexString(Double.doubleToLongBits(v)) + "\""; }
    static String f(float v) { return "\"f" + Integer.toHexString(Float.floatToIntBits(v)) + "\""; }

    static TestWorld w;
    static Listener log;
    static String name;
    static List<sn> refs;
    static byte[][] before;
    /** The chunk in the middle of the scene. */
    static int ox, oz;

    static Object get(Object o, Class<?> c, String field) {
        try { var x = c.getDeclaredField(field); x.setAccessible(true); return x.get(o); }
        catch (Exception e) { throw new RuntimeException(e); }
    }
    static void set(Object o, Class<?> c, String field, Object v) {
        try { var x = c.getDeclaredField(field); x.setAccessible(true); x.set(o, v); }
        catch (Exception e) { throw new RuntimeException(e); }
    }
    static int ref(sn e) { return e == null ? -1 : refs.indexOf(e); }

    /** Kind name and the fields that only this kind has. */
    static String kind(sn e) {
        if (e instanceof hl i) return "\"item\"," + i.a.c + "," + i.a.a + "," + i.a.i() + "," + i.b + "," + i.c + "," + get(i, hl.class, "f");
        if (e instanceof sl a) return "\"arrow\"," + get(a, sl.class, "i") + "," + get(a, sl.class, "j") + "," + get(a, sl.class, "k") + "," + a.b + "," + get(a, sl.class, "d") + "," + get(a, sl.class, "e") + "," + get(a, sl.class, "f");
        if (e instanceof by) return "\"snowball\"," + get(e, by.class, "i");
        if (e instanceof vv) return "\"egg\"," + get(e, vv.class, "i");
        if (e instanceof cf b) return "\"fireball\"," + d(b.c) + "," + d(b.d) + "," + d(b.e) + "," + get(b, cf.class, "l");
        if (e instanceof qw t) return "\"tnt\"," + t.a;
        if (e instanceof ju s) return "\"falling\"," + s.a + "," + s.b;
        if (e instanceof fz b) return "\"boat\"," + b.a + "," + b.b + "," + b.c;
        if (e instanceof yl c) return "\"cart\"," + c.d + "," + c.a + "," + c.b + "," + c.c + "," + c.e + "," + d(c.f) + "," + d(c.g);
        if (e instanceof qv p) return "\"painting\",\"" + p.e.A + "\"," + p.a + "," + p.b + "," + p.c + "," + p.d;
        if (e instanceof lx h) return "\"hook\"," + get(h, lx.class, "h") + "," + get(h, lx.class, "j") + "," + get(h, lx.class, "k") + "," + ref(h.c);
        if (e instanceof c b) return "\"bolt\"," + get(b, c.class, "b") + "," + get(b, c.class, "c") + ",\"" + b.a + "\"";
        if (e instanceof gs p) return "\"player\"," + p.Y;
        if (e instanceof ls m) return "\"mob\",\"" + jc.b(m) + "\"," + m.Y;
        return "\"" + e.getClass().getName() + "\"";
    }

    static String entity(sn e) {
        return "[" + kind(e) + "," + ref(e) + "," + e.be + "," + d(e.aM) + "," + d(e.aN) + "," + d(e.aO) + "," + d(e.aP) + "," + d(e.aQ) + "," + d(e.aR)
            + "," + f(e.aS) + "," + f(e.aT) + "," + e.aX + "," + e.aY + "," + e.bv + "," + f(e.bk) + "," + ref(e.aH) + "," + ref(e.aG) + "]";
    }

    static byte[][] snapshot() {
        byte[][] out = new byte[16][];
        for (int i = 0; i < 16; i++) {
            lm c = w.c(ox + i % 4 - 2, oz + i / 4 - 2);
            out[i] = Arrays.copyOf(c.b, 65536);
            for (int j = 0; j < 32768; j++) out[i][32768 + j] = (byte) c.e.a(j >> 11, j & 127, j >> 7 & 15);
        }
        return out;
    }

    static void report(int tick) {
        StringBuilder s = new StringBuilder("{\"case\":\"" + name + "\",\"tick\":" + tick + ",\"ents\":[");
        String sep = "";
        for (Object o : w.b) { s.append(sep).append(entity((sn) o)); sep = ","; }
        for (Object o : w.e) { s.append(sep).append(entity((sn) o)); sep = ","; }
        s.append("],\"sounds\":[").append(String.join(",", log.sounds)).append("],\"particles\":[").append(log.particles)
            .append(",\"").append(Long.toHexString(log.hash)).append('"').append(log.text == null ? "" : log.text).append("],\"blocks\":[");
        byte[][] now = snapshot();
        sep = "";
        for (int i = 0; i < 16; i++) for (int j = 0; j < 32768; j++)
            if (now[i][j] != before[i][j] || now[i][32768 + j] != before[i][32768 + j]) {
                int x = (ox + i % 4 - 2) * 16 + (j >> 11), z = (oz + i / 4 - 2) * 16 + (j >> 7 & 15);
                s.append(sep).append("[" + x + "," + (j & 127) + "," + z + "," + (now[i][j] & 255) + "," + now[i][32768 + j] + "]"); sep = ",";
            }
        before = now;
        System.out.println(s.append("],\"me\":").append(UsingOracle.state()).append("}"));
        log.sounds.clear(); log.particles = 0; log.hash = 0;
        if (log.text != null) log.text.setLength(0);
    }

    static double[] nums(String[] p, int from) {
        double[] r = new double[p.length - from];
        for (int i = from; i < p.length; i++) r[i - from] = Double.parseDouble(p[i]);
        return r;
    }

    static ls living(int i) { return i < 0 ? null : (ls) refs.get(i); }

    /** `e kind x y z mx my mz yaw pitch seed extra..`: kind made by its position constructor, then overridden. */
    static void entity(String[] p) {
        double[] a = nums(p, 2);
        double x = a[0], y = a[1], z = a[2];
        int k = 9;
        sn e = switch (p[1]) {
            case "item" -> new hl(w, x, y, z, new iz((int) a[k], (int) a[k + 1], (int) a[k + 2]));
            case "arrow" -> new sl(w, x, y, z);
            case "snowball" -> new by(w, x, y, z);
            case "egg" -> new vv(w, x, y, z);
            case "fireball" -> new cf(w, x, y, z, a[k], a[k + 1], a[k + 2]);
            case "tnt" -> { qw t = new qw(w, x, y, z); t.a = (int) a[k]; yield t; }
            case "falling" -> new ju(w, x, y, z, (int) a[k]);
            case "boat" -> new fz(w, x, y, z);
            case "cart" -> { yl c = new yl(w, x, y, z, (int) a[k]); c.e = (int) a[k + 1]; c.f = a[k + 2]; c.g = a[k + 3]; yield c; }
            case "me" -> { gs q = UsingOracle.join(w); q.e(x, y, z); yield q; }
            case "player" -> { Player q = new Player(w); q.e(x, y, z); yield q; }
            default -> { sn m = jc.a(p[1].replace("mob:", ""), w); m.e(x, y, z); yield m; }
        };
        e.aP = a[3]; e.aQ = a[4]; e.aR = a[5];
        e.aS = e.aU = (float) a[6]; e.aT = e.aV = (float) a[7];
        e.bs = new Random((long) a[8]);
        add(e);
    }

    static void add(sn e) { refs.add(e); w.b(e); }

    /** Has the entity a command refers to left the world? Such commands do nothing. */
    static boolean gone(String ref) { sn e = refs.get(Integer.parseInt(ref)); return e == null || e.be; }

    static void run(String[] p) {
        if (p[0].equals("shoot") && gone(p[2])) { refs.add(null); return; }
        if (Set.of("moveto", "motion", "reel").contains(p[0]) && gone(p[1])) return;
        if (p[0].equals("strike") && (gone(p[1]) || gone(p[3]))) return;
        switch (p[0]) {
            case "case" -> {
                name = p[1];
                long seed = Long.parseLong(p[2]);
                ox = oz = 0;
                Det.reset(seed);
                w = new TestWorld();
                log = new Listener();
                w.a(log);
                w.r = new Random(seed);
                w.q = 2;
                Det.reset(seed);
                refs = new ArrayList<>();
                UsingOracle.reset(seed);
            }
            case "origin" -> { ox = Integer.parseInt(p[1]); oz = Integer.parseInt(p[2]); }
            case "fill" -> {
                double[] a = nums(p, 1);
                for (int x = (int) a[0]; x <= a[3]; x++) for (int y = (int) a[1]; y <= a[4]; y++) for (int z = (int) a[2]; z <= a[5]; z++)
                    w.put(x, y, z, (int) a[6], (int) a[7]);
            }
            case "b" -> { double[] a = nums(p, 1); w.put((int) a[0], (int) a[1], (int) a[2], (int) a[3], (int) a[4]); }
            // Set a block as the game does, with its tile entity and the neighbours told.
            case "set" -> { UsingOracle.turn(); double[] a = nums(p, 1); w.b((int) a[0], (int) a[1], (int) a[2], (int) a[3], (int) a[4]); }
            case "ready" -> {
                for (int i = 0; i < 16; i++) w.c(ox + i % 4 - 2, oz + i / 4 - 2).c();
                before = snapshot();
            }
            case "e" -> entity(p);
            // rod in hand of a player
            case "hold" -> { gs q = (gs) refs.get(Integer.parseInt(p[1])); q.c.a[q.c.c] = new iz(Integer.parseInt(p[2]), 1, 0); }
            // kind shooter [aim x y z]
            case "shoot" -> {
                ls by = living(Integer.parseInt(p[2]));
                double[] a = nums(p, 3);
                add(switch (p[1]) {
                    case "arrow" -> new sl(w, by);
                    case "snowball" -> new by(w, by);
                    case "egg" -> new vv(w, by);
                    case "hook" -> new lx(w, (gs) by);
                    default -> new cf(w, by, a[0], a[1], a[2]);
                });
            }
            case "ride" -> refs.get(Integer.parseInt(p[1])).i(refs.get(Integer.parseInt(p[2])));
            case "hit" -> refs.get(Integer.parseInt(p[1])).a((sn) null, Integer.parseInt(p[2]));
            case "strike" -> refs.get(Integer.parseInt(p[1])).a(refs.get(Integer.parseInt(p[3])), Integer.parseInt(p[2]));
            // What a client does with the server's packets.
            case "remote" -> set(w, fd.class, "B", true);
            case "moveto" -> { double[] a = nums(p, 2); refs.get(Integer.parseInt(p[1])).a(a[0], a[1], a[2], (float) a[3], (float) a[4], (int) a[5]); }
            case "motion" -> { double[] a = nums(p, 2); refs.get(Integer.parseInt(p[1])).a(a[0], a[1], a[2]); }
            case "health" -> ((ls) refs.get(Integer.parseInt(p[1]))).Y = Integer.parseInt(p[2]);
            case "use" -> { sn at = refs.get(Integer.parseInt(p[1])); if (w.b.contains(at)) at.a((gs) refs.get(Integer.parseInt(p[2]))); }  // nobody can reach what has left the world
            case "touch" -> { sn at = refs.get(Integer.parseInt(p[1])); if (w.b.contains(at)) at.b((gs) refs.get(Integer.parseInt(p[2]))); }
            case "push" -> { double[] a = nums(p, 2); refs.get(Integer.parseInt(p[1])).d(a[0], a[1], a[2]); }
            case "reel" -> System.out.println("{\"case\":\"" + name + "\",\"reel\":" + ((lx) refs.get(Integer.parseInt(p[1]))).k() + "}");
            case "painting" -> {
                double[] a = nums(p, 1);
                qv q = new qv(w, (int) a[0], (int) a[1], (int) a[2], (int) a[3]);
                boolean ok = q.k();
                refs.add(q);
                if (ok) w.b((sn) q);
                System.out.println("{\"case\":\"" + name + "\",\"painting\":" + entity(q) + ",\"ok\":" + ok + "}");
            }
            case "bolt" -> { double[] a = nums(p, 1); c b = new c(w, a[0], a[1], a[2]); refs.add(b); w.a((sn) b); }
            case "boom" -> { double[] a = nums(p, 1); w.a(null, a[0], a[1], a[2], (float) a[3], a[4] != 0); }
            case "run" -> {
                int n = Integer.parseInt(p[1]);
                for (int t = 0; t < n; t++) { if (UsingOracle.me != null) UsingOracle.turn(); w.g(); report(t); }
            }
            case "report" -> report(-1);
            // The next unseeded seed: equal on both sides only if equally many were drawn so far.
            case "peek" -> System.out.println("{\"case\":\"" + name + "\",\"seed\":\"" + Det.seed() + "\"}");
            // List every particle instead of hashing them (for debugging).
            case "particles" -> log.text = new StringBuilder();
            default -> UsingOracle.run(p);
        }
    }

    static final String WARM_UP = """
        case warmup 1
        fill -5 60 -5 5 63 5 1 0
        fill 2 64 -5 2 66 5 46 0
        ready
        e player 0 66 0 0 0 0 0 0 1
        e item 0 65 0 0 0 0 0 0 1 1 1 0
        e boat 0 65 0 0 0 0 0 0 1
        e cart 0 65 0 0 0 0 0 0 1 1 0 0 0
        e falling 0.5 65 0.5 0 0 0 0 0 1 12
        shoot arrow 0
        shoot snowball 0
        shoot egg 0
        shoot fireball 0 1 0 0
        shoot hook 0
        painting 2 65 0 1
        bolt 0 64 0
        boom 0 65 0 4 1
        run 30
        case warmup 1
        fill -5 60 -5 5 63 5 1 0
        b 0 64 2 54 0
        ready
        e me 0.5 65.62 0.5 0 0 0 0 40 1
        run 2
        give 0 323 9 0
        click r
        run 1
        close
        look 0 -80
        click l
        click r
        look 0 30
        click r
        slot 1 0 0
        close
        drop
        run 3""";

    public static void main(String[] args) throws Exception {
        PrintStream out = new PrintStream(new FileOutputStream(FileDescriptor.out), false, "UTF-8");
        System.setOut(new PrintStream(new BufferedOutputStream(out, 1 << 20), false));
        if (args.length > 0 && args[0].equals("trig")) {
            Random r = new Random(1);
            for (int i = 0; i < 200000; i++) {
                double y = (r.nextDouble() - 0.5) * 4.0, x = (r.nextDouble() - 0.5) * 4.0;
                double a = (double) ((r.nextFloat() - 0.5F) * 720.0F) * Math.PI / 180.0;
                System.out.println(Long.toHexString(Double.doubleToLongBits(Math.atan2(y, x))) + " " + Long.toHexString(Double.doubleToLongBits(Math.sin(a)))
                    + " " + Long.toHexString(Double.doubleToLongBits(Math.cos(a))));
            }
            System.out.flush();
            return;
        }
        // The game's own order: blocks, items, achievements.
        Object warm = uu.m; warm = gm.c; warm = ep.f;
        // Some classes draw a random number the first time they are used. Get that over with.
        PrintStream real = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        for (String line : WARM_UP.split("\n")) run(line.trim().split("\\s+"));
        System.setOut(real);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            line = line.trim();
            if (!line.isEmpty()) run(line.split("\\s+"));
        }
        System.out.flush();
    }
}
