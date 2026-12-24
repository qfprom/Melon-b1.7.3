import java.lang.reflect.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicLong;
import net.minecraft.client.Minecraft;

/**
 * The real local player in the scenes of ObjectsOracle: his mouse clicks go through the client's own click
 * method and the survival controller. Commands are documented in tools/using_cases.py.
 */
public class UsingOracle {
    static Me me;
    static Client mc;
    static long turn;

    /**
     * Start the unseeded randomness anew before each block set, click and tick. Placed dispensers and the like make
     * generators of their own, which must not shift what comes later.
     */
    static void turn() { Det.reset(turn++); }

    static void reset(long seed) { me = null; mc = null; turn = seed; ObjectsOracle.set(null, gm.class, "b", new Random(seed)); }

    static Me join(fd w) {
        try {
            mc = (Client) blank(Client.class);
            mc.f = w;
            mc.z = new kv();
            mc.t = (px) blank(px.class);
            ObjectsOracle.set(mc.t, px.class, "j", mc);
            mc.t.c = (ra) blank(ra.class);
            mc.B = (yo) blank(yo.class);
            mc.I = (xi) blank(xi.class);
            ObjectsOracle.set(mc.I, xi.class, "a", new HashMap<Object, Object>(Map.of(ep.f, 1)));
            me = new Me(mc, w);
            me.a = new lr(mc.z);
            mc.h = me; mc.i = me; mc.c = new os(mc);
            return me;
        } catch (Exception e) { throw new RuntimeException(e); }
    }

    static int i(String s) { return Integer.parseInt(s); }

    static void run(String[] p) {
        if (!me.W()) return; // The game over screen has the mouse now.
        turn();
        switch (p[0]) {
            case "give" -> me.c.a[i(p[1])] = new iz(i(p[2]), i(p[3]), i(p[4]));
            case "wear" -> me.c.b[i(p[1])] = new iz(i(p[2]), 1, i(p[3]));
            case "select" -> me.c.c = i(p[1]);
            case "look" -> { me.aS = Float.parseFloat(p[1]); me.aT = Float.parseFloat(p[2]); }
            case "click" -> { if (mc.r == null) click(p[1].equals("r") ? 1 : 0); }
            case "drop" -> { if (mc.r == null) me.D(); }
            case "slot" -> { if (me.e != me.d && i(p[1]) < me.e.e.size()) mc.c.a(me.e.f, i(p[1]), i(p[2]), p[3].equals("1"), me); }
            case "close" -> { if (mc.r != null) me.r(); }
            default -> throw new IllegalArgumentException(p[0]);
        }
    }

    static void click(int button) {
        mc.t.a(1.0F);
        ObjectsOracle.set(mc, Minecraft.class, "W", 0);
        try {
            Method m = Minecraft.class.getDeclaredMethod("a", int.class);
            m.setAccessible(true);
            m.invoke(mc, button);
        } catch (InvocationTargetException e) { throw new RuntimeException(e.getCause());
        } catch (Exception e) { throw new RuntimeException(e); }
    }

    static String stack(iz s) { return s == null ? "0" : "\"" + s.c + "x" + s.a + ":" + s.i() + "\""; }

    static String rng(Random r) { return "\"" + Long.toHexString(((AtomicLong) ObjectsOracle.get(r, Random.class, "seed")).get()) + "\""; }

    /** What only this player has, as JSON. */
    static String state() {
        if (me == null) return "null";
        StringJoiner s = new StringJoiner(",", "{", "}");
        StringJoiner slots = new StringJoiner(",", "[", "]");
        for (iz[] row : new iz[][]{me.c.a, me.c.b}) for (iz t : row) slots.add(stack(t));
        s.add("\"slots\":" + slots).add("\"cursor\":" + stack(me.c.i())).add("\"held\":" + me.c.c);
        s.add("\"swing\":[" + me.j + "," + me.k + "]");
        s.add("\"screen\":\"" + mc.screen() + "\"");
        StringJoiner counts = new StringJoiner(",", "{", "}");
        for (var e : me.counts.entrySet()) counts.add("\"" + e.getKey() + "\":" + e.getValue());
        me.counts.clear();
        s.add("\"stats\":" + counts);
        List<String> tiles = new ArrayList<>();
        for (Object o : ObjectsOracle.w.c) if (o instanceof lw c) {
            ow t = (ow) o;
            StringBuilder b = new StringBuilder("\"" + t.e + " " + t.f + " " + t.g);
            for (int n = 0; n < c.a(); n++) if (c.f_(n) != null) b.append(' ').append(n).append('=').append(c.f_(n).c).append('x').append(c.f_(n).a);
            tiles.add(b.append('"').toString());
        } else if (o instanceof eg r) tiles.add("\"" + r.e + " " + r.f + " " + r.g + " record " + r.a + "\"");
        for (Object o : ObjectsOracle.w.b) if (o instanceof yl c && c.d == 1) {
            StringBuilder b = new StringBuilder("\"cart " + ObjectsOracle.ref(c));
            for (int n = 0; n < 27; n++) if (c.f_(n) != null) b.append(' ').append(n).append('=').append(c.f_(n).c).append('x').append(c.f_(n).a);
            tiles.add(b.append('"').toString());
        }
        Collections.sort(tiles);
        s.add("\"stores\":" + tiles);
        s.add("\"world_random\":" + rng(ObjectsOracle.w.r)).add("\"item_random\":" + rng((Random) ObjectsOracle.get(null, gm.class, "b"))).add("\"own_random\":" + rng(me.bs));
        s.add("\"health\":" + me.Y);
        return s.toString();
    }

    static Object blank(Class<?> c) throws Exception {
        Class<?> u = Class.forName("sun.misc.Unsafe");
        Field f = u.getDeclaredField("theUnsafe"); f.setAccessible(true);
        return u.getMethod("allocateInstance", Class.class).invoke(f.get(null), c);
    }

    static class Me extends dc {
        Map<Integer, Integer> counts = new TreeMap<>();
        Me(Minecraft mc, fd w) { super(mc, w, new gr("Tester", ""), 0); }
        public void a(vr v, int n) { if (counts != null && v != null) counts.merge(v.e, n, Integer::sum); }
        public void b(String key) { ObjectsOracle.log.sounds.add("[\"chat\",\"" + key + "\"]"); }
        /** In the game this only starts the picture of the item flying to him. */
        public void b(sn thing, int n) {
            ObjectsOracle.log.sounds.add("[\"picked up\"," + ObjectsOracle.ref(thing) + "," + n + "]");
        }
    }

    /** Just enough of the client for the player and his controller. Never started. */
    static class Client extends Minecraft {
        Client() { super(null, null, null, 1, 1, false); }
        public void a(mh crash) { }
        public void m() { }
        public void a(da next) {
            if (r instanceof id g) c.a(g.j.f, h);
            r = next;
            if (next instanceof id g) h.e = g.j;
        }
        String screen() {
            if (r == null) return "none";
            if (r instanceof id g) return "window " + g.j.e.size();
            if (r instanceof yc) { yk s = (yk) ObjectsOracle.get(r, yc.class, "i"); return "sign " + s.e + " " + s.f + " " + s.g; }
            return r.getClass().getName();
        }
    }
}
