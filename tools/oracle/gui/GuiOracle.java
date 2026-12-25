import java.io.*;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import org.lwjgl.input.*;
import org.lwjgl.opengl.GL11;

/**
 * Runs the real Beta 1.7.3 GUI classes against a recording GL and dumps everything they draw.
 * Input: one case per line, `id|screen|key=value,...|event;event;...`. Output: a binary file, see tools/test_gui_parity.py.
 */
public class GuiOracle {
    static sun.misc.Unsafe U;
    static McStub mc;
    static Map<String, String> p;
    static da screen;
    static File dir;
    static Object defaultPack;

    @SuppressWarnings("unchecked")
    static <T> T alloc(Class<T> c) {
        try { return (T) U.allocateInstance(c); } catch (Exception e) { throw new RuntimeException(e); }
    }
    static Field field(Class<?> c, String n, Class<?> type) {
        for (Class<?> k = c; k != null; k = k.getSuperclass())
            for (Field f : k.getDeclaredFields())
                if (f.getName().equals(n) && (type == null || f.getType() == type)) { f.setAccessible(true); return f; }
        throw new RuntimeException(c + "." + n);
    }
    static void set(Object o, Class<?> c, String n, Object v) { set(o, c, n, null, v); }
    static void set(Object o, Class<?> c, String n, Class<?> type, Object v) {
        Field f = field(c, n, type);
        long off = Modifier.isStatic(f.getModifiers()) ? U.staticFieldOffset(f) : U.objectFieldOffset(f);
        Object base = Modifier.isStatic(f.getModifiers()) ? U.staticFieldBase(f) : o;
        Class<?> t = f.getType();
        if (t == int.class) U.putInt(base, off, (Integer) v);
        else if (t == boolean.class) U.putBoolean(base, off, (Boolean) v);
        else if (t == float.class) U.putFloat(base, off, (Float) v);
        else if (t == long.class) U.putLong(base, off, (Long) v);
        else if (t == double.class) U.putDouble(base, off, (Double) v);
        else U.putObject(base, off, v);
    }
    static Object call(Object o, String n, Class<?>[] sig, Object... a) {
        for (Class<?> k = o.getClass(); k != null; k = k.getSuperclass()) {
            try {
                Method m = k.getDeclaredMethod(n, sig);
                m.setAccessible(true);
                return m.invoke(o, a);
            } catch (NoSuchMethodException e) { continue; } catch (InvocationTargetException e) { throw new RuntimeException(e.getCause()); } catch (Exception e) { throw new RuntimeException(e); }
        }
        throw new RuntimeException(n);
    }
    /** The window owns the mouse, as in the game. */
    static boolean grabbed;
    /** A case about joining a server: the real connection code runs over {@link OracleSocket}. */
    static boolean joining;
    static final Class<?> I = int.class, Z = boolean.class;

    static String dec(String s) { return java.net.URLDecoder.decode(s, StandardCharsets.UTF_8); }
    static String str(String k, String d) { return p.containsKey(k) ? dec(p.get(k)) : d; }
    static int num(String k, int d) { return p.containsKey(k) ? Integer.parseInt(p.get(k)) : d; }
    static float flt(String k, float d) { return p.containsKey(k) ? Float.parseFloat(p.get(k)) : d; }

    static void log(String s) { GL11.log.add(s); }
    static String enc(String s) {
        // URLEncoder sometimes loses half a surrogate pair at the end, so those become question marks first.
        int[] points = s.codePoints().map(c -> c >= 0xD800 && c <= 0xDFFF ? '?' : c).toArray();
        return java.net.URLEncoder.encode(new String(points, 0, points.length), StandardCharsets.UTF_8);
    }

