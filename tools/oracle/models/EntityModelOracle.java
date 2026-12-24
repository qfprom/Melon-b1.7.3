import java.awt.image.BufferedImage;
import java.io.*;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.net.URLDecoder;
import java.util.*;
import org.lwjgl.opengl.GL11;

/**
 * Runs Beta's own entity, tile entity, item and first-person renderers without a window. Reads one case per line,
 * "kind key=value ...", and prints one JSON object per case with everything that was drawn.
 *
 * Keys starting with "set." assign a field of the drawn object by its obfuscated name, "w." a data watcher entry
 * (b = byte, i = int prefix).
 */
public class EntityModelOracle {
    static sun.misc.Unsafe unsafe;
    static FakeWorld world;
    static FakeTextures textures;
    static FakeMinecraft mc;
    static sj font;
    static ra hand;
    static Map<String, String> args;

    /** Deterministic blocks and light, so that both sides agree without exchanging a world. */
    static int hash(int x, int y, int z) {
        int h = x * 73856093 ^ y * 19349663 ^ z * 83492791;
        return h ^ h >>> 13;
    }

    public static class FakeWorld extends fd {
        int fixedId = -1, meta;
        int[] fixedAt = {0, 0, 0};
        iu map;
        FakeWorld() { super(null, null, 0L); }
        public int a(int x, int y, int z) {
            if (fixedId >= 0 && x == fixedAt[0] && y == fixedAt[1] && z == fixedAt[2]) return fixedId;
            int k = hash(x, y, z) & 3;
            return k == 0 ? 0 : k == 1 ? 20 : 1;
        }
        public int e(int x, int y, int z) { return meta; }
        public int n(int x, int y, int z) { return hash(x, y, z) >>> 4 & 15; }
        public float c(int x, int y, int z) { return (hash(x, y, z) >>> 8 & 255) / 255f; }
        public float a(int x, int y, int z, int min) { return c(x, y, z); }
        public boolean a(int a, int b, int c, int d, int e, int f) { return true; }
        public br u() { return new br(0, 64, 0); }
        public hm a(Class c, String name) { return map; }
        public void a(int x, int y, int z, ow t) { }
    }

    public static class FakeTextures extends ji {
        Map<String, Integer> ids;
        String nextUpload;
        int[] uploaded;
        FakeTextures() { super(null, null); }
        int id(String name) {
            Integer i = ids.get(name);
            if (i == null) {
                ids.put(name, i = ids.size() + 1);
                GL11.textureNames.put(i, name.startsWith("/") ? name.substring(1) : name);
            }
            return i;
        }
        public int b(String name) { return id(name); }
        /** Downloaded skins and capes: names starting with "skin/" count as loaded. */
        public int a(String url, String fallback) { return url != null && url.startsWith("skin/") ? id(url) : fallback == null ? -1 : id(fallback); }
        public int a(BufferedImage img) { return id(nextUpload); }
        public void a(int[] px, int w, int h, int id) { uploaded = px.clone(); }
    }

    public static class FakeMinecraft extends net.minecraft.client.Minecraft {
        FakeMinecraft() { super(null, null, null, 0, 0, false); }
        public void a(mh e) { }
    }

    /** A cart whose track is given instead of looked up. */
    public static class TrackCart extends yl {
        bt here, ahead, behind;
        public TrackCart(fd w) { super(w); }
        public bt i(double x, double y, double z) { return here; }
        public bt a(double x, double y, double z, double off) { return off > 0 ? ahead : behind; }
    }

    static String str(String k, String d) throws Exception { String v = args.get(k); return v == null ? d : URLDecoder.decode(v, "UTF-8"); }
    static double[] nums(String k) { String[] p = args.get(k).split(","); double[] r = new double[p.length]; for (int i = 0; i < r.length; i++) r[i] = Double.parseDouble(p[i]); return r; }
    static float num(String k, float d) { return args.containsKey(k) ? Float.parseFloat(args.get(k)) : d; }
    static boolean flag(String k) { return "1".equals(args.get(k)); }
    static iz stack(String k) {
        if (!args.containsKey(k)) return null;
        String[] p = args.get(k).split(":");
        return new iz(Integer.parseInt(p[0]), p.length > 2 ? Integer.parseInt(p[2]) : 1, Integer.parseInt(p[1]));
    }

