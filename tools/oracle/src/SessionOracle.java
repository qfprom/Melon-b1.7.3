import java.io.*;
import java.lang.reflect.*;
import java.net.Socket;
import java.util.*;
import net.minecraft.client.Minecraft;

/**
 * Plays a scripted session with the game's own network handler, client world and multiplayer player against our
 * server on 127.0.0.1. Only drawing, sound and menus are replaced. Arguments: the port, the script to play and
 * the control port. The server runs one tick for each of ours, so the speed of the machine does not matter.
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
        int explosions = 0, strikes = 0;
        final List<String> notes = new ArrayList<>();
        final List<Integer> statistics = new ArrayList<>(), effects = new ArrayList<>();
        @Override public void a(rm p) { explosions++; super.a(p); }
        @Override public void a(fa p) { strikes++; super.a(p); }
        @Override public void a(vw p) { notes.add(p.a + "," + p.b + "," + p.c + " " + p.d + " " + p.e); super.a(p); }
        @Override public void a(of p) { statistics.add(p.a); super.a(p); }
        @Override public void a(fn p) { effects.add(p.a); super.a(p); }
        /** Watched value 16 of each wolf as it came. The game hurts its own copy while chunks still load, which makes it stand. */
        final List<Integer> wolves = new ArrayList<>();
        @Override public void a(jm p) {
            super.a(p);
            if (p.b == 95) wolves.add((int) game.find(gi.class).ad().a(16));
        }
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
        pf line;

        /** Wait until the threads of the connection have written everything. */
        void sent() throws Exception {
            Thread writer = (Thread) field(pf.class, "r").get(line);
            List<?> urgent = (List<?>) field(pf.class, "n").get(line);
            for (long end = System.nanoTime() + 2_000_000_000L; System.nanoTime() < end; Thread.onSpinWait()) {
                DataOutputStream out = (DataOutputStream) field(pf.class, "k").get(line);
                if (out == null) return;
                // It sleeps between two looks at the queue.
                if (urgent.isEmpty() && writer.getState() == Thread.State.TIMED_WAITING) {
                    try { out.flush(); } catch (IOException e) { }
                    return;
                }
                writer.interrupt();
            }
        }

        /** Wait until they have read everything that has arrived. */
        void received() throws Exception {
            Thread reader = (Thread) field(pf.class, "s").get(line);
            for (long end = System.nanoTime() + 2_000_000_000L; System.nanoTime() < end; Thread.onSpinWait()) {
                Socket s = (Socket) field(pf.class, "h").get(line);
                if (s == null || s.isClosed()) return;
                try { if (s.getInputStream().available() > 0) continue; } catch (IOException e) { return; }
                StackTraceElement[] stack = reader.getStackTrace();
                if (stack.length == 0) return;
                if (stack[0].getClassName().equals("sun.nio.ch.Net") && stack[0].getMethodName().equals("poll")
                    && s.getInputStream().available() == 0) return;
                if (reader.getState() == Thread.State.TIMED_WAITING) reader.interrupt();
            }
        }

        Game() { super(null, null, null, 0, 0, false); }

        static Game start(String name) throws Exception {
            Game g = fill((Game) UNSAFE.allocateInstance(Game.class), name);
            g.net = new Handler(g);
            g.line = (pf) field(nb.class, "e").get(g.net);
            ((Socket) field(pf.class, "h").get(g.line)).setTcpNoDelay(true);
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
            // The game does a part of this in every frame.
            while (f != null && f.j()) { }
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
        /** The closest entity of a class for which a test holds. */
        <T extends sn> T find(Class<T> c, java.util.function.Predicate<T> test) {
            T best = null;
            for (Object o : f.b)
                if (o.getClass() == c && test.test(c.cast(o)) && (best == null || h.g((sn) o) < h.g(best))) best = c.cast(o);
            return best;
        }
        <T extends sn> T find(Class<T> c) { return find(c, e -> true); }
        void click(sn e) { c.a(h, e); }
        void hit(sn e) { c.b(h, e); }
        /** Right click into the air. */
        void useItem() {
            iz s = h.c.b();
            c.a(h, f, s);
            if (s != null && s.a == 0) h.c.a[h.c.c] = null;
        }
        int count(int id) {
            int n = 0;
            for (iz s : h.c.a) if (s != null && s.c == id) n += s.a;
            return n;
        }
        int chunks() throws Exception { return ((Map<?, ?>) field(uv.class, "b").get(f.w())).size(); }
        int filled() throws Exception {
            if (f == null) return 0;
            int n = 0;
            for (Object o : ((Map<?, ?>) field(uv.class, "b").get(f.w())).values()) if (((lm) o).b[0] != 0) n++;
            return n;
        }
    }

    static final List<Game> games = new ArrayList<>();
    static Socket control;
    static volatile int now = 0;

    static void ticks(int n) throws Exception {
        for (int i = 0; i < n; i++) {
            for (Game g : games) g.tick();
            for (Game g : games) g.sent();
            if (control != null) {
                control.getOutputStream().write(1);
                // The server answers no more once it has stopped.
                try { if (control.getInputStream().read() < 0) control = null; } catch (IOException e) { control = null; }
            }
            if (control == null) Thread.sleep(50);
            for (Game g : games) g.received();
            now++;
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

    static String refusal(String name, int version) throws Exception {
        String[] reason = new String[1];
        Thread asks = new Thread(() -> {
            try { reason[0] = ask(name, version); } catch (Exception e) { reason[0] = e.toString(); }
        });
        asks.start();
        while (asks.isAlive()) {
            ticks(1);
            Thread.sleep(5);
        }
        return reason[0];
    }

    /** Log in with plain packets and return the reason for the refusal. */
    static String ask(String name, int version) throws Exception {
        try (Socket s = new Socket("127.0.0.1", port)) {
            s.setSoTimeout(30_000);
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
        control = new Socket("127.0.0.1", Integer.parseInt(args[2]));
        control.setTcpNoDelay(true);
        control.setSoTimeout(60_000);
        System.setOut(System.err);
        Class.forName("uu");
        jl.a();
        try {
            switch (args[1]) {
                case "zoo": zoo(); break;
                case "gate": gate(); break;
                default: play();
            }
        } catch (Throwable t) {
            t.printStackTrace();
            StringBuilder ends = new StringBuilder();
            for (Game g : games) ends.append(", ").append(g.who).append(": ").append(g.kicked);
            check("script", false, t + " at " + t.getStackTrace()[0] + ends);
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
        ticks(2);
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

        // A fight, away from the hole.
        near(a, 6.5, 14.5);
        near(a, 2.5, 14.5);
        b.hold(0);
        a.say("/tp bob alice");
        t = until(40, () -> Math.abs(b.h.aM - a.h.aM) < 0.1 && Math.abs(b.h.aO - a.h.aO) < 0.1);
        check("teleport command", t >= 0, b.place() + " / " + a.place());
        ticks(10);
        walk(b, 90, 5);
        ticks(5);
        double before = a.h.aM, beforeZ = a.h.aO;
        b.c.b(b.h, b.other(a));
        t = until(20, () -> a.h.Y < 20);
        check("attack", a.h.Y == 11 || a.h.Y == 12, a.h.Y + " after " + t);
        ticks(10);
        check("hurt status", a.net.status.contains(2), a.net.status);
        check("knockback", Math.hypot(a.h.aM - before, a.h.aO - beforeZ) > 0.5, (a.h.aM - before) + " " + (a.h.aO - beforeZ));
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
        check("rain ends with the night", until(110, () -> !a.f.x().o()) >= 0, "");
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

    static double apart(sn a, sn b) { return Math.abs(a.aM - b.aM) + Math.abs(a.aN - b.aN) + Math.abs(a.aO - b.aO); }

    /** Animals, monsters, vehicles, throwing, redstone and maps. */
    static void zoo() throws Exception {
        Game a = join("alice"), b = join("bob");
        int t = until(200, () -> a.filled() >= 49 && b.filled() >= 49);
        check("chunks", t >= 0, a.filled());
        ticks(20);

        // Who is there, and what do the watched values say?
        for (Game g : new Game[] {a, b}) {
            String who = g.who + " sees ";
            check(who + "a saddled pig", g.find(wh.class) != null && (g.find(wh.class).ad().a(16) & 1) == 1, g.find(wh.class));
            check(who + "a red sheep", g.find(dl.class) != null && g.find(dl.class).ad().a(16) == 14, g.find(dl.class));
            check(who + "a cow and a chicken", g.find(bx.class) != null && g.find(ww.class) != null, g.find(bx.class) + " " + g.find(ww.class));
            check(who + "a slime", g.find(uw.class) != null && g.find(uw.class).ad().a(16) == 2, g.find(uw.class));
            gi wolf = g.find(gi.class);
            check(who + "a wolf", wolf != null && g.net.wolves.equals(List.of(5)) && wolf.ad().c(17).equals("alice") && wolf.ad().b(18) == 20,
                wolf == null ? "none" : g.net.wolves + " " + wolf.ad().c(17) + " " + wolf.ad().b(18));
            check(who + "a squid", g.find(xt.class) != null, "");
            check(who + "a charged creeper", g.find(gb.class) != null && g.find(gb.class).ad().a(17) == 1, g.find(gb.class));
            check(who + "monsters", g.find(fr.class) != null && g.find(uz.class) != null && g.find(cn.class) != null && g.find(ya.class) != null,
                g.find(fr.class) + " " + g.find(uz.class) + " " + g.find(cn.class) + " " + g.find(ya.class));
            check(who + "carts", g.find(yl.class, c -> c.d == 0) != null && g.find(yl.class, c -> c.d == 1) != null && g.find(yl.class, c -> c.d == 2) != null, "");
            check(who + "a boat", g.find(fz.class) != null, "");
            hl item = g.find(hl.class);
            check(who + "an item", item != null && show(item.a).equals("264x7:0"), item == null ? "none" : show(item.a));
        }

        // The cart on the powered rails.
        near(a, 3.5, 14.6);
        yl cart = a.find(yl.class, c -> c.d == 0);
        a.click(cart);
        check("gets into the cart", until(20, () -> a.h.aH == cart) >= 0, a.h.aH);
        a.use(2, 64, 15, 1);
        t = until(80, () -> a.h.aM > 8);
        check("the cart drives", t >= 0, "ticks " + t + " at " + a.place());
        ticks(100);
        yl far = b.find(yl.class, c -> c.d == 0);
        check("the cart is where others see it", far != null && apart(cart, far) < 0.3, cart.aM + " " + cart.aO + " / " + (far == null ? "none" : far.aM + " " + far.aO));
        a.click(cart);
        t = until(20, () -> a.h.aH == null);
        check("gets out", t >= 0, a.h.aH);
        ticks(5);
        a.say("/tp alice bob");
        ticks(20);

        near(a, 7.5, 16.8);
        yl chest = a.find(yl.class, c -> c.d == 1);
        a.click(chest);
        t = until(20, () -> a.opened != null && a.slot(0) != null);
        check("chest cart opens", t >= 0 && a.opened.equals("chest Minecart 27") && show(a.slot(0)).equals("264x5:0"), a.opened);
        if (t >= 0) {
            a.click(0, 0, true);
            ticks(5);
            check("chest cart gives", a.count(264) == 5 && a.net.refused == 0, a.count(264));
            a.body().close();
        }

        // Paintings.
        near(a, 13.5, 18.0);
        a.hold(6);
        a.use(13, 65, 20, 2);
        t = until(20, () -> a.find(qv.class) != null && b.find(qv.class) != null);
        check("painting hangs", t >= 0 && a.find(qv.class).e == b.find(qv.class).e && a.count(321) == 1, t + " " + a.count(321));
        if (t >= 0) {
            a.hold(0);
            a.hit(a.find(qv.class));
            check("painting falls", until(20, () -> b.find(qv.class) == null && b.find(hl.class, i -> i.a.c == 321) != null) >= 0, b.find(qv.class));
        }

        // Shooting and throwing.
        near(a, 8.5, 10.5);
        a.hold(3);
        a.look(-90, -20);
        ticks(2);
        a.useItem();
        t = until(10, () -> b.find(sl.class) != null);
        check("arrow flies", t >= 0 && b.find(sl.class).c == b.other(a) && a.count(262) == 31, b.find(sl.class) + " " + a.count(262));
        a.hold(4);
        ticks(2);
        a.useItem();
        check("snowball flies", until(10, () -> b.find(by.class) != null) >= 0 && a.count(332) == 15, a.count(332));
        a.hold(5);
        ticks(2);
        a.useItem();
        check("hook flies", until(10, () -> b.find(lx.class) != null) >= 0, "");
        ticks(20);
        a.useItem();
        check("hook comes back", until(10, () -> b.find(lx.class) == null) >= 0, "");
        b.hold(1);
        b.look(180, -20);
        ticks(2);
        b.useItem();
        check("egg flies", until(10, () -> a.find(vv.class) != null) >= 0 && b.count(344) == 15, b.count(344));

        // Animals.
        near(a, 6.5, -3.6);
        a.hold(0);
        gi wolf = b.find(gi.class);
        // As the server said, whatever the game did to its copy since.
        wolf.b(true);
        a.click(a.find(gi.class));
        check("wolf stands up", until(20, () -> wolf.ad().a(16) == 4) >= 0, wolf.ad().a(16));
        // A click does nothing while a fence post hides the wolf.
        int orders = 0;
        do { a.click(a.find(gi.class)); orders++; } while (until(8, () -> wolf.ad().a(16) == 5) < 0 && orders < 10);
        check("wolf sits down", wolf.ad().a(16) == 5, wolf.ad().a(16) + " after " + orders);
        near(a, -1.0, -3.6);
        ww chicken = a.find(ww.class);
        int hits = 0;
        // A hit does nothing while a fence post hides it.
        for (; hits < 30 && a.f.b.contains(chicken); hits++) { a.hit(chicken); ticks(12); }
        check("chicken dies", until(40, () -> !a.f.b.contains(chicken) && b.find(ww.class, c -> c.aD == chicken.aD) == null) >= 0, "hits " + hits);
        near(a, -5.0, -3.6);
        a.hold(2);
        ticks(2);
        a.click(a.find(bx.class));
        check("milk", until(20, () -> a.count(335) == 1 && a.count(325) == 0) >= 0, a.count(335));
        near(a, -9.0, -3.6);
        a.hold(1);
        ticks(2);
        a.click(a.find(dl.class));
        check("shearing", until(20, () -> b.find(dl.class).ad().a(16) == 30 && b.find(hl.class, i -> i.a.c == 35 && i.a.i() == 14) != null) >= 0, b.find(dl.class).ad().a(16));
        near(a, -13.0, -3.6);
        a.hold(0);
        wh pig = a.find(wh.class);
        a.click(pig);
        check("rides the pig", until(20, () -> a.h.aH == pig) >= 0, a.h.aH);
        ticks(40);
        a.click(pig);
        check("leaves the pig", until(20, () -> a.h.aH == null) >= 0, a.h.aH);
        ticks(5);
        a.say("/tp alice bob");
        ticks(20);

        // The boat.
        near(a, 20.5, 3.5);
        fz boat = a.find(fz.class);
        a.click(boat);
        check("gets into the boat", until(20, () -> a.h.aH == boat) >= 0, a.h.aH);
        double from = a.h.aM;
        a.look(-90, 0);
        a.input.b = 1;
        ticks(8);
        a.input.b = 0;
        // Until it lies still.
        ticks(120);
        fz seen = b.find(fz.class, e -> e.aD == boat.aD);
        check("the boat moves", a.h.aM - from > 0.3 && seen != null && apart(boat, seen) < 0.3, from + " to " + a.h.aM + ", boat " + boat.aM + " seen " + (seen == null ? "none" : seen.aM));
        a.click(boat);
        check("leaves the boat", until(20, () -> a.h.aH == null) >= 0, a.h.aH);
        ticks(5);
        // Nobody steers further than a step, or the server would look for walls forever.
        Game c = join("carol");
        t = until(200, () -> c.net.positions > 0 && c.find(fz.class, e -> e.aM < 0) != null);
        fz hers = c.find(fz.class, e -> e.aM < 0);
        check("a newcomer sees a boat", t >= 0, hers);
        if (t < 0) return;
        c.click(hers);
        check("another gets into a boat", until(20, () -> c.h.aH == hers) >= 0, c.h.aH);
        c.net.b(new af(1e300, -999, -999, 1e300, true));
        check("impossible steering", until(20, () -> c.kicked != null) >= 0 && c.kicked.equals("You moved too quickly :( (Hacking?)"), c.kicked);
        games.remove(c);
        check("others stay", a.kicked == null && b.kicked == null, a.kicked + " " + b.kicked);
        a.say("/tp alice bob");
        ticks(20);

        // Redstone.
        near(b, 25.5, 13.5);
        b.hold(4);
        b.use(27, 64, 12, 1);
        t = until(40, () -> a.block(28, 66, 12) == 1 && b.block(28, 66, 12) == 1 && a.block(28, 65, 12) == 34);
        check("piston pushes", t >= 0 && a.meta(28, 64, 12) == 9 && b.meta(28, 64, 12) == 9, a.block(28, 65, 12) + " " + a.block(28, 66, 12) + " " + a.meta(28, 64, 12));
        b.use(27, 64, 12, 1);
        t = until(40, () -> a.block(28, 65, 12) == 0 && b.block(28, 65, 12) == 0);
        check("piston comes back", t >= 0 && a.block(28, 66, 12) == 1 && a.meta(28, 64, 12) == 1, a.block(28, 65, 12) + " " + a.meta(28, 64, 12));
        b.use(28, 64, 14, 1);
        check("note block plays", until(20, () -> a.net.notes.contains("28,64,14 0 1") || a.net.notes.contains("28,64,14 4 1")) >= 0, a.net.notes);
        b.c.a(30, 63, 14, 1);
        b.c.a();
        check("fire goes out", until(20, () -> a.block(30, 64, 14) == 0 && b.block(30, 64, 14) == 0) >= 0, a.block(30, 64, 14));
        check("fire hisses", a.net.effects.contains(1004), a.net.effects);
        near(b, 31.5, -1.5);
        b.use(33, 64, 0, 1);
        check("charge burns", until(20, () -> a.find(qw.class) != null) >= 0, "");
        t = until(200, () -> a.net.explosions >= 2 && b.net.explosions >= 2);
        check("charges go off one after the other", t >= 0 && a.block(36, 64, 0) == 0 && a.block(38, 64, 0) == 0, a.net.explosions + " " + b.net.explosions);
        ticks(5);
        b.hold(0);
        near(b, 27.5, 17.5);
        b.look(0, 45);
        ticks(2);
        b.useItem();
        ticks(60);
        String water = blocks(a, 22, 64, 16, 32, 64, 24);
        check("water flows", b.count(325) == 1 && water.contains("=9:0") && water.contains(":7") && water.equals(blocks(b, 22, 64, 16, 32, 64, 24)), water);

        // A map draws itself while it is held.
        near(a, 8.5, 8.5);
        a.hold(8);
        ticks(300);
        check("statistics", a.net.statistics.size() > 3, a.net.statistics);
        ticks(100);
        OUT.println("{\"map\":" + Arrays.hashCode(wr.a((short) 0, a.f).f) + "}");
        hashes(a, "end");
        entities(a);
        a.say("/stop");
        t = until(60, () -> a.kicked != null && b.kicked != null);
        check("stop", t >= 0 && a.kicked.equals("Server closed"), a.kicked);
    }

    /** Who gets in and who has to go, silent connections, and a thunderstorm. */
    static void gate() throws Exception {
        String[] silent = new String[2];
        Thread[] waiting = new Thread[2];
        for (int i = 0; i < 2; i++) {
            int n = i;
            waiting[i] = new Thread(() -> silent[n] = silence(n == 1));
            waiting[i].setDaemon(true);
            waiting[i].start();
        }
        Game a = join("alice"), c = join("carol");
        int t = until(200, () -> a.filled() >= 25 && c.filled() >= 25);
        check("chunks", t >= 0, a.kicked + " " + c.kicked);
        check("storm shows", until(200, () -> a.f.C()) >= 0, "");
        String no = "You are not white-listed on this server!", banned = "You are banned from this server!";
        check("white-list", refusal("dave", 14).equals(no), refusal("dave", 14));
        a.say("/whitelist add dave");
        ticks(10);
        check("white-list grows", refusal("dave", 14).equals("accepted"), refusal("dave", 14));
        a.say("/whitelist remove dave");
        ticks(10);
        check("white-list shrinks", refusal("dave", 14).equals(no), refusal("dave", 14));
        a.say("/ban carol");
        t = until(40, () -> c.kicked != null);
        check("live ban", t >= 0 && c.kicked.equals("Banned by admin"), c.kicked);
        games.remove(c);
        check("banned", refusal("carol", 14).equals(banned), refusal("carol", 14));
        a.say("/pardon carol");
        ticks(10);
        Game again = join("carol");
        t = until(200, () -> again.net.positions > 0 && again.filled() >= 9);
        check("pardon", t >= 0, again.kicked);
        a.say("/ban-ip 127.0.0.1");
        ticks(10);
        check("address ban", refusal("carol", 14).equals("Your IP address is banned from this server!"), refusal("carol", 14));
        a.say("/pardon-ip 127.0.0.1");
        ticks(10);
        a.say("/kick carol");
        t = until(40, () -> again.kicked != null);
        check("kick", t >= 0 && again.kicked.equals("Kicked by admin"), again.kicked);
        games.remove(again);
        check("lightning", until(1200, () -> a.net.strikes > 0) >= 0, a.net.strikes);
        t = until(1400, () -> silent[0] != null && silent[1] != null);
        check("no login in 30 seconds", silent[0] != null && silent[0].matches("Took too long to log in after (5|6)00 ticks"), silent[0]);
        check("silent player is dropped after a minute", silent[1] != null && silent[1].matches("end of stream after 1[123]00 ticks"), silent[1]);
        check("others stay", a.kicked == null, a.kicked);
        // Packets that no real client sends must not stop the server.
        Game odd = join("bob");
        until(200, () -> odd.net.positions > 0 && odd.filled() >= 9);
        int most = Integer.MAX_VALUE, least = Integer.MIN_VALUE;
        for (int face = -2; face < 9; face++) {
            for (int at : new int[] {most, least}) {
                odd.net.b(new gx(at, 255, at, face, null));
                odd.net.b(new gx(at, 0, at, face, new iz(1, 1, 0)));
                for (int status = 0; status < 5; status++) odd.net.b(new jv(status, at, 255, at, face));
            }
            ticks(1);
        }
        for (float turn : new float[] {Float.MAX_VALUE, -Float.MAX_VALUE, 1e10f, -1e10f}) {
            odd.net.b(new vh(turn, turn, true));
            ticks(3);
        }
        check("odd places and angles", odd.kicked == null && a.kicked == null, odd.kicked + " " + a.kicked);
        odd.net.b(new vh(Float.NaN, 0, true));
        check("no number", until(20, () -> odd.kicked != null) >= 0 && odd.kicked.equals("Illegal position"), odd.kicked);
        games.remove(odd);
        ticks(20);
        check("the server goes on", a.kicked == null && control != null, a.kicked);
        a.say("/stop");
        t = until(60, () -> a.kicked != null);
        check("stop", t >= 0 && a.kicked.equals("Server closed"), a.kicked);
    }

    /** Connect, log in or not, and then send nothing. Returns how it ended and after how many seconds. */
    static String silence(boolean login) {
        int start = now;
        String how;
        try (Socket s = new Socket("127.0.0.1", port)) {
            s.setSoTimeout(0);
            DataOutputStream out = new DataOutputStream(s.getOutputStream());
            DataInputStream in = new DataInputStream(new BufferedInputStream(s.getInputStream()));
            if (login) {
                ki.a(new mp("bob"), out);
                ki.a(new nz("bob", 14), out);
                out.flush();
            }
            how = "end of stream";
            for (ki p = ki.a(in, false); p != null; p = ki.a(in, false))
                if (p instanceof yr) { how = ((yr) p).a; break; }
        } catch (Exception e) { how = "end of stream"; }
        return how + " after " + (now - start) / 100 + "00 ticks";
    }

    /** Everything but players, as the client sees it. */
    static void entities(Game g) {
        StringBuilder sb = new StringBuilder();
        for (Object o : g.f.b) {
            sn e = (sn) o;
            // The client makes the charges that an explosion sets off by itself too, and never lets go of the burnt out ones.
            if (e instanceof gs || e.be || jc.b(e) == null) continue;
            sb.append(sb.length() > 0 ? "," : "").append(String.format(Locale.ROOT, "[\"%s\",%.3f,%.3f,%.3f]", jc.b(e), e.aM, e.aN, e.aO));
        }
        OUT.println("{\"entities\":[" + sb + "]}");
        OUT.flush();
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
            sb.append(sb.length() > 0 ? "," : "").append("\"" + c.j + "," + c.k + "\":\"" + Arrays.hashCode(c.b) + " " + Arrays.hashCode(c.e.a)
                + " " + HexFormat.of().formatHex(c.f.a) + " " + HexFormat.of().formatHex(c.g.a) + "\"");
        }
        OUT.println("{\"hashes\":\"" + when + "\",\"chunks\":{" + sb + "}}");
        OUT.flush();
    }
}