    static final String[][] SCREENS = { { "fu", "title" }, { "rq", "worlds" }, { "fj", "create" }, { "jk", "rename" }, { "qt", "confirm" }, { "lq", "multiplayer" },
        { "vx", "connecting" }, { "gg", "downloading" }, { "ex", "disconnected" }, { "co", "options" }, { "nj", "video" }, { "up", "controls" }, { "ft", "packs" },
        { "oz", "pause" }, { "gc", "chat" }, { "gh", "sleep" }, { "ch", "death" }, { "yc", "sign" }, { "xm", "achievements" }, { "dv", "stats" }, { "ue", "inventory" },
        { "oo", "workbench" }, { "hp", "chest" }, { "ov", "furnace" }, { "gq", "dispenser" }, { "qh", "conflict" }, { "x", "memory" }, { "ce", "error" }, { "GuiOracle$ParentStub", "parent" } };
    static String name(da d) {
        for (String[] s : SCREENS) if (s[0].equals(d.getClass().getName())) return s[1];
        return d.getClass().getName();
    }

    public static class McStub extends net.minecraft.client.Minecraft {
        nl saves;
        boolean multiplayer;
        McStub() { super(null, null, null, 0, 0, false); }
        public void a(mh m) { }
        public nl c() { return saves; }
        public boolean l() { return multiplayer; }
        public void a(da d) {
            if (r != null) r.h();
            if (d == null && f == null) d = new fu();
            else if (d == null && h.Y <= 0) d = new ch();
            screen = r = d;
            if (d == null) {
                if (!grabbed) log("close");
                g();
                return;
            }
            if (d instanceof fu) set(d, fu.class, "j", str("splash", ""));
            if (d instanceof rq) dates((rq) d);
            log("open:" + name(d));
            h();
            init(d);
        }
        public void a(fd w) { f = w; if (w == null && !joining) log("leave"); }
        public void a(String folder, String title, long seed) { log("play:" + enc(folder) + ":" + enc(title) + ":" + (GuiOracle.p.containsKey("seedless") ? "?" : seed)); f = alloc(WorldStub.class); }
        public void g() {
            // Without a world this opens a second title over the first one, and for a dead player a second death
            // screen: both look the same as what is there.
            if (grabbed || f == null || h.Y <= 0) return;
            grabbed = true;
            a((da) null);
        }
        public void h() { grabbed = false; }
        public void f() { log("quit"); }
        public boolean b(String s) { return false; }
        public String o() { return str("dbg1", ""); }
        public String p() { return str("dbg2", ""); }
        public String q() { return str("dbg3", ""); }
        public String r() { return str("dbg4", ""); }
        public nb s() { return alloc(NetStub.class); }
    }
    public static class NetStub extends nb {
        NetStub() throws Exception { super(null, "", 0); }
        public void b(ki k) { log("packet:" + k.getClass().getName()); }
        public void a() { log("net.tick"); }
        public void b() { log("net.close"); }
    }
    public static class SoundStub extends yo {
        public void a(String n, float v, float p) { log("sound:" + n); }
        public void a() { log("volume"); }
    }
    public static class PlayerStub extends tk {
        PlayerStub() { super(null, null, null, null); }
        public boolean a(ln m) { return num("water", 0) == 1; }
        public int s() { return num("armor", 0); }
        public int C() { return num("score", 0); }
        public int P() { return num("sleep", 0); }
        public float a(float f) { return flt("bright", 1); }
        public void r() { log("closecontainer"); }
        public void p_() { log("respawn"); Y = Math.max(Y, 1); }
        public void a(String s) { log("chat:" + enc(s)); }
        public void a(vr s, int n) { }
        public void a(ls e, float a, double b, double c) { }
        public boolean W() { return Y > 0; }
        public void b(double x, double y, double z, float yaw, float pitch) { }
        public void a(iz s) { }
    }
    public static class ControllerStub extends os {
        ControllerStub() { super(null); }
        public iz a(int w, int slot, int button, boolean shift, gs g) { log("slot:" + slot + ":" + button + ":" + (shift ? 1 : 0)); return null; }
        public void a(int w, gs g) { log("closewindow"); }
        public void a(gs g) { }
        public boolean d() { return num("creative", 0) == 0; }
    }
    public static class WorldStub extends fd {
        WorldStub() { super((wt) null, "", 0L); }
        public boolean a(int n) { return num("saving", 0) == 0; }
        public void q() { log("leaveserver"); }
    }
    public static class RendererStub extends n {
        RendererStub() { super(null, null); }
        public void a() { log("rebuild"); }
    }
    static SignStub sign;
    public static class SignStub extends yk {
        public uu f() { return num("wall", 0) == 1 ? uu.aJ : uu.aE; }
        public int e() { return num("signmeta", 0); }
        public void y_() { log("signdone"); }
    }
    public static class PackStub extends i {
        String img;
        public void c(net.minecraft.client.Minecraft m) { GL11.bindName(img); }
    }
    public static class MarkRenderer extends bw {
        public void a(sn e, double x, double y, double z, float yaw, float partial) {
            GL11.markLit(((ls) e).H, e.aS, e.aT, ((sn) e).bE, (float) x, (float) y, (float) z, yaw, partial, th.a.i);
        }
        public void b(sn e, double x, double y, double z, float yaw, float partial) { }
    }
    public static class ParentStub extends da {
        public void a(boolean yes, int n) { log("confirmed:" + (yes ? 1 : 0) + ":" + n); mc.a(this); }
    }