    static Field field(Class<?> c, String name) throws Exception {
        for (; c != null; c = c.getSuperclass()) {
            try {
                Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                return f;
            } catch (NoSuchFieldException e) { }
        }
        throw new NoSuchFieldException(name);
    }

    static void assign(Object o, String name, String v) throws Exception {
        Field f = field(o.getClass(), name);
        Class<?> t = f.getType();
        if (t == int.class) f.setInt(o, Integer.parseInt(v));
        else if (t == long.class) f.setLong(o, Long.parseLong(v));
        else if (t == float.class) f.setFloat(o, Float.parseFloat(v));
        else if (t == double.class) f.setDouble(o, Double.parseDouble(v));
        else if (t == boolean.class) f.setBoolean(o, v.equals("1"));
        else if (t == String.class) f.set(o, URLDecoder.decode(v, "UTF-8"));
        else throw new IllegalArgumentException(name + ": " + t);
    }

    static void assignAll(Object o) throws Exception {
        for (Map.Entry<String, String> e : args.entrySet()) if (e.getKey().startsWith("set.")) assign(o, e.getKey().substring(4), e.getValue());
    }

    static sn make(String cls) throws Exception {
        if (cls.equals("dc")) {
            dc p = new dc(mc, world, new gr("local", ""), 0);
            p.a = new uo();
            return p;
        }
        if (cls.equals("xz")) return new xz(world, str("name", "someone"));
        if (cls.equals("c")) return new c(world, 0, 0, 0);
        if (cls.equals("generic")) return new ls(world) { public void b(nu n) { } public void a(nu n) { } };
        if (cls.equals("cart")) return new TrackCart(world);
        return (sn) Class.forName(cls).getConstructor(fd.class).newInstance(world);
    }

    static sn entity() throws Exception {
        sn e = make(args.get("class"));
        if (args.containsKey("size")) ((uw) e).e(Integer.parseInt(args.get("size")));
        if (args.containsKey("yoff")) e.bf = num("yoff", 0);
        if (args.containsKey("painting")) {
            qv q = (qv) e;
            q.e = iq.values()[Integer.parseInt(args.get("painting"))];
            q.a = Integer.parseInt(args.get("direction"));
        }
        if (args.containsKey("fallingBlock")) { e = new ju(world, 0, 0, 0, Integer.parseInt(args.get("fallingBlock"))); }
        if (args.containsKey("stack")) ((hl) e).a = stack("stack");
        double[] p = nums("pos");
        e.e(p[3], p[4], p[5]);
        e.aJ = e.bl = p[0]; e.aK = e.bm = p[1]; e.aL = e.bn = p[2];
        for (Map.Entry<String, String> a : args.entrySet()) {
            if (!a.getKey().startsWith("w.")) continue;
            int slot = Integer.parseInt(a.getKey().substring(2)), v = Integer.parseInt(a.getValue().substring(1));
            e.ad().b(slot, a.getValue().charAt(0) == 'b' ? (Object) (byte) v : (Object) v);
        }
        assignAll(e);
        if (e instanceof gs) {
            gs g = (gs) e;
            g.c.a[0] = stack("held");
            for (int i = 0; i < 4; i++) g.c.b[i] = stack("armor" + i);
            if (flag("fishing")) g.D = new lx(world);
            if (args.containsKey("bed")) { g.v = new br(1, 2, 3); world.meta = Integer.parseInt(args.get("bed")); }
            if (g instanceof dc) ((dc) g).a.e = flag("sneak");
        }
        if (e instanceof TrackCart && args.containsKey("track")) {
            double[] t = nums("track");
            TrackCart c = (TrackCart) e;
            c.here = bt.a(t[0], t[1], t[2]);
            if (flag("ahead")) c.ahead = bt.a(t[3], t[4], t[5]);
            if (flag("behind")) c.behind = bt.a(t[6], t[7], t[8]);
        }
        return e;
    }

    static void view() throws Exception {
        th r = th.a;
        r.e = textures; r.f = hand; r.g = world; r.k = mc.z;
        field(th.class, "p").set(r, font);
        r.i = num("vyaw", 0); r.j = num("vpitch", 0);
        double[] c = args.containsKey("cam") ? nums("cam") : new double[3];
        th.b = ll.b = r.l = c[0]; th.c = ll.c = r.m = c[1]; th.d = ll.d = r.n = c[2];
        mc.z.j = flag("shadows");
        mc.z.A = flag("third");
        ls v = new xz(world, "viewer");
        double[] at = args.containsKey("viewer") ? nums("viewer") : c;
        v.e(at[0], at[1], at[2]);
        r.h = v;
        ll t = ll.a;
        t.e = textures; t.g = v;
        field(ll.class, "n").set(t, font);
        t.a(world);
        t.j = c[0]; t.k = c[1]; t.l = c[2];
    }

