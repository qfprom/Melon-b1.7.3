import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.lang.reflect.Field;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;

// Oracle: item use, container clicks, the player inventory, furnaces, dispensers and maps.
//
// The jar's own classes run against ItemsWorld, a world of loose blocks that logs what items ask of it.
// Input is one case per line, starting with the mode; each case prints one JSON line. The formats are
// documented next to the generators in tools/items_cases.py.
public class ItemsOracle {
    static final StackWalker WALKER = StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE);
    static final sun.misc.Unsafe UNSAFE = unsafe();
    static final List<String> LOG = new ArrayList<>();
    static Random itemRand;
    static int nextPlayer = 1;

    static sun.misc.Unsafe unsafe() {
        try {
            Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
            f.setAccessible(true);
            return (sun.misc.Unsafe) f.get(null);
        } catch (Exception e) { throw new RuntimeException(e); }
    }

    /** An instance without running constructors, which would want a whole game around them. */
    @SuppressWarnings("unchecked")
    static <T> T blank(Class<T> c) throws Exception { return (T) UNSAFE.allocateInstance(c); }

    static void set(Object o, Class<?> owner, String field, Object value) throws Exception {
        Field f = owner.getDeclaredField(field);
        f.setAccessible(true);
        f.set(o, value);
    }
    static Object get(Object o, Class<?> owner, String field) throws Exception {
        Field f = owner.getDeclaredField(field);
        f.setAccessible(true);
        return f.get(o);
    }

    static void log(Object... parts) {
        StringBuilder b = new StringBuilder("[\"" + parts[0] + "\"");
        for (int i = 1; i < parts.length; i++) b.append(',').append(parts[i] instanceof String ? "\"" + parts[i] + "\"" : parts[i]);
        LOG.add(b.append(']').toString());
    }
    static String takeLog() {
        String s = "[" + String.join(",", LOG) + "]";
        LOG.clear();
        return s;
    }

    static String show(iz s) { return s == null ? "null" : "[" + s.c + "," + s.a + "," + s.i() + "]"; }
    static iz stack(String s) {
        if (s.equals("-")) return null;
        String[] p = s.split(":");
        return new iz(Integer.parseInt(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]));
    }

    public static void main(String[] args) throws Exception {
        Class.forName("uu");
        Class.forName("gm");
        jl.a();
        Field f = gm.class.getDeclaredField("b");
        f.setAccessible(true);
        itemRand = (Random) f.get(null);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            String[] p = line.trim().split(" ");
            LOG.clear();
            switch (p[0]) {
                case "blocks": blocks(); break;
                case "use": use(p); break;
                case "strike": strike(p); break;
                case "click": click(p); break;
                case "inv": inventory(p); break;
                case "furnace": furnace(p); break;
                case "dispense": dispense(p); break;
                case "map": map(p); break;
                case "mapnet": mapPackets(p); break;
                default: break;
            }
        }
    }

    // ---- block facts the item rules rely on ----

    static void blocks() {
        StringBuilder b = new StringBuilder("[");
        for (int i = 1; i < 256; i++) {
            uu block = uu.m[i];
            if (block == null) continue;
            b.append(b.length() == 1 ? "" : ",").append("[" + i + "," + block.bA.a() + "," + (block.bA.h() && block.d()) + ",\"" + block.by.d() + "\","
                + block.by.b() + "," + block.by.c() + "," + block.bA.C.q + "]");
        }
        System.out.println(b.append("]"));
    }

    // ---- using items ----

    static ItemsPlayer player(ItemsWorld world) throws Exception {
        ItemsPlayer p = blank(ItemsPlayer.class);
        p.aI = world;
        // Entities are equal when their IDs are, and a blank one has none.
        p.aD = nextPlayer++;
        p.c = new ix(p);
        return p;
    }

    /** use kind stack arrows remote boils itemSeed worldSeed buildable ray hook user... x y z side base blocks */
    static void use(String[] p) throws Exception {
        ItemsWorld w = ItemsWorld.create();
        ItemsPlayer user = player(w);
        user.c.a[0] = stack(p[2]);
        user.c.a[5] = stack(p[3]);
        w.B = p[4].equals("1");
        xa provider = xa.a(p[5].equals("1") ? -1 : 0);
        // Joining a world would set the Nether's "water boils" flag.
        provider.d = p[5].equals("1");
        set(w, fd.class, "t", provider);
        itemRand.setSeed(Long.parseLong(p[6]));
        w.r = new Random(Long.parseLong(p[7]));
        w.buildable = p[8].equals("1");
        w.ray = p[9];
        if (!p[10].equals("-")) {
            ItemsHook hook = blank(ItemsHook.class);
            hook.wear = Integer.parseInt(p[10]);
            user.D = hook;
        }
        double[] d = new double[6];
        for (int i = 0; i < 6; i++) d[i] = Double.parseDouble(p[11 + i]);
        user.aM = d[0]; user.aN = d[1]; user.aO = d[2]; user.aJ = d[3]; user.aK = d[4]; user.aL = d[5];
        user.aS = Float.parseFloat(p[17]); user.aT = Float.parseFloat(p[18]);
        user.aU = Float.parseFloat(p[19]); user.aV = Float.parseFloat(p[20]);
        user.bf = Float.parseFloat(p[21]);
        int x = Integer.parseInt(p[22]), y = Integer.parseInt(p[23]), z = Integer.parseInt(p[24]), side = Integer.parseInt(p[25]);
        w.floor = y;
        w.base = Integer.parseInt(p[26]);
        if (p.length > 27) for (String s : p[27].split(";")) {
            String[] c = s.split(",");
            w.put(Integer.parseInt(c[0]), Integer.parseInt(c[1]), Integer.parseInt(c[2]), Integer.parseInt(c[3]), Integer.parseInt(c[4]));
        }
        iz held = user.c.a[0];
        String facts = "[]";
        Object result;
        if (p[1].equals("block")) {
            facts = facts(w, x, y, z, side);
            // The held stack stays in its slot even at count 0; the caller clears it.
            result = held.a(user, w, x, y, z, side);
        } else {
            result = new ob(null).a(user, w, held);
        }
        System.out.println("{\"facts\":" + facts + ",\"done\":" + result + ",\"held\":" + show(user.c.a[0]) + ",\"arrows\":" + show(user.c.a[5]) + ",\"log\":" + takeLog() + "}");
    }

    /** Answers of block and painting rules at the cells an item may ask about; the probe takes them as given. */
    static String facts(ItemsWorld w, int x, int y, int z, int side) {
        int[][] step = {{0, -1, 0}, {0, 1, 0}, {0, 0, -1}, {0, 0, 1}, {-1, 0, 0}, {1, 0, 0}};
        int[][] cells = {{x, y, z}, {x + step[side][0], y + step[side][1], z + step[side][2]}};
        StringBuilder b = new StringBuilder("[");
        for (int[] c : cells) for (int id : new int[] {55, 63, 64, 71}) {
            if (uu.m[id].a(w, c[0], c[1], c[2])) b.append(b.length() == 1 ? "" : ",").append("[" + id + "," + c[0] + "," + c[1] + "," + c[2] + "]");
        }
        int direction = side == 4 ? 1 : side == 3 ? 2 : side == 5 ? 3 : 0;
        if (side > 1 && new qv(w, x, y, z, direction).k()) b.append(b.length() == 1 ? "" : ",").append("[0]");
        LOG.clear();
        return b.append("]").toString();
    }

    /** strike use|hit|dig stack target flag color block */
    static void strike(String[] p) throws Exception {
        ItemsWorld w = ItemsWorld.create();
        ItemsPlayer user = player(w);
        iz held = stack(p[2]);
        ls target;
        ItemsPig pig = blank(ItemsPig.class);
        ItemsSheep sheep = blank(ItemsSheep.class);
        if (p[3].equals("pig")) { pig.saddled = p[4].equals("1"); target = pig; }
        else if (p[3].equals("sheep")) { sheep.sheared = p[4].equals("1"); sheep.color = Integer.parseInt(p[5]); target = sheep; }
        else target = user;
        if (p[1].equals("use")) held.a(target);
        else if (p[1].equals("hit")) held.a(target, user);
        else held.a(Integer.parseInt(p[6]), 0, 0, 0, user);
        String state = p[3].equals("pig") ? "" + pig.saddled : p[3].equals("sheep") ? "" + sheep.color : "null";
        System.out.println("{\"held\":" + show(held) + ",\"target\":" + state + ",\"log\":" + takeLog() + "}");
    }

    // ---- containers ----

    static dw window(String kind, ItemsPlayer user, ItemsWorld w) throws Exception {
        switch (kind) {
            case "player": return new aa(user.c);
            case "workbench": return new it(user.c, w, 0, 0, 0);
            case "chest": return new cd(user.c, tile(new js(), w));
            case "double": return new cd(user.c, new og("Large chest", tile(new js(), w), tile(new js(), w)));
            case "furnace": return new bm(user.c, tile(new sk(), w));
            default: return new sh(user.c, tile(new az(), w));
        }
    }
    static <T extends ow> T tile(T t, ItemsWorld w) { t.d = w; return t; }

    /** click kind held slot=stack,... action,...   with an action "slot:button:shift" or "close" */
    static void click(String[] p) throws Exception {
        ItemsWorld w = ItemsWorld.create();
        ItemsPlayer user = player(w);
        dw window = window(p[1], user, w);
        user.c.b(stack(p[2]));
        if (!p[3].equals("-")) for (String s : p[3].split(",")) {
            String[] c = s.split("=");
            ((gp) window.e.get(Integer.parseInt(c[0]))).c(stack(c[1]));
        }
        StringBuilder out = new StringBuilder("[");
        for (String action : p[4].split(",")) {
            String result;
            if (action.equals("close")) {
                window.a(user);
                result = "null";
            } else {
                String[] a = action.split(":");
                result = show(window.a(Integer.parseInt(a[0]), Integer.parseInt(a[1]), a[2].equals("1"), user));
            }
            out.append(out.length() == 1 ? "" : ",").append("[" + result + "," + show(user.c.i()));
            StringBuilder slots = new StringBuilder();
            for (Object slot : window.e) slots.append(slots.length() == 0 ? "" : ",").append(show(((gp) slot).a()));
            out.append(",[").append(slots).append("],").append(takeLog()).append("]");
        }
        System.out.println(out.append("]"));
    }

    /** inv 40 slots, comma separated; then operations */
    static void inventory(String[] p) throws Exception {
        ItemsPlayer user = player(ItemsWorld.create());
        ix inv = user.c;
        String[] slots = p[1].split(",");
        for (int i = 0; i < slots.length; i++) inv.a(i, stack(slots[i]));
        StringBuilder out = new StringBuilder("[");
        for (int i = 2; i < p.length; i++) {
            String[] a = p[i].split("=");
            Object result = null;
            switch (a[0]) {
                case "add": {
                    iz s = stack(a[1]);
                    result = inv.a(s) + "," + s.a;
                    break;
                }
                case "consume": result = inv.c(Integer.parseInt(a[1])); break;
                case "wear": inv.e(Integer.parseInt(a[1])); break;
                case "scroll": inv.b(Integer.parseInt(a[1])); break;
                case "pick": inv.a(Integer.parseInt(a[1]), false); break;
                case "take": result = show(inv.a(Integer.parseInt(a[1]), Integer.parseInt(a[2]))); break;
                case "block": result = Float.floatToIntBits(inv.a(uu.m[Integer.parseInt(a[1])])) + "," + inv.b(uu.m[Integer.parseInt(a[1])]) + "," + inv.a((sn) null); break;
                default: break;
            }
            StringBuilder s = new StringBuilder();
            for (int j = 0; j < 40; j++) s.append(j == 0 ? "" : ",").append(show(inv.f_(j)));
            out.append(out.length() == 1 ? "" : ",").append("[[" + result + "]," + inv.c + "," + inv.f() + ",[" + s + "]," + takeLog() + "]");
        }
        System.out.println(out.append("]"));
    }

    /** furnace remote ticks input fuel output edits; an edit is "tick:slot=stack" */
    static void furnace(String[] p) throws Exception {
        ItemsWorld w = ItemsWorld.create();
        w.B = p[1].equals("1");
        sk f = tile(new sk(), w);
        w.tile = f;
        w.put(0, 0, 0, 61, 3);
        for (int i = 0; i < 3; i++) f.a(i, stack(p[3 + i]));
        Map<Integer, List<String>> edits = new HashMap<>();
        if (p.length > 6) for (String e : p[6].split(",")) {
            int split = e.indexOf(':');
            edits.computeIfAbsent(Integer.parseInt(e.substring(0, split)), k -> new ArrayList<>()).add(e.substring(split + 1));
        }
        StringBuilder out = new StringBuilder("[");
        String last = "";
        for (int tick = 0; tick < Integer.parseInt(p[2]); tick++) {
            for (String e : edits.getOrDefault(tick, List.of())) f.a(Integer.parseInt(e.substring(0, 1)), stack(e.substring(2)));
            w.saved = false;
            f.n_();
            String state = "[" + f.a + "," + f.b + "," + f.c + "," + w.saved + "," + w.a(0, 0, 0) + "," + w.e(0, 0, 0) + "," + show(f.f_(0)) + "," + show(f.f_(1)) + "," + show(f.f_(2))
                + "," + f.b(24) + "," + f.c(12) + "]";
            out.append(tick == 0 ? "" : ",").append(state);
        }
        System.out.println(out.append("]"));
    }

    /** dispense seed times slots */
    static void dispense(String[] p) throws Exception {
        az d = tile(new az(), ItemsWorld.create());
        set(d, az.class, "b", new Random(Long.parseLong(p[1])));
        String[] slots = p[3].split(",");
        for (int i = 0; i < 9; i++) d.a(i, stack(slots[i]));
        StringBuilder out = new StringBuilder("[");
        for (int n = 0; n < Integer.parseInt(p[2]); n++) out.append(n == 0 ? "" : ",").append(show(d.b()));
        for (int i = 0; i < 9; i++) out.append(",").append(show(d.f_(i)));
        System.out.println(out.append("]"));
    }

    // ---- maps ----

    /** mapnet dimension step,...  A step is "p<id>.<bytes in hex>" for a packet or "d<id>" for a held map being drawn. */
    static void mapPackets(String[] p) throws Exception {
        ItemsWorld w = ItemsWorld.create();
        xa provider = xa.a(Integer.parseInt(p[1]));
        provider.g = Integer.parseInt(p[1]);
        set(w, fd.class, "t", provider);
        StringBuilder out = new StringBuilder("[");
        for (String step : p[2].split(",")) {
            int shown = -1;
            if (step.charAt(0) == 'p') {
                int dot = step.indexOf('.');
                byte[] bytes = new byte[(step.length() - dot - 1) / 2];
                for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) Integer.parseInt(step.substring(dot + 1 + i * 2, dot + 3 + i * 2), 16);
                wr.a(Short.parseShort(step.substring(1, dot)), w).a(bytes);
            } else {
                iz item = new iz(358, 1, Integer.parseInt(step.substring(1)));
                gm.bb.a(item, w);
                shown = item.i();
            }
            StringBuilder maps = new StringBuilder();
            for (int id = 0; id < 400; id++) {
                iu data = (iu) w.data.get("map_" + id);
                if (data == null) continue;
                StringBuilder markers = new StringBuilder();
                for (Object o : data.i) {
                    ax m = (ax) o;
                    markers.append(markers.length() == 0 ? "" : ",").append("[" + m.a + "," + m.b + "," + m.c + "," + m.d + "]");
                }
                maps.append(maps.length() == 0 ? "" : ",").append("[" + id + "," + data.b + "," + data.c + "," + data.e + "," + data.d + ",["
                    + markers + "]," + java.util.Arrays.hashCode(data.f) + "]");
            }
            out.append(out.length() == 1 ? "" : ",").append("[" + shown + ",[" + maps + "]]");
        }
        System.out.println(out.append("]"));
    }

    /** map make|craft|have centerX centerZ scale mapDimension dimension landSeed players step,...
     *  A step is "holder:inHand:player states"; a state is "x/z/yaw/dimension/carries/dead", joined by "+". */
    static void map(String[] p) throws Exception {
        ItemsWorld w = ItemsWorld.create();
        int dimension = Integer.parseInt(p[6]);
        xa provider = xa.a(dimension == -1 ? -1 : 0);
        provider.g = dimension;
        provider.e = dimension == -1;
        set(w, fd.class, "t", provider);
        w.landSeed = Integer.parseInt(p[7]);
        int count = Integer.parseInt(p[8]);
        ItemsPlayer[] players = new ItemsPlayer[count];
        for (int i = 0; i < count; i++) players[i] = player(w);
        iz item = new iz(358, 1, 7);
        iu data = null;
        if (p[1].equals("have")) {
            data = new iu("map_7");
            data.b = Integer.parseInt(p[2]);
            data.c = Integer.parseInt(p[3]);
            data.e = Byte.parseByte(p[4]);
            data.d = Byte.parseByte(p[5]);
            w.a("map_7", data);
        } else if (p[1].equals("craft")) {
            players[0].aM = Double.parseDouble(p[2]);
            players[0].aO = Double.parseDouble(p[3]);
            gm.c[358].b(item, w, players[0]);
        }
        StringBuilder out = new StringBuilder("[");
        for (String step : p[9].split(",")) {
            String[] s = step.split(":");
            String[] states = s[2].split("\\+");
            for (int i = 0; i < count; i++) {
                String[] q = states[i].split("/");
                players[i].aM = Double.parseDouble(q[0]);
                players[i].aO = Double.parseDouble(q[1]);
                players[i].aS = Float.parseFloat(q[2]);
                players[i].m = Integer.parseInt(q[3]);
                players[i].c.a[3] = q[4].equals("1") ? item : null;
                players[i].be = q[5].equals("1");
            }
            gm.c[358].a(item, w, players[Integer.parseInt(s[0])], 3, s[1].equals("1"));
            data = (iu) w.data.get("map_" + item.i());
            StringBuilder markers = new StringBuilder();
            for (Object o : data.i) {
                ax m = (ax) o;
                markers.append(markers.length() == 0 ? "" : ",").append("[" + m.a + "," + m.b + "," + m.c + "," + m.d + "]");
            }
            // Dirty rows of the first viewer, then a hash over all pixels.
            StringBuilder dirty = new StringBuilder();
            for (Object v : data.h) dirty.append(dirty.length() == 0 ? "" : ",").append(java.util.Arrays.hashCode(((si) v).b) * 31 + java.util.Arrays.hashCode(((si) v).c));
            out.append(out.length() == 1 ? "" : ",").append("[" + item.i() + "," + data.b + "," + data.c + "," + data.e + "," + data.d + "," + data.g + ",["
                + markers + "],[" + dirty + "]," + java.util.Arrays.hashCode(data.f) + "]");
        }
        System.out.println(out.append("]"));
    }
}