    static void init(da d) {
        qq r = new qq(mc.z, mc.d, mc.e);
        d.a(mc, r.a(), r.b());
        GL11.orthoW = (float) r.a;
        GL11.orthoH = (float) r.b;
    }

    static iz stack(String s) {
        String[] a = s.split("_");
        return new iz(Integer.parseInt(a[0]), Integer.parseInt(a[1]), Integer.parseInt(a[2]));
    }

    /** `slot_id_count_damage_anim` entries joined by `+`. */
    static void fill(iz[] into, String spec) {
        if (spec.isEmpty()) return;
        for (String e : spec.split("\\+")) {
            String[] a = e.split("_");
            iz s = new iz(Integer.parseInt(a[1]), Integer.parseInt(a[2]), Integer.parseInt(a[3]));
            if (a.length > 4) s.b = Integer.parseInt(a[4]);
            into[Integer.parseInt(a[0])] = s;
        }
    }

    static void setup() throws Exception {
        mc.r = null;
        mc.d = num("pw", 854);
        mc.e = num("ph", 480);
        OracleSys.millis = Long.parseLong(p.getOrDefault("t", "0"));
        OracleRt.max = Long.parseLong(p.getOrDefault("mmax", "1073741824"));
        OracleRt.total = Long.parseLong(p.getOrDefault("mtotal", "536870912"));
        OracleRt.free = Long.parseLong(p.getOrDefault("mfree", "268435456"));
        kv o = new kv();
        set(o, kv.class, "x", mc);
        set(o, kv.class, "N", new File(dir, "options.txt"));
        o.a = flt("music", 1);
        o.b = flt("sound", 1);
        o.c = flt("sens", .5f);
        o.d = num("invert", 0) == 1;
        o.e = num("dist", 0);
        o.f = num("bob", 1) == 1;
        o.g = num("ana", 0) == 1;
        o.h = num("agl", 0) == 1;
        o.i = num("fps", 1);
        o.j = num("fancy", 1) == 1;
        o.k = num("ao", 1) == 1;
        o.y = num("diff", 2);
        o.I = num("gs", 0);
        o.A = num("third", 0) == 1;
        o.B = num("f3", 0) == 1;
        o.C = str("server", "");
        if (p.containsKey("keys")) {
            String[] k = p.get("keys").split("_");
            for (int i = 0; i < k.length; i++) o.w[i].b = Integer.parseInt(k[i]);
        }
        mc.z = o;
        if (mc.D == null) mc.D = new ik(mc, dir);
        set(mc.p == null ? null : mc.p, ji.class, "i", o);
        mc.q = fonts(o.g);
        mc.f = null;
        if (num("world", 1) == 1) {
            mc.f = alloc(WorldStub.class);
            mc.f.B = num("remote", 0) == 1;
        }
        mc.multiplayer = num("remote", 0) == 1;
        mc.c = alloc(ControllerStub.class);
        mc.g = alloc(RendererStub.class);
        mc.t = alloc(px.class);
        set(mc.t, px.class, "j", net.minecraft.client.Minecraft.class, mc);
        mc.B = alloc(SoundStub.class);
        mc.K = str("fps_text", "");
        mc.n = num("applet", 0) == 1;
        mc.k = num("nosession", 0) == 1 ? null : new gr("Player", "-");
        OracleToolkit.put(p.containsKey("clip") ? str("clip", "") : null);
        OracleWz.waiting = null;
        OracleSocket.last = null;
        grabbed = false;
        set(null, net.minecraft.client.Minecraft.class, "a", net.minecraft.client.Minecraft.class, mc);
        set(null, net.minecraft.client.Minecraft.class, "H", (long) num("demo", 0));
        PlayerStub h = alloc(PlayerStub.class);
        h.bN = alloc(NetStub.class);
        h.aI = mc.f;
        h.c = new ix(h);
        h.d = new aa(h.c, true);
        h.e = h.d;
        h.Y = num("hp", 20);
        h.Z = num("php", 20);
        h.by = num("hurt", 0);
        h.bz = num("air", 300);
        h.bf = 1.62f;
        set(h, sn.class, "aW", alloc(eq.class));
        h.aM = Double.parseDouble(p.getOrDefault("x", "0"));
        h.aN = Double.parseDouble(p.getOrDefault("y", "0"));
        h.aO = Double.parseDouble(p.getOrDefault("z", "0"));
        h.aS = flt("yaw", 0);
        h.B = flt("portal", 0);
        h.C = flt("pportal", 0);
        h.c.c = num("sel", 0);
        fill(h.c.a, p.getOrDefault("inv", ""));
        fill(h.c.b, p.getOrDefault("worn", ""));
        if (p.containsKey("cursor")) h.c.b(stack(str("cursor", "")));
        mc.h = h;
        mc.i = h;
        final List<vb> worlds = new ArrayList<>();
        final Map<String, String> stored = new HashMap<>();
        if (p.containsKey("worlds") && !p.get("worlds").isEmpty())
            for (String w : p.get("worlds").split("!")) {
                String[] a = w.split("~", -1);
                worlds.add(new vb(dec(a[0]), a[1].equals("*") ? null : dec(a[1]), Long.parseLong(a[2]), Long.parseLong(a[3]), a[4].equals("1")));
                stored.put(dec(a[0]), a.length > 5 ? dec(a[5]) : a[1].equals("*") ? "" : dec(a[1]));
            }
        mc.saves = (nl) Proxy.newProxyInstance(GuiOracle.class.getClassLoader(), new Class<?>[] { nl.class }, (px, m, a) -> {
            Class<?> r = m.getReturnType();
            if (r == List.class) return new ArrayList<>(worlds);
            if (r == ei.class) {
                for (vb w : worlds)
                    if (w.a().equals(a[0])) {
                        ei e = alloc(ei.class);
                        for (Field f : ei.class.getDeclaredFields()) if (f.getType() == String.class) set(e, ei.class, f.getName(), stored.get(w.a()));
                        return e;
                    }
                return null;
            }
            if (m.getName().equals("c") && a != null && a.length == 1) { log("delete:" + enc((String) a[0])); worlds.removeIf(w -> w.a().equals(a[0])); }
            if (m.getName().equals("a") && a != null && a.length == 2 && r == void.class) log("rename:" + enc((String) a[0]) + ":" + enc((String) a[1]));
            return r == boolean.class ? (Object) false : null;
        });
        xi st = alloc(xi.class);
        Map<Object, Object> have = new HashMap<>();
        if (p.containsKey("stats") && !p.get("stats").isEmpty())
            for (String s : p.get("stats").split("\\+")) {
                String[] a = s.split("_");
                vr v = jl.a(Integer.parseInt(a[0]));
                if (v != null) have.put(v, Integer.parseInt(a[1]));
            }
        set(st, xi.class, "a", have);
        set(st, xi.class, "b", new HashMap<>());
        set(st, xi.class, "d", alloc(CjStub.class));
        mc.I = st;
        mc.v = new uq(mc);
        mc.u = new vu(mc);
        List<Object> packs = new ArrayList<>();
        packs.add(defaultPack);
        if (p.containsKey("packs") && !p.get("packs").isEmpty())
            for (String w : p.get("packs").split("!")) {
                String[] a = w.split("~", -1);
                PackStub k = new PackStub();
                k.a = dec(a[0]); k.b = dec(a[1]); k.c = dec(a[2]); k.img = "pack:" + k.a;
                packs.add(k);
            }
        final List<Object> list = packs;
        PacksStub d = alloc(PacksStub.class);
        d.list = list;
        d.a = (i) list.get(num("pack", 0));
        mc.D = d;
        org.lwjgl.input.Mouse.down = false;
        Keyboard.shift = Keyboard.repeat = false;
    }
    public static class CjStub extends cj {
        CjStub() { super(null, null, null); }
        public void b(Map m) { }
        public void a(Map m) { }
        public void c() { }
        public boolean b() { return false; }
    }
    public static class PacksStub extends ik {
        List<Object> list;
        PacksStub() { super(null, null); }
        public void a() { }
        public List b() { return new ArrayList<>(list); }
        public boolean a(i k) { log("pack:" + enc(k.a)); a = k; return true; }
    }