    static String draws() {
        StringBuilder s = new StringBuilder("[");
        for (GL11.Draw d : GL11.draws) {
            if (d.vert.length == 0) continue;
            if (s.length() > 1) s.append(',');
            s.append("[\"").append(d.state).append("\",").append(d.mode).append(",[");
            for (int i = 0; i < d.vert.length; i++) {
                if (i > 0) s.append(',');
                if (Double.isNaN(d.vert[i]) || Double.isInfinite(d.vert[i])) throw new IllegalStateException("not a number in " + args);
                s.append(d.vert[i] == Math.rint(d.vert[i]) ? Long.toString((long) d.vert[i]) : Double.toString(d.vert[i]));
            }
            s.append("]]");
        }
        return s.append(']').toString();
    }

    static String body(sn e, float pt) {
        return ",\"light\":" + e.a(pt) + ",\"width\":" + e.bg + ",\"height\":" + e.bh + ",\"yoff\":" + e.bf + ",\"feet\":" + (float) (e.aN - e.aW.b);
    }

    static void callHand(String name, Class<?>[] types, Object... a) throws Exception {
        Method m = ra.class.getDeclaredMethod(name, types);
        m.setAccessible(true);
        m.invoke(hand, a);
    }

    /** Armour models keep the swing and riding state of whoever wore them last; start from a fresh game. */
    static void freshArmor(sn e) throws Exception {
        for (String f : new String[]{"g", "h"}) {
            ko armor = (ko) field(ds.class, f).get(th.a.a(e));
            armor.m = 0;
            armor.n = false;
        }
        field(gv.class, "f").set(th.a.a(e), null);
    }