/** A world of loose blocks. Calls made by an item are logged; calls from inside block code are not. */
class ItemsWorld extends fd {
    Map<List<Integer>, int[]> cells;
    Map<String, hm> data;
    int nextId, floor, base, landSeed;
    boolean buildable, saved;
    String ray;
    ow tile;

    private ItemsWorld() { super((fd) null, (xa) null); }

    static ItemsWorld create() throws Exception {
        ItemsWorld w = ItemsOracle.blank(ItemsWorld.class);
        w.cells = new HashMap<>();
        w.data = new HashMap<>();
        w.floor = -1000;
        w.r = new Random(0);
        ItemsOracle.set(w, fd.class, "t", xa.a(0));
        ItemsOracle.set(w, fd.class, "u", new ArrayList<>(List.of(listener())));
        return w;
    }

    static Object listener() {
        return Proxy.newProxyInstance(ItemsWorld.class.getClassLoader(), new Class<?>[] {pm.class}, (self, method, a) -> {
            if (!method.getName().equals("a") || a == null) return null;
            if (a.length == 6 && a[0] instanceof String) ItemsOracle.log("sound", a[0], a[1], a[2], a[3], a[4], a[5]);
            else if (a.length == 7) ItemsOracle.log("particle", a[0]);
            else if (a.length == 6) ItemsOracle.log("aux", a[1], a[2], a[3], a[4], a[5]);
            return null;
        });
    }

