import java.awt.image.BufferedImage;
import java.lang.reflect.*;
import java.util.*;
import net.minecraft.client.Minecraft;
import org.lwjgl.opengl.GL11;

/**
 * What the player sees, for tools/test_live_parity.py: Beta's own camera, entity, tile entity, hand and overlay
 * drawing on the recording GL11 of tools/oracle/models, halfway to the next tick, put into a few numbers for each layer.
 */
public class LiveEyes implements GameOracle.Eyes {
    static final class Textures extends EntityModelOracle.FakeTextures { public void a() { } }

    /** Nothing is out of view. */
    static final yn EVERYWHERE = new yn() {
        public boolean a(eq box) { return true; }
        public void a(double x, double y, double z) { }
    };

    Minecraft mc;

    public void enter(Minecraft mc) throws Exception {
        this.mc = mc;
        GL11.normalize = false;
        GL11.reset();
        Textures t = (Textures) GameOracle.blank(Textures.class);
        GameOracle.set(EntityModelOracle.FakeTextures.class, t, "ids", new HashMap<String, Integer>());
        GL11.textureNames.clear();
        mc.p = t;
        name(t, "font/default.png");
        mc.q = new sj(mc.z, "/font/default.png", t);
        name(t, "dynamic/map");
        mc.t.c = th.a.f = new GameOracle.Arm(mc);
        GameOracle.set(px.class, mc.t, "t", 4f);
        GameOracle.set(px.class, mc.t, "u", 4f);
        GameOracle.set(px.class, mc.t, "E", 1.0);
        GameOracle.set(n.class, mc.g, "l", t);
        GameOracle.set(n.class, mc.g, "a", new ArrayList<Object>());
        // These make their models on first use.
        Object warm = th.a; warm = ll.a;
    }

    public void before() throws Exception { Facts.before(mc); }
    public void after() throws Exception { Facts.after(mc); Facts.tell(GameOracle.out); }
    public void place(String kind) { Facts.sound(kind); }

    static void name(Textures t, String next) throws Exception { GameOracle.set(EntityModelOracle.FakeTextures.class, t, "nextUpload", next); }

    void call(Class<?> c, Object o, String method, Object... a) throws Exception {
        Class<?>[] types = new Class<?>[a.length];
        for (int n = 0; n < a.length; n++) types[n] = a[n] instanceof Float ? float.class : int.class;
        Method m = c.getDeclaredMethod(method, types);
        m.setAccessible(true);
        m.invoke(o, a);
    }

    /** The world's chunks while drawing: one that is not there is empty, and is not made. */
    record Drawn(cl chunks, lm empty) implements cl {
        public boolean a(int x, int z) { return chunks.a(x, z); }
        public lm b(int x, int z) { return chunks.a(x, z) ? chunks.b(x, z) : empty; }
        public lm c(int x, int z) { return b(x, z); }
        public void a(cl from, int x, int z) { }
        public boolean a(boolean all, yb progress) { return true; }
        public boolean a() { return false; }
        public boolean b() { return false; }
        public String c() { return "drawn"; }
    }

    /** The shadow of a thing that is new makes Beta load land on the way from 0, 0, 0; see docs/KNOWN_DIFFERENCES.md. */
    public void look(float partial, int pointerX, int pointerY, List<String> out) throws Exception {
        call(px.class, mc.t, "a", partial); // Aiming in each frame does make land.
        Object chunks = GameOracle.get(fd.class, mc.f, "v");
        GameOracle.set(fd.class, mc.f, "v", new Drawn((cl) chunks, new li(mc.f, new byte[32768], 0, 0)));
        try { draw(partial, pointerX, pointerY, out); } finally { GameOracle.set(fd.class, mc.f, "v", chunks); }
    }