    static sj plain, tinted;
    static sj fonts(boolean anaglyph) {
        if (anaglyph && tinted == null) { kv k = new kv(); k.g = true; tinted = new sj(k, "/font/default.png", mc.p); }
        if (!anaglyph && plain == null) plain = new sj(new kv(), "/font/default.png", mc.p);
        return anaglyph ? tinted : plain;
    }

    static lw chest(String title, iz[] items) {
        return (lw) Proxy.newProxyInstance(GuiOracle.class.getClassLoader(), new Class<?>[] { lw.class }, (px, m, a) -> {
            switch (m.getName()) {
                case "a": return a == null ? (Object) items.length : null;
                case "f_": return items[(Integer) a[0]];
                case "c": return title;
                case "d": return 64;
                case "a_": return true;
                default: return null;
            }
        });
    }

    /** Pins the world list to the short US date Java 5 to 8 print, in UTC. Newer Java versions add a comma. */
    static rq dates(rq r) {
        java.text.SimpleDateFormat f = new java.text.SimpleDateFormat("M/d/yy h:mm a", Locale.US);
        f.setTimeZone(TimeZone.getTimeZone("UTC"));
        set(r, rq.class, "j", f);
        return r;
    }

    static da make(String kind) throws Exception {
        da parent = new ParentStub();
        ix inv = mc.h.c;
        switch (kind) {
            case "title": return new fu();
            case "worlds": {
                rq r = new rq(parent);
                return dates(r);
            }
            case "create": return new fj(parent);
            case "rename": return new jk(parent, str("folder", ""));
            case "confirm": return new qt(parent, str("l1", ""), str("l2", ""), str("b1", ""), str("b2", ""), num("n", 0));
            case "multiplayer": return new lq(parent);
            case "connecting": {
                vx v = alloc(vx.class);
                v.getClass();
                set(v, da.class, "e", List.class, new ArrayList<>());
                if (p.containsKey("status")) {
                    nb q = alloc(NetStub.class);
                    q.a = str("status", "");
                    set(v, vx.class, "a", q);
                }
                return v;
            }
            case "join": return new vx(mc, str("host", "localhost"), 25565);
            case "downloading": return new gg(alloc(NetStub.class));
            case "disconnected": return p.containsKey("arg") ? new ex(str("k1", ""), str("k2", ""), str("arg", "")) : new ex(str("k1", ""), str("k2", ""), (Object[]) null);
            case "options": return new co(parent, mc.z);
            case "video": return new nj(parent, mc.z);
            case "controls": return new up(parent, mc.z);
            case "packs": return new ft(parent);
            case "pause": return new oz();
            case "chat": return new gc();
            case "sleep": return new gh();
            case "death": return new ch();
            case "sign": {
                SignStub s = sign = new SignStub();
                for (int i = 0; i < 4; i++) s.a[i] = str("s" + i, "");
                return new yc(s);
            }
            case "achievements": return new xm(mc.I);
            case "stats": return new dv(parent, mc.I);
            case "inventory": {
                iz[] grid = new iz[4];
                fill(grid, p.getOrDefault("grid", ""));
                ue u = new ue(mc.h);
                for (int i = 0; i < 4; i++) if (grid[i] != null) ((aa) mc.h.d).a.a(i, grid[i]);
                return u;
            }
            case "workbench": {
                oo w = new oo(inv, mc.f, 0, 0, 0);
                iz[] grid = new iz[9];
                fill(grid, p.getOrDefault("grid", ""));
                for (int i = 0; i < 9; i++) if (grid[i] != null) ((it) w.j).a.a(i, grid[i]);
                return w;
            }
            case "chest": {
                iz[] c = new iz[num("rows", 3) * 9];
                fill(c, p.getOrDefault("box", ""));
                return new hp(inv, chest(str("title", "Chest"), c));
            }
            case "furnace": {
                sk k = new sk();
                iz[] c = new iz[3];
                fill(c, p.getOrDefault("box", ""));
                set(k, sk.class, "i", c);
                k.a = num("burn", 0); k.b = num("burnmax", 0); k.c = num("cook", 0);
                return new ov(inv, k);
            }
            case "dispenser": {
                az k = new az();
                iz[] c = new iz[9];
                fill(c, p.getOrDefault("box", ""));
                set(k, az.class, "a", iz[].class, c);
                return new gq(inv, k);
            }
            case "conflict": return new qh();
            case "memory": return new x();
            case "error": { ce c = alloc(ce.class); set(c, da.class, "e", List.class, new ArrayList<>()); set(c, ce.class, "a", String.class, str("l1", "")); set(c, ce.class, "i", String.class, str("l2", "")); return c; }
            default: return null;
        }
    }