    /** Log a call when the code that made it is an item class. */
    static Class<?> caller() { return ItemsOracle.WALKER.walk(s -> s.skip(2).findFirst().get().getDeclaringClass()); }
    static void item(Class<?> from, Object... parts) { if (gm.class.isAssignableFrom(from)) ItemsOracle.log(parts); }

    void put(int x, int y, int z, int id, int meta) { cells.put(List.of(x, y, z), new int[] {id, meta}); }

    /** A repeater placed next to power asks for a tick. That is the block's business; an item asking is logged. */
    public void c(int x, int y, int z, int id, int delay) { item(caller(), "schedule", x, y, z, id, delay); }

    public int a(int x, int y, int z) {
        int[] c = cells.get(List.of(x, y, z));
        return c != null ? c[0] : y <= floor ? base : 0;
    }
    public int e(int x, int y, int z) {
        int[] c = cells.get(List.of(x, y, z));
        return c != null ? c[1] : 0;
    }
    public boolean f(int x, int y, int z, int id) {
        item(caller(), "setid", x, y, z, id);
        put(x, y, z, id, 0);
        return true;
    }
    public boolean b(int x, int y, int z, int id, int meta) {
        item(caller(), "set", x, y, z, id, meta);
        put(x, y, z, id, meta);
        return true;
    }
    public void d(int x, int y, int z, int meta) {
        if (caller() == ni.class) ItemsOracle.log("ripen", x, y, z);
        put(x, y, z, a(x, y, z), meta);
    }
    public boolean c(int x, int y, int z, int id) {
        if (caller() == he.class) ItemsOracle.log("grow", x, y, z);
        put(x, y, z, id, 0);
        return true;
    }
    public boolean a(int x, int y, int z, int id, int meta) { put(x, y, z, id, meta); return true; }
    public void i(int x, int y, int z, int id) { item(caller(), "notify", x, y, z, id); }
    public boolean a(int id, int x, int y, int z, boolean ignoreEntities, int side) {
        item(caller(), "can_build", id, x, y, z, side);
        return buildable;
    }
    public vf a(bt from, bt to, boolean liquids) {
        ItemsOracle.log("ray", from.a, from.b, from.c, to.a, to.b, to.c, liquids);
        if (ray.equals("-")) return null;
        String[] p = ray.split(",");
        return new vf(Integer.parseInt(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3]), bt.b(0, 0, 0));
    }
    public boolean b(sn e) {
        if (e instanceof fz) ItemsOracle.log("spawn", "boat", e.aJ, e.aK, e.aL);
        else if (e instanceof yl) ItemsOracle.log("spawn", "minecart", e.aJ, e.aK, e.aL, ((yl) e).d);
        else if (e instanceof qv) ItemsOracle.log("painting", ((qv) e).b, ((qv) e).c, ((qv) e).d, ((qv) e).a);
        else if (gm.class.isAssignableFrom(caller())) ItemsOracle.log("spawn", e instanceof sl ? "arrow" : e instanceof by ? "snowball" : e instanceof vv ? "egg" : e instanceof lx ? "hook" : "?");
        return true;
    }
    public List a(sn e, eq box) { return new ArrayList(); }
    public List b(sn e, eq box) { return new ArrayList(); }

    public ow b(int x, int y, int z) {
        if (tile != null) return tile;
        int id = a(x, y, z);
        ow t = id == 84 ? new eg() : id == 63 || id == 68 ? new yk() : null;
        if (t != null) { t.d = this; t.e = x; t.f = y; t.g = z; }
        return t;
    }
    public void a(int x, int y, int z, ow t) { }
    public void b(int x, int y, int z, ow t) {
        saved = true;
        if (t instanceof eg) ItemsOracle.log("record", x, y, z, ((eg) t).a);
    }

    public hm a(Class type, String name) { return data.get(name); }
    public void a(String name, hm value) { data.put(name, value); }
    public int b(String kind) { return nextId++; }
    public ei x() {
        ei info = new ei(0, "");
        info.a(-37); info.b(64); info.c(81);
        return info;
    }

    public lm b(int x, int z) {
        try {
            ItemsChunk c = ItemsOracle.blank(ItemsChunk.class);
            c.baseX = x >> 4 << 4;
            c.baseZ = z >> 4 << 4;
            c.seed = landSeed;
            return c;
        } catch (Exception e) { throw new RuntimeException(e); }
    }
}

