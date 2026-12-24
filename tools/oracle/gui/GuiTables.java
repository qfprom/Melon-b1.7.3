import java.io.PrintStream;

/** Dumps the numbers the GUI needs about items, blocks, statistics and achievements. */
public class GuiTables {
    /** Every damage value with a meaning, then samples of those beyond. */
    static final int[] DAMAGES = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 31, 255, 1000 };

    static void dump(PrintStream o) throws Exception {
        for (int id = 1; id < gm.c.length; id++) {
            gm g = gm.c[id];
            if (g == null) continue;
            StringBuilder icons = new StringBuilder(), colors = new StringBuilder(), names = new StringBuilder();
            for (int d : DAMAGES) {
                iz s = new iz(id, 1, d);
                int icon = -1;
                String name = "?";
                try { icon = s.b(); } catch (Throwable t) { }
                try { name = s.l(); } catch (Throwable t) { }
                icons.append(d == 0 ? "" : ",").append(icon);
                colors.append(d == 0 ? "" : ",").append(g.f(d));
                names.append(d == 0 ? "" : ",").append(name);
            }
            o.println("item " + id + " max=" + g.f() + " stack=" + g.d() + " sub=" + g.e() + " base=" + g.a() + " icons=" + icons + " colors=" + colors + " names=" + names
                + " statname=" + g.k().replace(' ', '_'));
        }
        for (int id = 1; id < 256; id++) {
            uu b = uu.m[id];
            if (b == null) continue;
            b.g();
            StringBuilder t = new StringBuilder(), c = new StringBuilder();
            for (int d : DAMAGES) {
                for (int f = 0; f < 6; f++) {
                    int x = -1;
                    try { x = b.a(f, d); } catch (Throwable e) { }
                    t.append(t.length() == 0 ? "" : ",").append(x);
                }
                c.append(d == 0 ? "" : ",").append(b.b(d));
            }
            StringBuilder f = new StringBuilder();
            for (int i = 0; i < 6; i++) f.append(i == 0 ? "" : ",").append(b.a(i));
            o.println("block " + id + " render=" + b.b() + " icon=" + b.bm + " box=" + b.bs + "," + b.bt + "," + b.bu + "," + b.bv + "," + b.bw + "," + b.bx + " colors=" + c
                + " plain=" + f + " faces=" + t);
        }
        for (Object x : jl.c) o.println("general " + ((vr) x).e);
        for (Object x : jl.d) o.println("itemstat " + ((tw) x).a() + " " + ((vr) x).e);
        for (Object x : jl.e) o.println("blockstat " + ((tw) x).a() + " " + ((vr) x).e);
        vr[][] m = { jl.C, jl.D, jl.E, jl.F };
        for (int k = 0; k < 4; k++)
            for (int i = 0; i < m[k].length; i++)
                if (m[k][i] != null) o.println("map " + k + " " + i + " " + m[k][i].e);
        for (Object x : ep.e) {
            ny a = (ny) x;
            o.println("ach " + a.e + " " + a.a + " " + a.b + " " + (a.c == null ? -1 : a.c.e - 5242880) + " " + a.d.c + " " + a.d.i() + " " + a.f());
        }
        o.println("bounds " + ep.a + " " + ep.b + " " + ep.c + " " + ep.d);
        for (Object r : hk.a().b()) {
            boolean shaped = r instanceof is;
            Object[] parts = shaped ? (Object[]) GuiOracle.field(is.class, "d", null).get(r) : ((java.util.List<?>) GuiOracle.field(tt.class, "b", java.util.List.class).get(r)).toArray();
            StringBuilder t = new StringBuilder("recipe " + (shaped ? GuiOracle.field(is.class, "b", int.class).get(r) : 0));
            for (Object part : parts) t.append(' ').append(part == null ? "-" : ((iz) part).c + "_" + ((iz) part).i());
            o.println(t);
        }
        for (int i = 0; i < 256; i++) o.println("key " + i + " " + org.lwjgl.input.Keyboard.getKeyName(i));
        o.flush();
    }
}