    static void frame(DataOutputStream w) throws IOException {
        w.writeByte('D');
        w.writeFloat(GL11.orthoW);
        w.writeFloat(GL11.orthoH);
        GL11.write(w);
        GL11.reset();
    }

    /** Runs game code that prints the stack traces it expects. */
    static void quietly(Runnable r) {
        PrintStream err = System.err;
        System.setErr(OracleSys.err);
        try { r.run(); } finally { System.setErr(err); }
    }

    static void run(String line, DataOutputStream w) throws Exception {
        String[] part = line.split("\\|", -1);
        p = new HashMap<>();
        for (String kv : part[2].split(",")) if (!kv.isEmpty()) p.put(kv.substring(0, kv.indexOf('=')), kv.substring(kv.indexOf('=') + 1));
        String kind = part[1];
        GL11.reset();
        GL11.log.clear();
        joining = kind.equals("join");
        setup();
        if (kind.equals("hud") && num("chatopen", 0) == 1) mc.r = new gc();
        mk loading = null;
        if (kind.equals("loading")) { mc.J = true; loading = new mk(mc); }
        screen = kind.equals("hud") || kind.equals("toast") || kind.equals("loading") ? null : make(kind);
        if (screen != null) {
            mc.r = screen;
            if (kind.equals("title")) set(screen, fu.class, "j", str("splash", ""));
            init(screen);
            GL11.log.clear();
        }
        boolean alone = screen == null;
        int repeat = 0;
        for (String ev : part[3].split(";")) {
            if (!alone && repeat != (Keyboard.repeat ? 1 : 0)) log("repeat:" + (repeat ^= 1));
            if (ev.isEmpty()) continue;
            String[] a = ev.split(":");
            if (screen == null && "DMRKXVG".contains(a[0]) && !kind.equals("hud") && !kind.equals("toast")) continue;
            switch (a[0]) {
                case "D": {
                    if (a.length > 4) OracleSys.millis = Long.parseLong(a[4]);
                    float partial = Float.parseFloat(a[3]);
                    float ow = GL11.orthoW, oh = GL11.orthoH;
                    GL11.reset();
                    qq r = new qq(mc.z, mc.d, mc.e);
                    GL11.orthoW = (float) r.a; GL11.orthoH = (float) r.b;
                    if (kind.equals("hud")) { mc.v.a(partial, mc.r != null, Integer.parseInt(a[1]), Integer.parseInt(a[2])); }
                    else if (kind.equals("toast")) mc.u.a();
                    else { GL11.keep200 = true; screen.a(Integer.parseInt(a[1]), Integer.parseInt(a[2]), partial); GL11.keep200 = false; }
                    frame(w);
                    break;
                }
                case "L": {
                    OracleSys.millis += 1000;
                    loading.a(dec(a[1]));
                    loading.d(dec(a[2]));
                    OracleSys.millis += 1000;
                    GL11.reset();
                    loading.a(Integer.parseInt(a[3]));
                    frame(w);
                    break;
                }
                case "M": call(screen, "a", new Class<?>[] { I, I, I }, Integer.parseInt(a[1]), Integer.parseInt(a[2]), Integer.parseInt(a[3])); break;
                case "R": call(screen, "b", new Class<?>[] { I, I, I }, Integer.parseInt(a[1]), Integer.parseInt(a[2]), Integer.parseInt(a[3])); break;
                case "B": org.lwjgl.input.Mouse.down = a[1].equals("1"); break;
                case "S": Keyboard.shift = a[1].equals("1"); break;
                // Through the event queue, with window positions from the top left.
                case "V": {
                    org.lwjgl.input.Mouse.eventX = Integer.parseInt(a[1]);
                    org.lwjgl.input.Mouse.eventY = mc.e - 1 - Integer.parseInt(a[2]);
                    org.lwjgl.input.Mouse.eventButton = Integer.parseInt(a[3]);
                    org.lwjgl.input.Mouse.eventDown = a[4].equals("1");
                    if (a[3].equals("0")) org.lwjgl.input.Mouse.down = a[4].equals("1");
                    screen.f();
                    break;
                }
                case "G": Keyboard.eventChar = (char) Integer.parseInt(a[1]); Keyboard.eventKey = Integer.parseInt(a[2]); screen.g(); break;
                // The connection thread runs; the server sends; the server hangs up.
                case "W": { wz t = OracleWz.waiting; OracleWz.waiting = null; if (t != null) quietly(() -> t.run()); break; }
                case "P": quietly(() -> OracleSocket.last.send(HexFormat.of().parseHex(a[1]), false)); break;
                case "E": quietly(() -> OracleSocket.last.send(new byte[0], true)); break;
                case "K": call(screen, "a", new Class<?>[] { char.class, I }, (char) Integer.parseInt(a[1]), Integer.parseInt(a[2])); break;
                case "T": for (int i = 0; i < Integer.parseInt(a[1]); i++) {
                    if (OracleSocket.last != null) OracleSocket.last.tick();
                    if (screen != null) screen.a(); else mc.v.a();
                }
                break;
                case "C": mc.v.a(a.length > 1 ? dec(a[1]) : ""); break;
                case "J": mc.v.b(dec(a[1])); break;
                case "A": { OracleSys.millis = Long.parseLong(a[2]); mc.u.a((ny) ep.e.get(Integer.parseInt(a[1]))); break; }
                case "N": { OracleSys.millis = Long.parseLong(a[2]); mc.u.b((ny) ep.e.get(Integer.parseInt(a[1]))); break; }
                case "X": if (screen != null) screen.h(); break;
                case "Q": for (int i = 0; i < 4; i++) sign.a[i] = i + 1 < a.length ? dec(a[i + 1]) : ""; break;
                default: throw new RuntimeException(ev);
            }
        }
        if (!alone && repeat != (Keyboard.repeat ? 1 : 0)) log("repeat:" + (repeat ^= 1));
        w.writeByte('E');
        StringBuilder sb = new StringBuilder();
        for (String s : GL11.log) sb.append(s).append(' ');
        if (screen != null) sb.append("@").append(kind.length() > 0 ? name(screen) : "");
        kv o = mc.z;
        sb.append(" opt:").append(o.a).append(':').append(o.b).append(':').append(o.c).append(':').append(o.d ? 1 : 0).append(':').append(o.e).append(':').append(o.f ? 1 : 0)
            .append(':').append(o.g ? 1 : 0).append(':').append(o.h ? 1 : 0).append(':').append(o.i).append(':').append(o.j ? 1 : 0).append(':').append(o.k ? 1 : 0)
            .append(':').append(o.y).append(':').append(o.I);
        for (qb k : o.w) sb.append(':').append(k.b);
        w.writeUTF(sb.toString());
    }

