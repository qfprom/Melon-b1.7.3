import java.lang.reflect.*;
import java.util.*;
import org.lwjgl.opengl.GL11;

/** Dumps the numeric data behind the entity renderers: model boxes, block and item icon tables, colours. */
public class ModelTableOracle {
    static Object get(Object o, Class<?> c, String n) throws Exception { Field f = c.getDeclaredField(n); f.setAccessible(true); return f.get(o); }

    static String num(double v) { double r = Math.round(v * 100000) / 100000.0; return r == 0 ? "0" : Double.toString(r); }

    /** Every damage value that shows, and some past them. */
    static final int[] DAMAGES = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 31, 32, 255, 1000};

    /** Recovers origin, size and inflation of a box from its corners and texture rectangles. */
    static String box(ps p, String field) throws Exception {
        ib[] v = (ib[]) get(p, ps.class, "j");
        tz[] q = (tz[]) get(p, ps.class, "k");
        // back face: u spans the width, v spans the height; left face: u spans the depth. All inset by 0.1 texel.
        ib[] back = q[4].a, left = q[1].a;
        int w = span(back, true, 64), h = span(back, false, 32), d = span(left, true, 64);
        double x0 = 1e9, x1 = -1e9, y0 = 1e9, z0 = 1e9;
        for (ib c : v) { x0 = Math.min(x0, c.a.a); x1 = Math.max(x1, c.a.a); y0 = Math.min(y0, c.a.b); z0 = Math.min(z0, c.a.c); }
        double g = (x1 - x0 - w) / 2;
        return "{\"field\":\"" + field + "\",\"tex\":[" + get(p, ps.class, "l") + "," + get(p, ps.class, "m") + "],\"mirror\":" + p.g
            + ",\"origin\":[" + num(x0 + g) + "," + num(y0 + g) + "," + num(z0 + g) + "],\"size\":[" + w + "," + h + "," + d + "],\"inflate\":" + num(g)
            + ",\"pivot\":[" + p.a + "," + p.b + "," + p.c + "],\"rot\":[" + p.d + "," + p.e + "," + p.f + "]}";
    }
    static int span(ib[] f, boolean u, int size) {
        double a = 1e9, b = -1e9;
        for (ib c : f) { double t = u ? c.b : c.c; a = Math.min(a, t); b = Math.max(b, t); }
        return (int) Math.round((b - a) * size + 0.2);
    }

    static void model(String name, Object m) throws Exception {
        List<Object[]> parts = new ArrayList<>();
        for (Class<?> c = m.getClass(); c != null && c != Object.class; c = c.getSuperclass())
            for (Field f : c.getDeclaredFields()) {
                f.setAccessible(true);
                Object o = f.get(m);
                if (o instanceof ps) parts.add(new Object[]{o, f.getName()});
                if (o instanceof ps[]) for (int i = 0; i < ((ps[]) o).length; i++) if (((ps[]) o)[i] != null) parts.add(new Object[]{((ps[]) o)[i], f.getName() + i});
            }
        Map<Object, String> dumped = new IdentityHashMap<>();
        for (Object[] p : parts) dumped.put(p[0], box((ps) p[0], (String) p[1]));
        GL11.reset();
        if (m instanceof ko) ((ko) m).a(0, 0, 0, 0, 0, 0.0625f); else ((rf) m).a();
        List<String> out = new ArrayList<>();
        Set<Object> seen = Collections.newSetFromMap(new IdentityHashMap<>());
        for (int id : GL11.calledLists)
            for (Object[] p : parts) if ((Integer) get(p[0], ps.class, "o") == id && seen.add(p[0])) out.add(dumped.get(p[0]));
        int drawn = out.size();
        for (Object[] p : parts) if (seen.add(p[0])) out.add(dumped.get(p[0]));
        System.out.println("{\"kind\":\"model\",\"name\":\"" + name + "\",\"drawn\":" + drawn + ",\"parts\":[" + String.join(",", out) + "]}");
    }


    public static void main(String[] a) throws Exception {
        model("BIPED", new fh(0));
        model("BIPED_ARMOR", new fh(1f));
        model("BIPED_LEGGINGS", new fh(0.5f));
        model("SKELETON", new lc());
        model("PIG", new eh());
        model("PIG_SADDLE", new eh(0.5f));
        model("SHEEP", new mw());
        model("SHEEP_WOOL", new ea());
        model("COW", new hh());
        model("WOLF", new o());
        model("CHICKEN", new td());
        model("CREEPER", new il());
        model("CREEPER_CHARGE", new il(2f));
        model("SPIDER", new sc());
        model("SLIME_CORE", new no(16));
        model("SLIME_SHELL", new no(0));
        model("GHAST", new lo());
        model("SQUID", new wn());
        model("BOAT", new ez());
        model("MINECART", new nq());
        model("SIGN", new rf());
        for (int id = 1; id < 256; id++) {
            uu b = uu.m[id];
            if (b == null) continue;
            for (int meta : DAMAGES) {
                StringBuilder s = new StringBuilder("{\"kind\":\"block\",\"id\":" + id + ",\"meta\":" + meta);
                try {
                    int type = b.b();
                    b.g();
                    s.append(",\"type\":" + type + ",\"cube\":" + b.d() + ",\"solid3d\":" + cv.a(type));
                    s.append(",\"bounds\":[" + num(b.bs) + "," + num(b.bt) + "," + num(b.bu) + "," + num(b.bv) + "," + num(b.bw) + "," + num(b.bx) + "]");
                    s.append(",\"tex\":[");
                    for (int f = 0; f < 6; f++) s.append(f > 0 ? "," : "").append(type == 10 || type == 11 || type == 13 ? b.a(f) : b.a(f, type == 16 ? 1 : meta));
                    s.append("],\"color\":" + b.b(meta) + "}");
                    System.out.println(s);
                } catch (Throwable t) { System.err.println("block " + id + ":" + meta + " " + t); }
            }
        }
        for (int id = 1; id < gm.c.length; id++) {
            gm it = gm.c[id];
            if (it == null) continue;
            for (int dmg : DAMAGES) {
                try {
                    System.out.println("{\"kind\":\"item\",\"id\":" + id + ",\"dmg\":" + dmg + ",\"icon\":" + it.a(dmg) + ",\"color\":" + (it.f(dmg) & 0xffffff)
                        + ",\"tool\":" + it.b() + ",\"flip\":" + it.c() + ",\"armor\":" + (it instanceof wa ? ((wa) it).bm : -1) + "}");
                } catch (Throwable t) { if (dmg == 0) System.err.println("item " + id + " " + t); }
            }
        }
        for (float[] c : dl.a) System.out.println("{\"kind\":\"wool\",\"rgb\":[" + c[0] + "," + c[1] + "," + c[2] + "]}");
        for (dx c : dx.a) System.out.println("{\"kind\":\"map\",\"rgb\":" + (c == null ? 0 : c.p) + "}");
        for (iq p : iq.values()) System.out.println("{\"kind\":\"art\",\"name\":\"" + p.A + "\",\"v\":[" + p.B + "," + p.C + "," + p.D + "," + p.E + "]}");
    }
}