/** Made-up land for maps; `Land` in items_probe.rs has the same formulas. */
class ItemsChunk extends lm {
    int baseX, baseZ, seed;
    private ItemsChunk() { super(null, 0, 0); }

    int mix(int x, int y, int z) {
        int h = x * 73428767 ^ y * 912931 ^ z * 42317861 ^ seed * 19349663;
        h = (h ^ h >>> 13) * 1274126177;
        return (h ^ h >>> 16) & 0x7fffffff;
    }
    public int b(int lx, int lz) {
        int x = baseX + lx, z = baseZ + lz;
        if (mix(x, 2, z) % 97 == 0) return 0;
        return 30 + mix(x >> 3, 0, z >> 3) % 24 + mix(x, 1, z) % 3;
    }
    public int a(int lx, int y, int lz) {
        int x = baseX + lx, z = baseZ + lz, top = b(lx, lz);
        if (y < 0 || y >= top) return 0;
        if (y < 5) return 7;
        if (mix(x >> 3, 3, z >> 3) % 3 == 0) return y > top - 2 - mix(x >> 2, 4, z >> 2) % 12 ? 9 : 12;
        return y > top - 4 ? mix(x >> 1, y, z >> 1) % 97 : 1;
    }
}

class ItemsPlayer extends gs {
    private ItemsPlayer() { super(null); }
    public void v() { }
    public void a(iz s) { if (s != null) ItemsOracle.log("drop", s.c, s.a, s.i()); }
    public void a(vr stat, int n) { if (stat != null) ItemsOracle.log("stat", stat.e, n); }
    public void a(yk sign) { ItemsOracle.log("sign", sign.e, sign.f, sign.g); }
    public void c(int amount) { ItemsOracle.log("heal", amount); }
    public void J() { ItemsOracle.log("swing"); }
}

class ItemsHook extends lx {
    int wear;
    private ItemsHook() { super(null); }
    public int k() { ItemsOracle.log("reel"); return wear; }
}

class ItemsPig extends wh {
    boolean saddled;
    private ItemsPig() { super(null); }
    public boolean v() { return saddled; }
    public void a(boolean on) { saddled = on; }
}

class ItemsSheep extends dl {
    boolean sheared;
    int color;
    private ItemsSheep() { super(null); }
    public boolean s() { return sheared; }
    public int r() { return color; }
    public void e_(int c) { color = c; }
}