    public static void main(String[] args) throws Exception {
        Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        U = (sun.misc.Unsafe) f.get(null);
        dir = new File(args[1]);
        dir.mkdirs();
        mc = alloc(McStub.class);
        mc.z = new kv();
        set(mc.z, kv.class, "N", new File(dir, "options.txt"));
        mc.D = new ik(mc, dir);
        defaultPack = field(ik.class, "c", null).get(mc.D);
        mc.p = new ji(mc.D, mc.z);
        plain = new sj(new kv(), "/font/default.png", mc.p);
        GL11.names.put(plain.a, "/font/default.png");
        @SuppressWarnings("unchecked") Map<String, Integer> loaded = (Map<String, Integer>) field(ji.class, "b", null).get(mc.p);
        set(mc.p, ji.class, "b", new HashMap<String, Integer>(loaded) {
            public Integer put(String k, Integer v) { GL11.names.put(v, k); return super.put(k, v); }
        });
        ep.f.a((gt) Proxy.newProxyInstance(GuiOracle.class.getClassLoader(), new Class<?>[] { gt.class },
            (px, m, a) -> String.format((String) a[0], Keyboard.getKeyName(mc.z.r.b))));
        MarkRenderer mr = new MarkRenderer();
        @SuppressWarnings("unchecked") Map<Object, Object> renderers = (Map<Object, Object>) field(th.class, "o", null).get(th.a);
        renderers.put(PlayerStub.class, mr);
        mr.a(th.a);
        th.a.k = mc.z;
        ll.a.e = mc.p;
        set(ll.a, ll.class, "n", plain);
        if (args[0].equals("tables")) { GuiTables.dump(new PrintStream(new FileOutputStream(args[2]), true, "UTF-8")); return; }
        fonts(true);
        GL11.names.put(tinted.a, "/font/default.png");
        try (BufferedReader r = new BufferedReader(new InputStreamReader(new FileInputStream(args[0]), StandardCharsets.UTF_8));
             DataOutputStream w = new DataOutputStream(new BufferedOutputStream(new FileOutputStream(args[2]), 1 << 20))) {
            String line;
            int bad = 0;
            while ((line = r.readLine()) != null) {
                if (line.isEmpty()) continue;
                ByteArrayOutputStream one = new ByteArrayOutputStream();
                try {
                    run(line, new DataOutputStream(one));
                } catch (Throwable t) {
                    if (bad++ < 5) { System.err.println(line); t.printStackTrace(); }
                    one.reset();
                    one.write('!');
                }
                w.writeInt(one.size());
                one.writeTo(w);
            }
            System.err.println("oracle errors: " + bad);
            // Connection threads linger for a few seconds.
            w.close();
            System.exit(bad > 0 ? 1 : 0);
        }
    }
}
