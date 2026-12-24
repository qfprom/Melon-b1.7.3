import java.io.*;
import java.lang.reflect.*;
import java.net.Socket;
import java.util.*;
import net.minecraft.client.Minecraft;

/**
 * Plays a scripted session with the game's own network handler, client world and multiplayer player against our
 * server on 127.0.0.1. Only drawing, sound and menus are replaced. Argument: the port.
 * Output: one JSON object per check, and at the end the block hashes that the client sees.
 */
public class SessionOracle {
    static final PrintStream OUT = System.out;
    static final sun.misc.Unsafe UNSAFE = unsafe();
    static int port;

    static sun.misc.Unsafe unsafe() {
        try {
            Field f = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
            f.setAccessible(true);
            return (sun.misc.Unsafe) f.get(null);
        } catch (Exception e) { throw new RuntimeException(e); }
    }

    static Field field(Class<?> c, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    static int failures = 0;

    static void check(String name, boolean ok, Object detail) {
        if (!ok) failures++;
        OUT.println("{\"check\":\"" + name + "\",\"ok\":" + ok + ",\"detail\":\""
            + String.valueOf(detail).replace("\\", "/").replace("\"", "'").replaceAll("[^ -~]", "?") + "\"}");
        OUT.flush();
    }

    // Parts of the game that would draw or make noise.

    static class Input extends uo { }

    static class Chat extends uq {
        List<String> lines;
        Chat() { super(null); }
        @Override public void a(String s) { lines.add(s); }
        @Override public void c(String s) { lines.add(nh.a().a(s)); }
    }

    static class Stats extends xi {
        Stats() { super(null, null); }
        @Override public void a(vr v, int n) { }
        @Override public boolean a(ny a) { return true; }
    }

    static class Particles extends dn {
        Particles() { super(null, null); }
        @Override public void a(xw p) { }
    }

    static class Sound extends yo {
        @Override public void a(String s, float a, float b) { }
        @Override public void b(String s, float a, float b, float c, float d, float e) { }
    }

    static class Body extends tk {
        final Game game;
        Body(Game g, fd w, nb n) { super(g, w, g.k, n); game = g; a = game.input; }
        @Override public void a(lw chest) { e = new cd(c, chest); game.opened = "chest " + chest.c() + " " + chest.a(); }
        @Override public void a(int x, int y, int z) { e = new it(c, aI, x, y, z); game.opened = "workbench"; }
        @Override public void a(sk furnace) { e = new bm(c, furnace); game.opened = "furnace"; }
        @Override public void a(az trap) { e = new sh(c, trap); game.opened = "dispenser"; }
        @Override public void a(yk sign) { game.sign = sign; }
        /** Close the window like the inventory screen does. */
        void close() { e.a(this); r(); game.opened = null; }
    }

    static class Hands extends xk {
        final Game game;
        final nb net;
        Hands(Game g, nb n) { super(g, n); game = g; net = n; }
        @Override public gs b(fd w) { return new Body(game, w, net); }
    }

    static class Handler extends nb {
        Game game;
        int refused = 0, positions = 0;
        final List<Integer> status = new ArrayList<>();
        final List<Integer> bars = new ArrayList<>();
        Handler(Game g) throws Exception { super(g, "127.0.0.1", port); game = g; }
        @Override public void a(oj p) { if (!p.c) refused++; super.a(p); }
        @Override public void a(ig p) { positions++; super.a(p); }
        @Override public void a(jf p) { if (p.a == game.h.aD) status.add((int) p.b); super.a(p); }
        @Override public void a(mv p) { bars.add(p.b); super.a(p); }
        final List<Integer> gone = new ArrayList<>();
        @Override public void a(rv p) { gone.add(p.a); super.a(p); }
        /** Last reported yaw by entity ID. The shown one lags: a plain move stops the turn that is under way. */
        final Map<Integer, Float> yaws = new HashMap<>();
        @Override public void a(uh p) { if (p.g) yaws.put(p.a, p.e * 360 / 256f); super.a(p); }
        @Override public void a(rg p) { yaws.put(p.a, p.e * 360 / 256f); super.a(p); }
        @Override public void a(yr p) { game.kicked = p.a; super.a(p); }
        @Override public void a(String key, Object[] args) {
            if (game.kicked == null) game.kicked = key + (args != null && args.length > 0 ? " " + args[0] : "");
        }
    }

    static class Game extends Minecraft {
        Input input;
        String opened, kicked;
        yk sign;
        Handler net;
        String who;
        int idle;

        Game() { super(null, null, null, 0, 0, false); }

        static Game start(String name) throws Exception {
            Game g = fill((Game) UNSAFE.allocateInstance(Game.class), name);
            g.net = new Handler(g);
            g.net.b(new mp(name));
            return g;
        }

        /** Give a bare game its silent parts. */
        static Game fill(Game g, String name) throws Exception {
            g.who = name;
            g.k = new gr(name, "");
            g.input = new Input();
            g.I = (xi) UNSAFE.allocateInstance(Stats.class);
            Chat chat = (Chat) UNSAFE.allocateInstance(Chat.class);
            chat.lines = new ArrayList<>();
            g.v = chat;
            g.j = (dn) UNSAFE.allocateInstance(Particles.class);
            g.B = (yo) UNSAFE.allocateInstance(Sound.class);
            return g;
        }

        List<String> chat() { return ((Chat) v).lines; }
        Body body() { return (Body) h; }

        @Override public void a(mh m) { }
        @Override public void a(da screen) { }
        @Override public nb s() { return net; }

        /** What `Minecraft` does with a new world, without the renderer. */
        @Override public void a(fd w) {
            f = w;
            if (w == null) return;
            if (!(c instanceof Hands)) c = new Hands(this, net);
            if (h == null) {
                h = (dc) c.b(w);
                h.t_();
                c.a(h);
            } else {
                h.t_();
                w.b(h);
            }
            w.a(h);
            i = h;
        }

        @Override public void a(boolean b, int dimension) {
            br spawn = f.u();
            f.d();
            f.v();
            int id = h.aD;
            f.e(h);
            h = (dc) c.b(f);
            h.m = dimension;
            h.t_();
            c.a(h);
            f.a(h);
            h.aD = id;
            i = h;
        }

        void tick() {
            if (kicked != null) return;
            if (f == null) {
                net.a();
                return;
            }
            if (net.positions == 0 && idle++ % 20 == 19) net.b(new lz());
            c.c();
            f.q = 3;
            f.g();
            f.l();
        }

        // Shortcuts for the script.

        int block(int x, int y, int z) { return f.a(x, y, z); }
        int meta(int x, int y, int z) { return f.e(x, y, z); }
        String place() { return String.format(Locale.ROOT, "%.3f %.3f %.3f", h.aM, h.aW.b, h.aO); }
        void say(String s) { h.a(s); }
        void look(float yaw, float pitch) { h.aS = yaw; h.aT = pitch; }
        void hold(int slot) { h.c.c = slot; }
        boolean use(int x, int y, int z, int face) {
            iz s = h.c.b();
            boolean r = c.a(h, f, s, x, y, z, face);
            if (s != null && s.a == 0) h.c.a[h.c.c] = null;
            return r;
        }
        iz click(int slot, int button, boolean shift) { return c.a(h.e.f, slot, button, shift, h); }
        iz slot(int i) { return h.e.b(i).a(); }
        /**
         * The other player as this client has it in its world. The game's entity map can hold an older, removed
         * entity under the same ID after a second spawn (a respawn of the viewer does that), so ask the world.
         */
        sn other(Game g) {
            sn e = ((mm) f).b(g.h.aD);
            return e != null && f.b.contains(e) ? e : null;
        }
        int count(int id) {
            int n = 0;
            for (iz s : h.c.a) if (s != null && s.c == id) n += s.a;
            return n;
        }
        int chunks() throws Exception { return ((Map<?, ?>) field(uv.class, "b").get(f.w())).size(); }
        int filled() throws Exception {
            int n = 0;
            for (Object o : ((Map<?, ?>) field(uv.class, "b").get(f.w())).values()) if (((lm) o).b[0] != 0) n++;
            return n;
        }
    }

    static final List<Game> games = new ArrayList<>();
    static long next = System.nanoTime();

    static void ticks(int n) throws Exception {
        for (int i = 0; i < n; i++) {
            for (Game g : games) g.tick();
            next += 50_000_000L;
            long wait = next - System.nanoTime();
            if (wait > 0) Thread.sleep(wait / 1_000_000L, (int) (wait % 1_000_000L));
            else next = System.nanoTime();
        }
    }

    interface Test { boolean ok() throws Exception; }

    /** Wait until something holds. Returns the ticks it took, or -1. */
    static int until(int limit, Test t) throws Exception {
        for (int i = 0; i < limit; i++) {
            if (t.ok()) return i;
            ticks(1);
        }
        return t.ok() ? limit : -1;
    }

    static void walk(Game g, float yaw, int n) throws Exception {
        g.look(yaw, 0);
        g.input.b = 1;
        ticks(n);
        g.input.b = 0;
    }

    static String show(iz s) { return s == null ? "-" : s.c + "x" + s.a + ":" + s.i(); }

    /** Log in with plain packets and return the reason for the refusal. */
    static String refusal(String name, int version) throws Exception {
        try (Socket s = new Socket("127.0.0.1", port)) {
            s.setSoTimeout(5000);
            DataOutputStream out = new DataOutputStream(s.getOutputStream());
            DataInputStream in = new DataInputStream(s.getInputStream());
            ki.a(new mp(name), out);
            ki.a(new nz(name, version), out);
            out.flush();
            for (int i = 0; i < 5; i++) {
                ki p = ki.a(in, false);
                if (p == null) return "end of stream";
                if (p instanceof yr) return ((yr) p).a;
                if (p instanceof nz) return "accepted";
            }
            return "nothing";
        }
    }

    static Game join(String name) throws Exception {
        Game g = Game.start(name);
        games.add(g);
        return g;
    }

    public static void main(String[] args) throws Exception {
        port = Integer.parseInt(args[0]);
        System.setOut(System.err);
        Class.forName("uu");
        jl.a();
        try {
            play();
        } catch (Throwable t) {
            t.printStackTrace();
            check("script", false, t + " at " + t.getStackTrace()[0]);
        }
        OUT.println("{\"done\":true,\"failures\":" + failures + "}");
        OUT.flush();
        System.exit(0);
    }

    static void play() throws Exception {
        Game a = join("alice"), b = join("bob");
        int t = until(200, () -> a.net.positions > 0 && b.net.positions > 0);
        check("login", t >= 0, "ticks " + t + " kicked " + a.kicked);
        if (t < 0) return;
        t = until(200, () -> a.filled() >= 49 && b.filled() >= 49);
        check("chunks", t >= 0 && a.chunks() == 49, a.filled() + " of " + a.chunks() + " in " + t + " ticks");
        check("start position", a.place().equals("8.500 64.000 8.500") && a.h.aX, a.place() + " ground " + a.h.aX);
        check("seed, spawn and time", a.f.s() == 1 && a.f.u().b == 64 && a.f.t() > 1000 && a.f.t() < 1600, a.f.s() + " " + a.f.t());
        check("inventory", a.count(4) == 64 && a.count(277) == 1 && b.count(276) == 1, a.count(4) + " " + b.count(276));
        check("health", a.h.Y == 20, a.h.Y);
        hashes(a, "start");

        // Seeing each other.
        ticks(5);
        sn seen = b.other(a);
        check("tracker spawns a player", seen instanceof xz && ((xz) seen).l.equals("alice"), seen);
        int positions = a.net.positions;
        walk(a, -90, 20);
        a.input.e = true;
        a.hold(3);
        for (int yaw = -90; yaw <= 37; yaw += 4) { a.look(yaw, 20); ticks(1); }
        ticks(15);
        sn moved = b.other(a);
        double error = Math.abs(moved.aM - a.h.aM) + Math.abs(moved.aW.b - a.h.aW.b) + Math.abs(moved.aO - a.h.aO);
        check("movement is accepted", a.net.positions == positions && a.h.aM > 11, a.place() + " corrections " + (a.net.positions - positions));
        check("tracker follows", error < 0.12 && Math.abs(b.net.yaws.get(a.h.aD) - a.h.aS) < 12.7, "error " + error + " yaw " + b.net.yaws.get(a.h.aD) + " shown " + moved.aS + " at " + moved.aM + " " + moved.aW.b + " " + moved.aO + " real " + a.place());
        check("sneaking shows", (moved.ad().a(0) & 2) != 0, moved.ad().a(0));
        check("held item shows", ((xz) moved).c.b() != null && ((xz) moved).c.b().c == 277, show(((xz) moved).c.b()));
        a.input.e = false;
        a.h.J();
        check("arm swing shows", until(10, () -> ((xz) b.other(a)).j) >= 0, "");
        // Jumping, and the step up a stair later on.
        positions = a.net.positions;
        a.input.d = true;
        walk(a, 90, 20);
        a.input.d = false;
        ticks(15);
        check("jumping is accepted", a.net.positions == positions, a.place());

        // Chat.
        a.say("hello there");
        check("chat", until(20, () -> b.chat().contains("<alice> hello there") && a.chat().contains("<alice> hello there")) >= 0, b.chat());
        a.say("/me waves");
        check("me", until(20, () -> b.chat().contains("* alice waves")) >= 0, "");
        b.say("/tell alice psst");
        check("tell", until(20, () -> a.chat().contains("\u00a77bob whispers psst")) >= 0, a.chat());
        b.say("/time set 5000");
        ticks(25);
        check("commands need an operator", a.f.t() < 4000, a.f.t());
        a.say("/time set 5000");
        check("operator command", until(40, () -> a.f.t() >= 5000 && b.f.t() >= 5000) >= 0, a.f.t());
        a.say("/give bob 264 5");
        check("give", fetch(b, 264) && b.count(264) == 5, b.count(264));
        // His body must stay out of x = 11, where slabs go later.
        exactly(b, 12.6, 8.5);

        // Digging: dirt by hand takes 0.75 s.
        a.hold(0);
        int x = (int) Math.floor(a.h.aM) + 1, z = 9;
        int dirt = a.count(3);
        a.c.a(x, 63, z, 1);
        t = until(60, () -> { a.c.c(x, 63, 9, 1); return a.block(x, 63, 9) == 0; });
        ticks(12);
        check("digging", t > 5 && a.block(x, 63, z) == 0 && b.block(x, 63, z) == 0, "ticks " + t + " " + a.block(x, 63, z) + " " + b.block(x, 63, z));
        near(a, x + 0.5, 9.5);
        check("drop and pick-up", until(60, () -> a.count(3) == dirt + 1) >= 0, a.count(3));
        near(a, 8.5, 8.5);
        ticks(85);
        check("dug block stays", a.block(x, 63, z) == 0, a.block(x, 63, z));

        // Placing.
        a.hold(0);
        a.use(5, 63, 9, 1);
        a.hold(1);
        a.use(5, 64, 9, 4);
        // The game sends the stack from another thread while it shrinks, so give it time.
        ticks(2);
        a.use(5, 64, 9, 1);
        a.hold(4);
        a.look(180, 0);
        ticks(2);
        a.use(6, 63, 7, 1);
        a.look(90, 0);
        ticks(2);
        a.use(7, 63, 7, 1);
        a.hold(7);
        a.look(0, 0);
        ticks(2);
        a.use(4, 63, 7, 1);
        String placed = blocks(a, 3, 64, 7, 8, 66, 10);
        ticks(100);
        check("placing agrees with the prediction", blocks(a, 3, 64, 7, 8, 66, 10).equals(placed), placed + " / " + blocks(a, 3, 64, 7, 8, 66, 10));
        check("placing shows to others", blocks(b, 3, 64, 7, 8, 66, 10).equals(placed), blocks(b, 3, 64, 7, 8, 66, 10));
        check("placing uses up items", a.count(4) == 63 && a.count(50) == 14 && a.count(53) == 6 && a.count(324) == 0, a.count(4) + " " + a.count(50) + " " + a.count(53) + " " + a.count(324));
        a.use(4, 64, 7, 1);
        ticks(10);
        check("door opens", (b.meta(4, 64, 7) & 4) != 0 && a.meta(4, 64, 7) == b.meta(4, 64, 7) && a.meta(4, 65, 7) == b.meta(4, 65, 7), a.meta(4, 64, 7) + " " + b.meta(4, 64, 7));
        b.hold(1);
        b.use(11, 63, 7, 1);
        b.use(11, 64, 7, 1);
        ticks(10);
        check("slabs join", a.block(11, 64, 7) == 43 && a.block(11, 65, 7) == 0, a.block(11, 64, 7) + " own view " + b.block(11, 64, 7) + " " + b.block(11, 65, 7) + " bob " + b.place() + " alice " + a.place() + " slot " + b.h.c.c + " has " + show(b.h.c.b()));

        // Half inside the cell the client refuses to place there, and so must the server.
        exactly(b, 12.15, 8.5);
        int slabs = b.count(44);
        b.use(11, 63, 8, 1);
        b.net.b(new gx(11, 63, 8, 1, b.h.c.b()));
        ticks(10);
        check("no slab inside a body", b.place().startsWith("12.1") && a.block(11, 64, 8) == 0 && b.block(11, 64, 8) == 0 && b.count(44) == slabs, b.place() + " " + a.block(11, 64, 8) + " " + b.count(44));
        exactly(b, 12.6, 8.5);

        // A sign.
        a.hold(2);
        a.look(0, 0);
        ticks(2);
        a.use(9, 63, 7, 1);
        yk sign = (yk) a.f.b(9, 64, 7);
        check("sign placed", sign != null && a.block(9, 64, 7) == 63, a.block(9, 64, 7));
        if (sign != null) {
            ticks(5);
            sign.a[0] = "first";
            sign.a[3] = "last one";
            a.net.b(new ui(9, 64, 7, sign.a));
            ticks(10);
            ow text = b.f.b(9, 64, 7);
            check("sign text", text instanceof yk && ((yk) text).a[0].equals("first") && ((yk) text).a[3].equals("last one"), text);
        }

        // Chest: plain clicks, shift-clicks and the state after opening it again.
        a.use(8, 64, 12, 2);
        t = until(20, () -> a.opened != null && a.slot(0) != null);
        check("chest opens", t >= 0 && a.opened.equals("chest Chest 27"), a.opened);
        check("chest content", show(a.slot(0)).equals("17x8:0") && show(a.slot(13)).equals("306x1:0"), show(a.slot(0)) + " " + show(a.slot(13)));
        a.click(0, 1, false);
        a.click(5, 0, false);
        a.click(1, 0, true);
        a.click(0, 0, false);
        a.click(-999, 1, false);
        a.click(6, 0, false);
        ticks(10);
        check("clicks agree", a.net.refused == 0, a.net.refused);
        String after = show(a.slot(0)) + " " + show(a.slot(1)) + " " + show(a.slot(5)) + " " + show(a.slot(6)) + " " + a.count(264);
        check("click results", after.equals("- - 17x4:0 17x3:0 3"), after);
        // A click with a wrong proof: the server refuses it, sends the window again and then accepts new clicks.
        a.net.b(new qs(a.h.e.f, 5, 0, false, new iz(1, 1, 0), (short) 77));
        ticks(10);
        check("wrong click is refused", a.net.refused == 1, a.net.refused);
        a.click(-999, 0, false);
        a.click(6, 0, true);
        ticks(10);
        check("clicks work again", a.net.refused == 1 && a.slot(6) == null && a.count(17) == 3, a.net.refused + " " + a.count(17));
        a.body().close();
        ticks(5);
        a.use(8, 64, 12, 2);
        until(20, () -> a.opened != null && a.slot(13) != null);
        check("chest keeps its content", show(a.slot(5)).equals("-") && show(a.slot(13)).equals("306x1:0"), show(a.slot(5)) + " " + show(a.slot(13)));
        a.click(13, 0, true);
        a.body().close();
        ticks(5);

        // Armor through the inventory window.
        int helmet = -1;
        for (int i = 9; i < 45; i++) if (a.slot(i) != null && a.slot(i).c == 306) helmet = i;
        a.click(helmet, 0, false);
        a.click(5, 0, false);
        ticks(10);
        check("armor shows", a.net.refused == 1 && ((xz) b.other(a)).c.b[3] != null, "slot " + helmet);

        // Workbench: a log becomes planks.
        a.use(6, 64, 12, 2);
        t = until(20, () -> "workbench".equals(a.opened));
        check("workbench opens", t >= 0, a.opened);
        ticks(5);
        int log = -1;
        for (int i = 10; i < 46; i++) if (a.slot(i) != null && a.slot(i).c == 17) log = i;
        a.click(log, 0, false);
        a.click(1, 0, false);
        a.click(0, 0, false);
        a.click(0, 0, false);
        String crafted = show(a.h.c.i());
        a.click(20, 0, false);
        ticks(10);
        check("crafting", crafted.equals("5x8:0") && a.net.refused == 1, crafted + " refused " + a.net.refused);
        a.body().close();
        ticks(5);
        check("grid drops on closing", fetch(a, 17), a.count(17));
        near(a, 9.5, 9.5);

        // Furnace.
        a.use(10, 64, 12, 2);
        t = until(20, () -> "furnace".equals(a.opened));
        check("furnace opens", t >= 0, a.opened);
        ticks(5);
        a.click(3 + 27 + 5, 0, false);
        a.click(0, 0, false);
        a.click(3 + 27 + 6, 0, false);
        a.click(1, 0, false);
        t = until(260, () -> a.slot(2) != null);
        check("smelting", t > 190 && t < 215 && a.slot(2).c == 265, "ticks " + t);
        check("furnace bars", a.net.bars.contains(0) && a.net.bars.contains(1) && a.net.bars.contains(2), a.net.bars.size());
        check("furnace burns", b.block(10, 64, 12) == 62, b.block(10, 64, 12));
        a.click(2, 0, true);
        ticks(5);
        check("furnace output", a.count(265) >= 1 && a.net.refused == 1, a.count(265) + " refused " + a.net.refused);
        a.body().close();
        a.use(12, 64, 12, 2);
        check("dispenser opens", until(20, () -> "dispenser".equals(a.opened)) >= 0, a.opened);
        a.body().close();
        ticks(5);

        // Rain starts by itself.
        t = until(400, () -> a.f.x().o() && b.f.x().o());
        check("rain", t >= 0, t);

        // Refusals.
        check("refuses an old client", refusal("dave", 13).equals("Outdated client!"), refusal("dave", 13));
        check("refuses a new client", refusal("dave", 15).equals("Outdated server!"), "");
        check("refuses a path as a name", refusal("../x", 14).equals("Invalid username!"), "");
        check("refuses the banned", refusal("Eve", 14).equals("You are banned from this server!"), refusal("Eve", 14));

        // Falling ten blocks costs seven half hearts.
        Game c = join("carol");
        until(200, () -> c.net.positions > 0 && c.filled() >= 9);
        // Nothing hurts a player in the first three seconds.
        ticks(70);
        walk(c, -90, 12);
        t = until(60, () -> c.h.Y < 20);
        check("fall damage", c.h.Y == 13, c.h.Y + " at " + c.place());
        // Flying away is not possible.
        c.h.b(c.h.aM + 30, c.h.aN, c.h.aO);
        check("speed limit", until(40, () -> c.kicked != null) >= 0 && c.kicked.equals("You moved too quickly :( (Hacking?)"), c.kicked);
        games.remove(c);
        check("leaving is announced", until(40, () -> a.chat().contains("\u00a7ecarol left the game.")) >= 0, "");

        // A fight.
        b.hold(0);
        a.say("/tp bob alice");
        t = until(40, () -> Math.abs(b.h.aM - a.h.aM) < 0.1 && Math.abs(b.h.aO - a.h.aO) < 0.1);
        check("teleport command", t >= 0, b.place() + " / " + a.place());
        ticks(10);
        walk(b, 90, 5);
        ticks(5);
        double before = a.h.aM;
        b.c.b(b.h, b.other(a));
        t = until(20, () -> a.h.Y < 20);
        check("attack", a.h.Y == 11 || a.h.Y == 12, a.h.Y + " after " + t);
        ticks(10);
        check("hurt status", a.net.status.contains(2), a.net.status);
        check("knockback", Math.abs(a.h.aM - before) > 0.2, a.h.aM - before);
        a.hold(8);
        a.c.a(a.h, a.f, a.h.c.b());
        ticks(5);
        check("eating", a.h.Y >= 19 && a.count(320) == 0, a.h.Y + " " + a.count(320) + " slot " + a.h.c.c + " " + show(a.h.c.b()));
        a.say("/kill");
        t = until(20, () -> a.h.Y <= 0);
        check("death", t >= 0, a.net.status);
        ticks(5);
        check("death drops the inventory", a.count(4) == 0, a.count(4));
        a.h.p_();
        t = until(60, () -> a.h.Y == 20 && a.filled() >= 9);
        ticks(10);
        check("respawn", t >= 0 && Math.abs(a.h.aM) < 11 && a.h.aX, a.place() + " health " + a.h.Y);
        check("dropped items go around", fetch(b, 4), b.count(4));

        // Beds.
        a.say("/tp alice bob");
        ticks(20);
        near(a, 5.5, 3.5);
        a.use(4, 64, 4, 1);
        ticks(10);
        check("no sleep by day", a.chat().contains("You can only sleep at night") && !a.h.N(), a.chat().get(a.chat().size() - 1));
        near(a, 5.5, 3.5);
        near(b, 13.5, 3.5);
        a.say("/time set 13500");
        ticks(25);
        a.use(4, 64, 4, 1);
        t = until(20, () -> a.h.N());
        check("goes to bed", t >= 0, a.place() + " " + a.chat().get(a.chat().size() - 1));
        ticks(5);
        check("sleeping shows", ((gs) b.other(a)).N(), "");
        b.use(14, 64, 4, 1);
        t = until(20, () -> b.h.N());
        check("both sleep", t >= 0, b.place());
        t = until(160, () -> !a.h.N() && !b.h.N());
        ticks(25);
        check("morning comes", t > 80 && a.f.t() % 24000 < 200 && a.f.t() > 20000, "ticks " + t + " time " + a.f.t());
        check("rain ends with the night", until(30, () -> !a.f.x().o()) >= 0, "");
        ticks(20);
        a.say("/kill");
        until(20, () -> a.h.Y <= 0);
        a.h.p_();
        until(60, () -> a.h.Y == 20);
        ticks(10);
        check("respawn at the bed", Math.abs(a.h.aM - 4) < 3 && Math.abs(a.h.aO - 4.5) < 3, a.place());

        // Through the portal and back.
        near(b, 20.9, -7.5);
        near(b, 20.9, -9.5);
        t = until(200, () -> b.h.m == -1);
        check("portal", t > 0, b.place() + " dimension " + b.h.m);
        t = until(200, () -> b.filled() >= 9 && b.h.aX);
        check("nether chunks", t >= 0, b.filled() + " " + b.place());
        check("traveler leaves the view", until(20, () -> a.other(b) == null) >= 0, a.other(b) + " id " + b.h.aD + " gone " + a.net.gone);
        ticks(20);
        walk(b, 0, 25);
        ticks(20);
        check("nether movement", b.kicked == null, b.kicked + " " + b.place());

        // Quit and come back.
        String left = b.place();
        int diamonds = b.count(264);
        b.net.b(new yr("Quitting"));
        ticks(10);
        games.remove(b);
        b.net.b();
        check("quit is announced", until(40, () -> a.chat().contains("\u00a7ebob left the game.")) >= 0, "");
        Game again = join("bob");
        t = until(200, () -> again.net.positions > 0 && again.filled() >= 9);
        ticks(10);
        check("comes back", again.h.m == -1 && again.place().equals(left) && again.count(264) == diamonds, again.place() + " / " + left + " " + again.count(264));

        ticks(100);
        hashes(a, "end");
        a.say("/stop");
        t = until(60, () -> a.kicked != null && again.kicked != null);
        check("stop", t >= 0 && a.kicked.equals("Server closed"), a.kicked);
    }

    /** Walk close to a place and end within a few centimeters of it. */
    static void exactly(Game g, double x, double z) throws Exception {
        near(g, x, z);
        for (int i = 0; i < 60; i++) {
            double dx = x - g.h.aM, dz = z - g.h.aO, far = Math.hypot(dx, dz);
            if (far < 0.02) break;
            g.look((float) Math.toDegrees(Math.atan2(-dx, dz)), 0);
            g.input.b = (float) Math.min(1, far * 3);
            ticks(1);
            g.input.b = 0;
            ticks(4);
        }
    }

    /** Walk to a place on the flat ground around obstacles: along z = 3.5 or x first where nothing stands. */
    static void near(Game g, double x, double z) throws Exception {
        for (int i = 0; i < 300; i++) {
            double dx = x - g.h.aM, dz = z - g.h.aO;
            if (Math.hypot(dx, dz) < 0.35) break;
            g.look((float) Math.toDegrees(Math.atan2(-dx, dz)), 0);
            g.input.b = Math.hypot(dx, dz) < 1 ? 0.3f : 1;
            g.input.d = g.h.ba;
            ticks(1);
        }
        g.input.b = 0;
        g.input.d = false;
        ticks(10);
    }

    /** Walk to the closest dropped item of a kind until it is picked up. */
    static boolean fetch(Game g, int id) throws Exception {
        int had = g.count(id);
        ticks(45);
        for (int tries = 0; tries < 5 && g.count(id) == had; tries++) {
            sn best = null;
            for (Object o : g.f.b)
                if (o instanceof hl && ((hl) o).a.c == id && (best == null || g.h.g((sn) o) < g.h.g(best))) best = (sn) o;
            if (best == null) return false;
            near(g, best.aM, best.aO);
        }
        return g.count(id) > had;
    }

    static String blocks(Game g, int x0, int y0, int z0, int x1, int y1, int z1) {
        StringBuilder sb = new StringBuilder();
        for (int x = x0; x <= x1; x++) for (int y = y0; y <= y1; y++) for (int z = z0; z <= z1; z++)
            if (g.block(x, y, z) != 0) sb.append(x + "," + y + "," + z + "=" + g.block(x, y, z) + ":" + g.meta(x, y, z) + " ");
        return sb.toString().trim();
    }

    static void hashes(Game g, String when) throws Exception {
        StringBuilder sb = new StringBuilder();
        for (Object o : ((Map<?, ?>) field(uv.class, "b").get(g.f.w())).values()) {
            lm c = (lm) o;
            if (c.b[0] == 0) continue;
            sb.append(sb.length() > 0 ? "," : "").append("\"" + c.j + "," + c.k + "\":\"" + Arrays.hashCode(c.b) + " " + Arrays.hashCode(c.e.a) + "\"");
        }
        OUT.println("{\"hashes\":\"" + when + "\",\"chunks\":{" + sb + "}}");
        OUT.flush();
    }
}