    static String run(String kind) throws Exception {
        float pt = num("pt", 1);
        world.fixedId = -1;
        world.meta = 0;
        view();
        if (kind.equals("entity")) {
            sn e = entity();
            if (flag("angler")) {
                gs p = (gs) make("dc");
                double[] a = nums("apos"), y = nums("ayaw"), i = nums("apitch"), b = nums("abody"), w = nums("aswing");
                p.e(a[3], a[4], a[5]);
                p.aJ = a[0]; p.aK = a[1]; p.aL = a[2];
                p.aU = (float) y[0]; p.aS = (float) y[1]; p.aV = (float) i[0]; p.aT = (float) i[1];
                p.I = (float) b[0]; p.H = (float) b[1]; p.W = (float) w[0]; p.X = (float) w[1];
                ((lx) e).b = p;
            }
            if (e instanceof dc) th.a.h = (ls) e;
            if (e instanceof gs) freshArmor(e);
            // Whoever was drawn before leaves his pose in the armour models: another player, or this one in the last frame.
            if (e instanceof gs) {
                gs g = (gs) e;
                iz[] armor = g.c.b.clone();
                float w = g.W, x = g.X;
                byte flags = e.ad().a(0);
                if (flag("other")) {
                    for (int i = 0; i < 4; i++) g.c.b[i] = stack("other" + i);
                    double[] swing = nums("otherswing");
                    g.W = (float) swing[0];
                    g.X = (float) swing[1];
                    e.ad().b(0, (Object) (byte) (flags & ~4 | (flag("otherriding") ? 4 : 0)));
                }
                GL11.reset();
                u.b();
                th.a.a(e, pt);
                System.arraycopy(armor, 0, g.c.b, 0, 4);
                g.W = w;
                g.X = x;
                e.ad().b(0, (Object) flags);
            }
            GL11.reset();
            u.b();
            th.a.a(e, pt);
            return body(e, pt);
        }
        if (kind.equals("figure")) {
            // The inventory screen itself, without the constructor, which counts an achievement.
            dc p = (dc) entity();
            mc.h = p;
            th.a.a(world, textures, font, p, mc.z, pt);
            ue screen = (ue) unsafe.allocateInstance(ue.class);
            field(da.class, "b").set(screen, mc);
            screen.c = Integer.parseInt(args.get("w"));
            screen.d = Integer.parseInt(args.get("h"));
            field(id.class, "a").setInt(screen, 176);
            field(id.class, "i").setInt(screen, 166);
            field(ue.class, "l").setFloat(screen, num("mx", 0));
            field(ue.class, "m").setFloat(screen, num("my", 0));
            Method window = ue.class.getDeclaredMethod("a", float.class);
            window.setAccessible(true);
            freshArmor(p);
            for (int pass = 0; pass < 2; pass++) {
                GL11.reset();
                GL11.glDisable(2896);
                GL11.glDisable(2903);
                window.invoke(screen, pt);
            }
            // The picture of the window is the GUI harness's business.
            if (!GL11.draws.get(0).state.contains("gui/inventory")) throw new IllegalStateException("no window");
            GL11.draws.remove(0);
            return "";
        }
        if (kind.equals("sign")) {
            double[] p = nums("tile");
            yk s = new yk();
            s.d = world; s.e = (int) p[0]; s.f = (int) p[1]; s.g = (int) p[2];
            world.fixedId = Integer.parseInt(args.get("id"));
            world.fixedAt = new int[]{s.e, s.f, s.g};
            world.meta = Integer.parseInt(args.get("meta"));
            for (int i = 0; i < 4; i++) s.a[i] = str("line" + i, "");
            s.b = Integer.parseInt(args.get("editing"));
            GL11.reset();
            u.b();
            ll.a.a(s, pt);
            return ",\"light\":" + world.c(s.e, s.f, s.g);
        }
        if (kind.equals("spawner")) {
            double[] p = nums("tile");
            cy s = new cy();
            s.d = world; s.e = (int) p[0]; s.f = (int) p[1]; s.g = (int) p[2];
            assign(s, "i", args.get("mob"));
            s.c = nums("spin")[0]; s.b = nums("spin")[1];
            // Once to create the mob, once for real.
            ll.a.a(s, pt);
            sn mob = (sn) ((Map) field(ag.class, "b").get(ll.a.a(cy.class))).get(args.get("mob"));
            assignAll(mob);
            GL11.reset();
            u.b();
            ll.a.a(s, pt);
            ls l = (ls) mob;
            return body(mob, pt) + ",\"tileLight\":" + world.c(s.e, s.f, s.g) + ",\"age\":" + l.bt;
        }
        if (kind.equals("piston")) {
            double[] p = nums("tile");
            int id = Integer.parseInt(args.get("id")), meta = Integer.parseInt(args.get("meta"));
            uk t = new uk(id, meta, Integer.parseInt(args.get("facing")), flag("extending"), flag("isPiston"));
            t.d = world; t.e = (int) p[0]; t.f = (int) p[1]; t.g = (int) p[2];
            world.meta = meta;
            assignAll(t);
            // Every shape at rest, for the runner to move into place.
            StringBuilder s = new StringBuilder();
            cv blocks = new cv(world);
            for (String shape : new String[]{"block", "long", "short", "open"}) {
                GL11.reset();
                GL11.glDisable(2896);
                nw.a.b();
                nw.a.b((double) -t.e, (double) -t.f, (double) -t.g);
                nw.a.a(1, 1, 1);
                if (shape.equals("block")) blocks.a(uu.m[id], t.e, t.f, t.g);
                else if (shape.equals("open")) { if (uu.m[id] instanceof jq) blocks.d(uu.m[id], t.e, t.f, t.g); }
                else {
                    if (uu.m[id] instanceof jq) uu.ab.a_(((jq) uu.m[id]).i());
                    blocks.a(uu.ab, t.e, t.f, t.g, shape.equals("long"));
                    uu.ab.a();
                }
                nw.a.b(0.0, 0.0, 0.0);
                nw.a.a();
                s.append(",\"").append(shape).append("\":").append(draws());
            }
            GL11.reset();
            u.b();
            ll.a.a(t, pt);
            return s.toString();
        }
        if (kind.equals("hand")) {
            dc p = (dc) entity();
            mc.h = p;
            field(ra.class, "b").set(hand, stack("held"));
            float[] raised = {(float) nums("raised")[0], (float) nums("raised")[1]};
            field(ra.class, "d").setFloat(hand, raised[0]);
            field(ra.class, "c").setFloat(hand, raised[1]);
            if (args.containsKey("mapSeed")) {
                iu m = new iu(str("mapName", "map_0"));
                new Random(Integer.parseInt(args.get("mapSeed"))).nextBytes(m.f);
                for (int i = 0; i < m.f.length; i++) m.f[i] = (byte) ((m.f[i] & 255) % 56);
                if (args.containsKey("markers")) for (String k : args.get("markers").split(";")) {
                    String[] v = k.split(",");
                    m.i.add(new ax(m, Byte.parseByte(v[0]), Byte.parseByte(v[1]), Byte.parseByte(v[2]), Byte.parseByte(v[3])));
                }
                world.map = m;
            }
            GL11.reset();
            // The map relies on the blend function that world drawing left set.
            GL11.glBlendFunc(770, 771);
            hand.a(pt);
            String extra = body(p, 1) + ",\"worldLight\":" + world.c(in.b(p.aM), in.b(p.aN), in.b(p.aO));
            if (world.map != null) {
                StringBuilder in = new StringBuilder(), out = new StringBuilder();
                for (int i = 0; i < 16384; i++) { in.append(i > 0 ? "," : "").append(world.map.f[i]); out.append(i > 0 ? "," : "").append(textures.uploaded[i]); }
                extra += ",\"mapIn\":[" + in + "],\"mapOut\":[" + out + "]";
            }
            world.map = null;
            return extra;
        }
        if (kind.equals("overlay")) {
            dc p = (dc) entity();
            mc.h = p;
            GL11.reset();
            GL11.glDisable(3008);
            String which = args.get("which");
            GL11.glBindTexture(3553, textures.b(which.equals("water") ? "/misc/water.png" : "/terrain.png"));
            if (which.equals("fire")) callHand("d", new Class<?>[]{float.class}, pt);
            else if (which.equals("water")) callHand("c", new Class<?>[]{float.class}, pt);
            else callHand("a", new Class<?>[]{float.class, int.class}, pt, uu.m[Integer.parseInt(args.get("id"))].a(2));
            return body(p, pt) + (which.equals("block") ? ",\"tex\":" + uu.m[Integer.parseInt(args.get("id"))].a(2) : "");
        }
        if (kind.equals("gui")) {
            GL11.reset();
            GL11.glPushMatrix();
            GL11.glRotatef(120, 1, 0, 0);
            u.b();
            GL11.glPopMatrix();
            GL11.glEnable(32826);
            new bb().a(font, textures, stack("stack"), Integer.parseInt(args.get("x")), Integer.parseInt(args.get("y")));
            return "";
        }
        throw new IllegalArgumentException(kind);
    }