    @SuppressWarnings("unchecked")
    void draw(float partial, int pointerX, int pointerY, List<String> out) throws Exception {
        ls who = mc.i;
        StringBuilder s = new StringBuilder("  view eye");
        // The world is drawn around the place since the last tick, but the camera backs away from the place since the last move.
        for (double v : new double[]{who.bl + (who.aM - who.bl) * partial, who.bm + (who.aN - who.bm) * partial, who.bn + (who.aO - who.bn) * partial}) number(s, v);
        out.add(s.toString());
        s = new StringBuilder("  view moved-eye");
        for (double v : new double[]{who.aJ + (who.aM - who.aJ) * partial, who.aK + (who.aN - who.aK) * partial, who.aL + (who.aO - who.aL) * partial}) number(s, v);
        out.add(s.toString());
        fresh();
        call(px.class, mc.t, "a", partial, 0);
        matrix("camera", out);
        s = new StringBuilder("  view fov");
        number(s, org.lwjgl.util.glu.GLU.fov);
        out.add(s.toString());
        fresh();
        call(px.class, mc.t, "e", partial);
        if (mc.z.f) call(px.class, mc.t, "f", partial);
        matrix("hand", out);

        List<Object> tiles = (List<Object>) GameOracle.get(n.class, mc.g, "a");
        tiles.clear();
        for (Object o : mc.f.c) if (!(o instanceof uk) && ll.a.a((ow) o)) tiles.add(o);
        for (Object o : mc.f.c) if (o instanceof uk) tiles.add(o);
        fresh();
        u.b();
        mc.g.a(who.e(partial), EVERYWHERE, partial);
        layers("entities", 0, out);
        boolean first = !mc.z.A && !who.N();
        if (first && !mc.z.z) {
            fresh();
            GL11.glBlendFunc(770, 771); // Drawing the world leaves this set.
            mc.t.c.a(partial);
            layers("hand", 0, out);
        }
        if (first) {
            fresh();
            mc.t.c.b(partial);
            layers("overlays", 0, out);
        }
        if (mc.r instanceof ue) {
            GameOracle.set(ue.class, mc.r, "l", (float) (pointerX * mc.r.c / mc.d));
            GameOracle.set(ue.class, mc.r, "m", (float) (mc.r.d - pointerY * mc.r.d / mc.e - 1));
            fresh();
            call(ue.class, mc.r, "a", partial);
            layers("figure", 1, out); // The first is the window behind him.
        }
    }

    /** A new recording. What the first slime switches on stays on. */
    static void fresh() {
        GL11.normalize |= GL11.enabled.contains(2977);
        GL11.reset();
    }

    static void number(StringBuilder s, double v) { s.append(' ').append(Math.round(v * 1e5)); }

    static void matrix(String name, List<String> out) {
        StringBuilder s = new StringBuilder("  view ").append(name);
        for (double v : GL11.matrix()) number(s, v);
        out.add(s.toString());
    }

    static void layers(String stage, int skip, List<String> out) {
        String state = null;
        GL11.Draw last = null;
        List<double[]> vertices = new ArrayList<>();
        for (GL11.Draw d : GL11.draws) {
            if (d.vert.length == 0 || skip-- > 0) continue;
            // Beta draws the block around the head twice in a row, which leaves the same picture as once.
            if (stage.equals("overlays") && last != null && last.state.equals(d.state) && d.state.contains("|off|") && Arrays.equals(last.vert, d.vert)) continue;
            last = d;
            String next = d.mode == 4 || d.mode == 5 ? d.state.replace("|770,772|", "|770,1|") : "line";
            if (!next.equals(state) || state.equals("line")) { layer(stage, state, vertices, out); vertices.clear(); state = next; }
            List<double[]> all = new ArrayList<>();
            for (int n = 0; n < d.vert.length; n += 9) all.add(Arrays.copyOfRange(d.vert, n, n + 9));
            // Strips are walked two vertices at a time; each step is one quad.
            if (d.mode == 5) for (int n = 0; n + 3 < all.size(); n += 2) for (int k : new int[]{1, 3, 2, 1, 2, 0}) vertices.add(all.get(n + k));
            else vertices.addAll(all);
        }
        layer(stage, state, vertices, out);
    }

    /** How many vertices, and for each of x y z u v r g b a the mean and the mean distance from it. */
    static void layer(String stage, String state, List<double[]> vertices, List<String> out) {
        if (vertices.isEmpty()) return;
        StringBuilder s = new StringBuilder("  view ").append(stage).append(' ').append(state).append(' ').append(vertices.size());
        for (int k = 0; k < 9; k++) {
            boolean hidden = state.contains("misc/shadow.png") && k >= 5 && k < 8 || (state.startsWith("|") || state.equals("line")) && (k == 3 || k == 4);
            double mean = 0, spread = 0;
            if (!hidden) {
                for (double[] v : vertices) mean += v[k];
                mean /= vertices.size();
                for (double[] v : vertices) spread += Math.abs(v[k] - mean);
            }
            number(s, mean);
            number(s, spread / vertices.size());
        }
        out.add(s.toString());
    }
}