    public static void main(String[] a) throws Exception {
        PrintStream out = new PrintStream(new FileOutputStream(FileDescriptor.out), false, "UTF-8");
        Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        unsafe = (sun.misc.Unsafe) f.get(null);
        // The block registry must load before the item registry.
        if (uu.m[1] == null) throw new IllegalStateException();
        world = (FakeWorld) unsafe.allocateInstance(FakeWorld.class);
        world.fixedId = -1;
        textures = (FakeTextures) unsafe.allocateInstance(FakeTextures.class);
        textures.ids = new HashMap<>();
        mc = (FakeMinecraft) unsafe.allocateInstance(FakeMinecraft.class);
        mc.z = (kv) unsafe.allocateInstance(kv.class);
        mc.p = textures;
        mc.f = world;
        textures.nextUpload = "font/default.png";
        mc.q = font = new sj(mc.z, "/font/default.png", textures);
        // a second font made with the anaglyph option on; cases that want it borrow its colour lists
        mc.z.g = true;
        textures.nextUpload = "font/default.png";
        Field colors = sj.class.getDeclaredField("c");
        colors.setAccessible(true);
        int plain = colors.getInt(font), mixed = colors.getInt(new sj(mc.z, "/font/default.png", textures));
        textures.nextUpload = "dynamic/map";
        hand = new ra(mc);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
        int n = 0;
        for (String line; (line = in.readLine()) != null; n++) {
            if (line.isEmpty()) continue;
            String[] p = line.split(" ");
            args = new LinkedHashMap<>();
            for (int i = 1; i < p.length; i++) { int q = p[i].indexOf('='); args.put(p[i].substring(0, q), p[i].substring(q + 1)); }
            mc.z.g = args.containsKey("ana");
            GL11.normalize = args.containsKey("norm");
            colors.setInt(font, mc.z.g ? mixed : plain);
            String extra;
            try {
                extra = run(p[0]);
            } catch (Throwable t) {
                throw new RuntimeException("case " + n + ": " + line, t);
            }
            out.println("{\"draws\":" + draws() + extra + "}");
        }
        out.flush();
    }
}
