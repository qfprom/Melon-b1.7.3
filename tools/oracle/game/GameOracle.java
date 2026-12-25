import java.io.*;
import java.lang.reflect.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicLong;
import net.minecraft.client.Minecraft;
import org.lwjgl.input.Keyboard;
import org.lwjgl.input.Mouse;

/**
 * Oracle for the whole game: the real client's own tick, its world start, the real world, terrain, entities and
 * player, played by a script. Only drawing, sound and the hardware are replaced by nothing. Must be started
 * through DetLoader. tools/game_cases.py documents the script; the Rust side is crates/core/examples/game_probe.rs.
 */
public class GameOracle {
    static PrintStream out;
    static Mc mc;
    static long seed, count;
    static int from, to;
    /** Playing for tools/test_live_parity.py, which presses keys and buttons instead of calling what they lead to. */
    static final boolean LIVE = Boolean.getBoolean("live");
    /** What reached the sound system since the last tick, only when LIVE. */
    static final List<String> heard = new ArrayList<>();
    /** The notice that tells how to open the inventory was asked for since the last tick. */
    static boolean hinted;
    /** The mouse was let go since the last tick. */
    static boolean released;
    /** Sounds of what the script does between two ticks. We hear them in the next tick, when the world is asked for its news: after
     *  the rain, which is looked at first. */
    static final List<String> early = new ArrayList<>();
    static boolean between = true;
    /** Looks at the world after each tick, only when LIVE: tools/oracle/live/LiveEyes.java. */
    interface Eyes { void enter(Minecraft mc) throws Exception; void look(float partial, int x, int y, List<String> out) throws Exception; void before() throws Exception; void after() throws Exception; void place(String kind); }
    static Eyes eyes;
    /** Only the player and what is near him matters: see tools/hands_cases.py. */
    static boolean hands;
    /** Print how many mobs of each kind there are after every tick. */
    static boolean kinds;

    public static void main(String[] a) throws Exception {
        out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16), false, "UTF-8");
        System.setOut(System.err);
        String detail = System.getProperty("detail", "0-0");
        from = i(detail.split("-")[0]); to = i(detail.split("-")[1]);
        Object warm = uu.m; warm = gm.c; warm = ep.f;
        // Windows share a picture of items, which has a Random of its own from the first window on.
        Class.forName("id");
        jl.a();
        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = br.readLine()) != null) {
            line = line.trim();
            if (line.isEmpty()) continue;
            try { run(line.split("\\s+"), line); }
            catch (Throwable t) { t.printStackTrace(); out.println("ERROR " + line + " " + t); break; }
        }
        out.flush();
        System.exit(0);
    }

    static int i(String s) { return Integer.parseInt(s); }
    static double d(String s) { return Double.parseDouble(s); }

    static void run(String[] p, String line) throws Exception {
        fd w = mc == null ? null : mc.f;
        dc me = mc == null ? null : mc.h;
        int x = me == null ? 0 : in.b(me.aM), y = me == null ? 0 : in.b(me.aW.b), z = me == null ? 0 : in.b(me.aO);
        switch (p[0]) {
            // case <name> <seed> [hands] [kinds] [sky] [name=<player>]
            case "case" -> {
                out.println(line);
                seed = Long.parseLong(p[2]); count = 0; hands = List.of(p).contains("hands"); kinds = List.of(p).contains("kinds");
                Mouse.events.clear(); Keyboard.events.clear(); Keyboard.down.clear(); Arrays.fill(Mouse.down, false);
                mc = new Mc();
                for (String word : p) if (word.startsWith("name=")) mc.k = new gr(word.substring(5), "");
                if (LIVE) { eyes = (Eyes) Class.forName("LiveEyes").getDeclaredConstructor().newInstance(); eyes.enter(mc); }
                set(gm.class, null, "b", new Random(seed ^ 0x17E3));
                uu.L.a(false);
                Det.reset(seed);
                blockRandoms(seed);
                fd world = new fd(new NoSave(), "w", seed, List.of(p).contains("sky") ? xa.a(1) : null);
                mc.a(world, "Generating level", null);
                mc.a((da) null); // The loading screen closes and the mouse is caught.
                uu.L.a(true); // The renderer does this when it gets the world, after the land around the spawn is made.
                set(sn.class, mc.h, "bs", new Random(seed + 77));
                out.println("spawn " + world.u().a + " " + world.u().b + " " + world.u().c);
                dump(true);
                heard.clear(); early.clear();
            }
            // saved <name> <seed>: like case, but the world is in the folder w of the saves folder (-Dsaves).
            case "saved" -> {
                out.println(line);
                seed = Long.parseLong(p[2]); count = 0; snapshots = 0;
                Mouse.events.clear(); Keyboard.events.clear(); Arrays.fill(Mouse.down, false);
                mc = new Mc();
                set(gm.class, null, "b", new Random(seed ^ 0x17E3));
                Det.reset(seed);
                blockRandoms(seed);
                enter("Generating level");
            }
            // home <name> <seed>: like saved, but the folder also holds options.txt and the statistics, as the last run of
            // the program left them. See tools/test_restart_parity.py.
            case "home" -> {
                out.println(line);
                seed = Long.parseLong(p[2]); count = 0;
                mc = new Mc();
                mc.z = new kv(mc, SAVES);
                // Opening the sound card, which is left out here, writes the options.
                if (mc.z.b != 0 || mc.z.a != 0) mc.z.b();
                mc.I = new xi(mc.k, SAVES);
                eyes = (Eyes) Class.forName("LiveEyes").getDeclaredConstructor().newInstance();
                eyes.enter(mc);
                set(gm.class, null, "b", new Random(seed ^ 0x17E3));
                Det.reset(seed);
                blockRandoms(seed);
                enter(new File(SAVES, "w").exists() ? "Loading level" : "Generating level");
                heard.clear(); early.clear();
            }
            // A tick that ends the visit, because the script has clicked on "Save and quit to title".
            case "leave" -> {
                pulse();
                if (mc.f != null) throw new IllegalStateException("still in the world");
                rj.a();
                out.println("left");
            }
            // Save and quit to the title, then copy the world folder to snap<n>.
            case "quit" -> {
                reset();
                mc.a((fd) null);
                rj.a();
                copy(new File(SAVES, "w").toPath(), new File(SAVES, "snap" + snapshots++).toPath());
                out.println("quit");
            }
            case "spoil" -> java.nio.file.Files.writeString(new File(SAVES, "w/" + p[1]).toPath(), "damaged");
            case "open" -> { reset(); enter("Loading level"); }
            case "tick" -> { for (int n = 0; n < i(p[1]); n++) tick(); }
            // The mouse and keyboard. They act in the next tick.
            case "press" -> { int b = "lrm".indexOf(p[1]); Mouse.events.add(new int[]{b, 1, 0}); }
            case "hold" -> Mouse.down["lrm".indexOf(p[1])] = p[2].equals("1");
            case "wheel" -> Mouse.events.add(new int[]{-1, 0, i(p[1])});
            case "move" -> Keyboard.events.add(new int[]{new int[]{17, 31, 30, 32, 57, 42}["fblrjs".indexOf(p[1])], i(p[2])});
            case "select" -> Keyboard.events.add(new int[]{2 + i(p[1]), 1});
            case "drop" -> Keyboard.events.add(new int[]{16, 1});
            case "inventory" -> Keyboard.events.add(new int[]{18, 1});
            // The same as single events, for tools/test_live_parity.py: mouse <button> <down>, key <code> <down> [character],
            // point slot|button <number> on the open screen, escape, which only closes a screen,
            // and if-over <word...>, which only counts on the screen of the dead.
            case "mouse" -> { int b = i(p[1]); Mouse.events.add(new int[]{b, i(p[2]), 0, pointer[0], pointer[1]}); Mouse.down[b] = p[2].equals("1"); }
            case "key" -> { Keyboard.events.add(new int[]{i(p[1]), i(p[2]), p.length > 3 ? p[3].charAt(0) : 0}); if (p[2].equals("1")) Keyboard.down.add(i(p[1])); else Keyboard.down.remove(i(p[1])); }
            case "escape" -> { if (mc.r != null) { Keyboard.events.add(new int[]{1, 1, 0}); Keyboard.events.add(new int[]{1, 0, 0}); } }
            case "point" -> point(p[1], i(p[2]));
            case "if-over" -> { if (mc.r instanceof ch) run(Arrays.copyOfRange(p, 1, p.length), line); }
            case "turn" -> me.d((float) d(p[1]), (float) d(p[2]));
            // Windows: click <slot> <button> <shift>, close
            case "click" -> { reset(); mc.c.a(me.e.f, i(p[1]), i(p[2]), p[3].equals("1"), me); }
            case "close", "done" -> { reset(); if (mc.r != null && !(mc.r instanceof ch)) me.r(); }
            // The sign that is being edited: write <line> <text>
            case "write" -> { for (int n = 0; n < i(p[1]); n++) ((yc) mc.r).a((char) 0, 208); for (char c : p[2].toCharArray()) ((yc) mc.r).a(c, 0); for (int n = 0; n < i(p[1]); n++) ((yc) mc.r).a((char) 0, 200); }
            // Changes from outside. Places are relative to the block the feet are in.
            case "look" -> { me.aS = (float) d(p[1]); me.aT = (float) d(p[2]); }
            case "tp" -> me.c(x + d(p[1]) + 0.5, y + d(p[2]), z + d(p[3]) + 0.5, me.aS, me.aT);
            case "goto" -> me.c(d(p[1]) + 0.5, d(p[2]), d(p[3]) + 0.5, me.aS, me.aT);
            case "view" -> view(w, x >> 4, z >> 4, i(p[1]));
            case "fancy" -> uu.L.a(p[1].equals("1"));
            case "to" -> me.c(d(p[1]) + 0.5, y, d(p[2]) + 0.5, me.aS, me.aT);
            case "give" -> me.c.a[i(p[1])] = new iz(i(p[2]), i(p[3]), i(p[4]));
            case "wear" -> me.c.b[i(p[1])] = new iz(i(p[2]), 1, 0);
            case "block" -> { reset(); w.b(x + i(p[1]), y + i(p[2]), z + i(p[3]), i(p[4]), i(p[5])); }
            case "fill" -> { reset(); for (int X = i(p[1]); X <= i(p[4]); X++) for (int Y = i(p[2]); Y <= i(p[5]); Y++) for (int Z = i(p[3]); Z <= i(p[6]); Z++) w.b(x + X, y + Y, z + Z, i(p[7]), 0); }
            case "summon" -> { reset(); sn e = jc.a(p[1], w); e.c(x + d(p[2]) + 0.5, y + d(p[3]), z + d(p[4]) + 0.5, 0f, 0f); w.b(e); }
            // Forget all block ticks that wait. Making the land leaves so many that new ones wait for hundreds of ticks.
            case "settle" -> { ((TreeSet<?>) get(fd.class, w, "E")).clear(); ((Set<?>) get(fd.class, w, "F")).clear(); }
            case "time" -> ((ei) get(fd.class, w, "x")).a(Long.parseLong(p[1]));
            case "rain" -> { ei g = (ei) get(fd.class, w, "x"); g.b(true); g.f(i(p[1])); g.a(p[2].equals("1")); g.e(i(p[1])); }
            case "difficulty" -> mc.z.y = i(p[1]);
            case "health" -> me.Y = i(p[1]);
            case "nether" -> {
                reset(); me.Y = 0; mc.m(); me.Y = 20; w = mc.f; me.c(me.aM, 64, me.aO, me.aS, me.aT);
                w.r = new Random(seed + 5); set(fd.class, w, "g", (int) seed); set(fd.class, w, "Q", 6000);
                dump(true);
            }
            case "bolt" -> { reset(); w.a(new c(w, x + i(p[1]), y + i(p[2]), z + i(p[3]))); }
            case "stock" -> ((lw) w.b(x + i(p[1]), y + i(p[2]), z + i(p[3]))).a(i(p[4]), new iz(i(p[5]), i(p[6]), i(p[7])));
            case "bare" -> { int X = x + i(p[1]), Z = z + i(p[3]); w.c.remove(w.c(X >> 4, Z >> 4).l.remove(new wf(X & 15, y + i(p[2]), Z & 15))); }
            case "dog" -> { reset(); gi e = new gi(w); e.d(true); e.a(p[4]); e.c(x + d(p[1]) + 0.5, y + d(p[2]), z + d(p[3]) + 0.5, 0f, 0f); w.b(e); }
            case "hurt" -> { reset(); me.a((sn) null, i(p[1])); }
            case "try-click" -> { if (mc.r instanceof id && i(p[1]) < me.e.e.size()) { p[0] = "click"; run(p, line); } }
            case "try-respawn" -> { if (mc.r instanceof ch && me.Y <= 0) { p[0] = "respawn"; run(p, line); } }
            case "respawn" -> { reset(); mc.a(false, 0); mc.a((da) null); set(sn.class, mc.h, "bs", new Random(seed + 77)); dump(true); }
            case "revive" -> { if (me.Y <= 0) run(new String[]{"respawn"}, "respawn"); }
            default -> throw new IllegalArgumentException(p[0]);
        }
    }

    static final int[] pointer = {0, 0};

    /** Move the pointer to the middle of a slot (-999 for outside the window) or button of the open screen. */
    static void point(String what, int number) throws Exception {
        int x = 1, y = 1;
        if (mc.r == null) return;
        if (what.equals("slot") && number >= 0) {
            if (!(mc.r instanceof id)) return;
            dw all = ((id) mc.r).j;
            if (number >= all.e.size()) return; // A slot of a window that shrank.
            gp slot = (gp) all.e.get(number);
            x = (mc.r.c - (Integer) get(id.class, mc.r, "a")) / 2 + slot.b + 8;
            y = (mc.r.d - (Integer) get(id.class, mc.r, "i")) / 2 + slot.c + 8;
        }
        if (what.equals("button")) for (Object o : (List<?>) get(da.class, mc.r, "e")) if (((ke) o).f == number) { x = ((ke) o).c + 10; y = ((ke) o).d + 10; }
        pointer[0] = (x * mc.d + mc.d / 2) / mc.r.c;
        pointer[1] = ((mc.r.d - 1 - y) * mc.e + mc.e / 2) / mc.r.d;
    }

    static final File SAVES = new File(System.getProperty("saves", "."));
    static int snapshots;

    static void enter(String title) throws Exception {
        fd world = new fd(new hi(SAVES).a("w", false), "w", seed);
        mc.a(world, title, null);
        mc.a((da) null); // See "case" for these two.
        uu.L.a(true);
        set(sn.class, mc.h, "bs", new Random(seed + 77));
        out.println("spawn " + world.u().a + " " + world.u().b + " " + world.u().c);
        dump(true);
    }

    static void copy(java.nio.file.Path from, java.nio.file.Path to) throws IOException {
        try (var all = java.nio.file.Files.walk(from)) {
            for (var f : (Iterable<java.nio.file.Path>) all::iterator) java.nio.file.Files.copy(f, to.resolve(from.relativize(f).toString()));
        }
    }

    /** All unseeded randomness starts anew before each tick and each change, so that one surplus draw cannot shift the rest. */
    static void reset() throws Exception {
        long s = seed * 31 + count;
        Det.reset(s);
        blockRandoms(s);
        if (hands && mc.f != null) { mc.f.r = new Random(s); set(fd.class, mc.f, "g", (int) s); }
        if (mc.f != null) for (Object t : mc.f.c) if (t instanceof az) set(az.class, t, "b", new Random(s));
    }

    /** Make the chunks in view, nearest first, as drawing them would. */
    static void view(fd w, int cx, int cz, int far) {
        List<int[]> all = new ArrayList<>();
        for (int x = -far; x <= far; x++) for (int z = -far; z <= far; z++) all.add(new int[]{x * x + z * z, cx + x, cz + z});
        all.sort(Arrays::compare);
        for (int[] c : all) w.c(c[1], c[2]);
    }

    static void blockRandoms(long s) throws Exception {
        for (uu b : uu.m) if (b != null) for (Field f : b.getClass().getDeclaredFields()) if (f.getType() == Random.class) { f.setAccessible(true); f.set(b, new Random(s)); }
    }

    static void pulse() throws Exception {
        count++;
        reset();
        if (LIVE) {
            eyes.before();
        }
        between = false;
        set(Minecraft.class, mc, "V", (Integer) get(Minecraft.class, mc, "V") + 1);
        // Beta drops mouse events that come over 200 ms of real time after the last tick; a script has no real time.
        if (!LIVE || count > 1) set(Minecraft.class, mc, "P", System.currentTimeMillis() + 100000);
        mc.k();
        between = true;
        heard.addAll(early);
        early.clear();
        if (LIVE) eyes.after();
    }

    static void tick() throws Exception {
        pulse();
        for (int n = 0; n < 20 && mc.f.j(); n++) { } // The game's main loop spreads the light before it draws.
        // Every frame of the pause menu saves a few chunks more, so both sides have to draw it equally often: twice per
        // tick, and once more when the mouse was let go. Our side counts its own frames, and the counts are compared.
        int frames = LIVE && mc.r instanceof oz ? released ? 3 : 2 : 0;
        for (int f = 0; f < frames; f++) {
            int n = (Integer) get(oz.class, mc.r, "a");
            mc.f.a(n);
            set(oz.class, mc.r, "a", n + 1);
        }
        released = false;
        if (LIVE) mc.o = mc.r != null && mc.r.c(); // The game's main loop does this after each frame.
        // The frame after the tick is drawn before we look at the state, on both sides: drawing a map in the hand makes its data.
        List<String> seen = new ArrayList<>();
        // A paused game stands still where the last tick left it.
        if (LIVE) eyes.look(mc.o ? 0 : 0.5f, pointer[0], pointer[1], seen);
        dump(count % 20 == 0 || count >= from && count <= to);
        if (LIVE && hinted) out.println("  hint");
        hinted = false;
        for (String l : heard) out.println("  sound " + l);
        heard.clear();
        seen.forEach(out::println);
        if (frames > 0) out.println("  pause menu drawn " + frames);
    }

    // --- printing ---

    static void dump(boolean land) throws Exception {
        boolean detail = count >= from && count <= to;
        fd w = mc.f;
        if (hands) { out.println("t " + count); player(); near(detail); return; }
        StringBuilder s = new StringBuilder("t ").append(count).append(" time ").append(w.t()).append(" rand ").append(rng(w.r));
        s.append(" cells ").append(get(fd.class, w, "g")).append(" cave ").append(get(fd.class, w, "Q")).append(" dark ").append(w.f);
        ei g = (ei) get(fd.class, w, "x");
        s.append(" weather ").append(g.o() ? 1 : 0).append(' ').append(g.p()).append(' ').append(g.m() ? 1 : 0).append(' ').append(g.n());
        TreeSet<?> due = (TreeSet<?>) get(fd.class, w, "E");
        Hash h = new Hash();
        for (Object o : due) { qy q = (qy) o; String l = q.a + " " + q.b + " " + q.c + " " + q.d + " " + q.e; h.text(l); if (detail) out.println("  due " + l); }
        s.append(" due ").append(due.size()).append(' ').append(h);
        s.append(" chunks ").append(((Map<?, ?>) get(ok.class, get(fd.class, w, "v"), "e")).size());

        h = new Hash();
        for (Object o : w.b) { String l = entity((sn) o); h.text(l); if (detail) out.println("  " + l); }
        s.append(" entities ").append(w.b.size()).append(' ').append(h);
        List<String> tiles = new ArrayList<>();
        // A furnace that goes on or off leaves an empty one behind in the list, which does nothing and is never saved.
        for (Object o : w.c) { ow t = (ow) o; if (t instanceof uk || t instanceof sk && w.b(t.e, t.f, t.g) != t) continue; tiles.add(tile(t)); }
        Collections.sort(tiles);
        h = new Hash();
        for (String l : tiles) { h.text(l); if (detail) out.println("  tile " + l); }
        s.append(" tiles ").append(tiles.size()).append(' ').append(h);
        out.println(s);
        if (kinds) {
            TreeMap<String, Integer> all = new TreeMap<>();
            for (Object o : w.b) if (o instanceof ls && !(o instanceof gs)) {
                all.merge(jc.b((sn) o), 1, Integer::sum);
                if (((sn) o).aH instanceof ls) all.merge("rider", 1, Integer::sum);
            }
            StringBuilder k = new StringBuilder("  kinds");
            all.forEach((name, number) -> k.append(' ').append(name).append(' ').append(number));
            out.println(k);
        }
        player();
        if (land) land(detail);
    }

    static String entity(sn e) throws Exception {
        String name = e instanceof gs ? "Player" : jc.b(e);
        StringBuilder s = new StringBuilder("e ").append(name).append(" at");
        doubles(s, e.aM, e.aN, e.aO); s.append(" motion"); doubles(s, e.aP, e.aQ, e.aR);
        s.append(" view"); floats(s, e.aS, e.aT); s.append(" ground ").append(e.aX ? 1 : 0).append(" fire ").append(e.bv).append(" age ").append(e.bt);
        if (e instanceof ls l) s.append(" health ").append(l.Y).append(' ').append(l.aa).append(' ').append(l.ad);
        if (e instanceof hl t) s.append(" stack ").append(stack(t.a)).append(' ').append(t.b).append(' ').append(t.c);
        s.append(" rng ").append(rng((Random) get(sn.class, e, "bs")));
        s.append(" fall"); floats(s, (Float) get(sn.class, e, "bk")); s.append(" air ").append(e.bz);
        s.append(" on ").append(mc.f.b.indexOf(e.aH)).append(" under ").append(mc.f.b.indexOf(e.aG));
        return special(e, s).toString();
    }

    /** What only this kind of entity has. */
    static StringBuilder special(sn e, StringBuilder s) throws Exception {
        if (e instanceof qv t) s.append(" picture ").append(t.b).append(' ').append(t.c).append(' ').append(t.d).append(' ').append(t.a).append(' ').append(t.e.ordinal());
        if (e instanceof sl t) s.append(" stuck ").append((Boolean) get(sl.class, t, "i") ? 1 : 0).append(' ').append(t.b).append(' ').append(t.a ? 1 : 0);
        if (e instanceof wh || e instanceof dl || e instanceof gi) s.append(" is ").append(e.ad().a(16));
        if (e instanceof gi w) s.append(" owner ").append(w.A()).append('.');
        if (e instanceof ww c) s.append(" egg ").append(c.i);
        if (e instanceof fz b) s.append(" hit ").append(b.a).append(' ').append(b.b).append(' ').append(b.c);
        if (e instanceof yl c) {
            s.append(" hit ").append(c.a).append(' ').append(c.b).append(' ').append(c.c).append(" cart ").append(c.d).append(" fuel ").append(c.e);
            doubles(s, c.f, c.g);
            if (c.d == 1) for (int n = 0; n < c.a(); n++) s.append(' ').append(stack(c.f_(n)));
        }
        return s;
    }

    static String tile(ow t) throws Exception {
        StringBuilder s = new StringBuilder().append(t.e).append(' ').append(t.f).append(' ').append(t.g);
        if (t instanceof lw c) for (int n = 0; n < c.a(); n++) s.append(' ').append(stack(c.f_(n)));
        if (t instanceof sk f) s.append(" burn ").append(f.a).append(' ').append(f.b).append(' ').append(f.c);
        if (t instanceof cy m) s.append(" mob ").append(get(cy.class, m, "i")).append(" wait ").append(m.a);
        if (t instanceof yk n) s.append(" text ").append(String.join("|", n.a));
        if (t instanceof eg j) s.append(" record ").append(j.a);
        if (t instanceof tn n) s.append(" note ").append(n.a).append(' ').append(n.b ? 1 : 0);
        return s.toString();
    }

    static String stack(iz t) { return t == null ? "-" : t.c + "," + t.a + "," + t.i(); }

    static void player() throws Exception {
        dc p = mc.h;
        StringBuilder s = new StringBuilder("  me ").append(p.Y).append(" dead ").append(p.be ? 1 : 0).append(" held ").append(p.c.c).append(" slots");
        for (iz[] row : new iz[][]{p.c.a, p.c.b}) for (iz t : row) s.append(' ').append(stack(t));
        s.append(" cursor ").append(stack(p.c.i()));
        // The stacks that still squash in the hotbar, by slot. 40 is the cursor.
        List<String> pops = new ArrayList<>();
        for (int n = 0; n <= 40; n++) { iz t = n < 36 ? p.c.a[n] : n < 40 ? p.c.b[n - 36] : p.c.i(); if (t != null && t.b > 0) pops.add(n + ":" + t.b); }
        s.append(" pops ").append(String.join(",", pops));
        s.append(" window ").append(p.e == p.d ? mc.r instanceof ue ? "own" : "-" : "open " + p.e.e.size());
        s.append(" swing ").append(p.j ? 1 : 0).append(' ').append(p.k);
        s.append(" dips ").append(((Arm) mc.t.c).dips);
        s.append(" dig"); floats(s, (Float) get(os.class, mc.c, "f"), (Float) get(os.class, mc.c, "g"));
        s.append(" bed ").append(p.N() ? 1 : 0).append(' ').append(p.P()).append(" score ").append(p.g);
        s.append(" stats");
        TreeMap<Integer, Object> totals = new TreeMap<>();
        for (Map.Entry<?, ?> e : ((Map<?, ?>) get(xi.class, mc.I, "a")).entrySet()) totals.put(((vr) e.getKey()).e, e.getValue());
        for (Map.Entry<Integer, Object> e : totals.entrySet()) if (e.getKey() < 1000 || e.getKey() > 1003) s.append(' ').append(e.getKey()).append(':').append(e.getValue());
        out.println(s);
        for (iz t : p.c.a) if (t != null && t.c == 358 && ((Map<?, ?>) get(hc.class, mc.f.z, "b")).get("map_" + t.i()) instanceof iu m) {
            s = new StringBuilder("  map ").append(t.i()).append(" centre ").append(m.b).append(' ').append(m.c).append(" steps ").append(m.g);
            s.append(" pixels ").append(Integer.toHexString(Arrays.hashCode(m.f))).append(" marks ").append(m.i.size());
            for (Object o : m.i) { ax k = (ax) o; s.append(' ').append(k.a).append(' ').append(k.b).append(' ').append(k.c).append(' ').append(k.d); }
            out.println(s);
            if (from <= count && count <= to) for (int z = 0; z < 128; z++) out.println("  row " + z + " " + HexFormat.of().formatHex(m.f, z * 128, z * 128 + 128));
        }
        // What the camera looks out of. It stays with a body that has left the world.
        ls eyes = mc.i == null ? p : mc.i;
        s = new StringBuilder("  eyes");
        doubles(s, eyes.aM, eyes.aN, eyes.aO, eyes.aJ, eyes.aK, eyes.aL); floats(s, eyes.aS, eyes.aT, eyes.aU, eyes.aV);
        out.println(s.append(" fallen ").append(eyes.ad));
    }

    static void near(boolean detail) throws Exception {
        int X = in.b(mc.h.aM), Y = in.b(mc.h.aN), Z = in.b(mc.h.aO), number = 0;
        Hash things = new Hash(), blocks = new Hash();
        for (Object o : mc.f.b) {
            sn e = (sn) o;
            if (Math.abs(e.aM - X) > 8 || Math.abs(e.aN - Y) > 8 || Math.abs(e.aO - Z) > 8) continue;
            StringBuilder body = new StringBuilder(entity(e)).append(" box");
            doubles(body, e.aW.a, e.aW.b, e.aW.c, e.aW.d, e.aW.e, e.aW.f);
            String l = body.toString(); things.text(l); number++;
            if (detail) out.println("  " + l);
        }
        for (int x = X - 5; x <= X + 5; x++) for (int y = Y - 4; y <= Y + 4; y++) for (int z = Z - 5; z <= Z + 5; z++) {
            int id = mc.f.a(x, y, z), meta = mc.f.e(x, y, z);
            blocks.i(id * 16 + meta);
            if (detail && id != 0) out.println("  block " + (x - X) + " " + (y - Y) + " " + (z - Z) + " " + id + " " + meta);
        }
        List<String> tiles = new ArrayList<>();
        // A furnace that lights leaves a blank twin in the world's list, which nobody can reach.
        for (Object o : mc.f.c) { ow t = (ow) o; if (!(t instanceof uk) && mc.f.b(t.e, t.f, t.g) == t && Math.abs(t.e - X) <= 5 && Math.abs(t.f - Y) <= 4 && Math.abs(t.g - Z) <= 5) tiles.add(tile(t)); }
        Collections.sort(tiles);
        Hash stores = new Hash();
        for (String l : tiles) { stores.text(l); if (detail) out.println("  tile " + l); }
        out.println("  near " + number + " " + things + " blocks " + blocks + " tiles " + tiles.size() + " " + stores);
    }

    static void land(boolean detail) throws Exception {
        List<lm> all = new ArrayList<>();
        for (Object o : ((Map<?, ?>) get(ok.class, get(fd.class, mc.f, "v"), "e")).values()) all.add((lm) o);
        all.sort((a, b) -> a.j != b.j ? Integer.compare(a.j, b.j) : Integer.compare(a.k, b.k));
        if (detail) {
            StringBuilder order = new StringBuilder("  loaded");
            for (Object o : (List<?>) get(ok.class, get(fd.class, mc.f, "v"), "f")) order.append(' ').append(((lm) o).j).append(',').append(((lm) o).k);
            out.println(order);
        }
        Hash[] h = new Hash[5];
        for (int n = 0; n < 5; n++) h[n] = new Hash();
        for (lm c : all) {
            byte[][] parts = {c.b, c.e.a, c.f.a, c.g.a, c.h};
            StringBuilder s = new StringBuilder("  chunk ").append(c.j).append(' ').append(c.k).append(' ').append(c.n ? 1 : 0);
            for (int n = 0; n < 5; n++) { int v = Arrays.hashCode(parts[n]); h[n].i(v); s.append(' ').append(Integer.toHexString(v)); }
            if (detail) out.println(s);
            if (detail && (c.j + "," + c.k).equals(System.getenv("MELON_CELLS"))) for (int n = 0; n < 256; n++) {
                StringBuilder column = new StringBuilder("  cells " + n / 16 + " " + n % 16);
                for (int y = 0; y < 128; y++) column.append(' ').append(c.b[n * 128 + y]);
                out.println(column);
            }
        }
        StringBuilder s = new StringBuilder("  land");
        for (Hash x : h) s.append(' ').append(x);
        out.println(s);
    }

    static class Hash {
        long v = 0xcbf29ce484222325L;
        void i(int x) { v = (v ^ x & 0xffffffffL) * 0x100000001b3L; }
        void text(String s) { for (int n = 0; n < s.length(); n++) i(s.charAt(n)); }
        public String toString() { return Long.toHexString(v); }
    }

    static Field field(Class<?> c, String n) throws Exception { Field f = c.getDeclaredField(n); f.setAccessible(true); return f; }
    static Object get(Class<?> c, Object o, String n) throws Exception { return field(c, n).get(o); }
    static void set(Class<?> c, Object o, String n, Object v) throws Exception { field(c, n).set(o, v); }
    static void doubles(StringBuilder s, double... v) { for (double x : v) s.append(' ').append(Long.toHexString(Double.doubleToLongBits(x))); }
    static void floats(StringBuilder s, float... v) { for (float x : v) s.append(' ').append(Integer.toHexString(Float.floatToIntBits(x))); }
    static String rng(Random r) throws Exception { return Long.toHexString(((AtomicLong) get(Random.class, r, "seed")).get()); }

    static Object blank(Class<?> c) throws Exception {
        Class<?> u = Class.forName("sun.misc.Unsafe");
        Field f = u.getDeclaredField("theUnsafe"); f.setAccessible(true);
        return u.getMethod("allocateInstance", Class.class).invoke(f.get(null), c);
    }

    // --- the client without its hardware ---

    static class Mc extends Minecraft {
        Mc() throws Exception {
            super(null, null, null, 854, 480, false);
            set(Minecraft.class, this, "V", 10000); // Past the tick at which it goes looking for sounds.
            k = new gr("Player", "");
            z = new kv();
            B = (Quiet) blank(Quiet.class);
            C = (Hand) blank(Hand.class);
            p = (Pictures) blank(Pictures.class);
            g = (Scenery) blank(Scenery.class);
            set(n.class, g, "t", this);
            j = (Effects) blank(Effects.class);
            u = (Toast) blank(Toast.class);
            s = new Loading(this);
            // Chat lines are measured before they are shown.
            q = (sj) blank(sj.class);
            set(sj.class, q, "b", new int[256]);
            t = (View) blank(View.class);
            set(px.class, t, "j", this);
            t.c = (Arm) blank(Arm.class); // LiveEyes puts a whole one there.
            v = new uq(this);
            I = (Totals) blank(Totals.class);
            set(xi.class, I, "a", new HashMap<>()); set(xi.class, I, "b", new HashMap<>());
            c = new Control(this);
        }
        public void a(mh crash) { throw new RuntimeException("the game crashed"); }
    }
    static class Quiet extends yo {
        public void a() { } public void b() { } public void c() { }
        public void a(ls who, float partial) { }
        public void a(String n, float x, float y, float z, float v, float p) { if (n != null) hear("record " + n, x, y, z); else silent(); }
        public void b(String n, float x, float y, float z, float v, float p) {
            // Which of the two door sounds it is, chance decides.
            if (n != null && v > 0) hear(n.startsWith("random.door_") ? "random.door" : n, x, y, z, v > 1 ? 16 * v : 16, p, Math.min(v, 1));
        }
        public void a(String n, float v, float p) { hear("interface " + n, p, Math.min(v, 1) * 0.25f); }
        static void hear(String n, float... v) { if (LIVE) { StringBuilder s = new StringBuilder(n); floats(s, v); (between ? early : heard).add(s.toString()); eyes.place("sound"); } }
        /** A record stops, or there is only smoke: the game was there, but there is nothing to compare. */
        static void silent() { if (LIVE) eyes.place("silent"); }
    }
    static class Hand extends vy { Hand() { super(null); } public void a() { } public void b() { pointer[0] = mc.d / 2; pointer[1] = mc.e / 2; released = true; } public void c() { } }
    static class Pictures extends ji { Pictures() { super(null, null); } public int b(String n) { return 0; } public void a() { } }
    /** Draws nothing, but listens to the world: the numbered effects take their random numbers from it. */
    static class Scenery extends n {
        Scenery() { super(null, null); }
        public void a(fd w) {
            try {
                fd old = (fd) get(n.class, this, "k");
                if (old != null) old.b((pm) this);
                set(n.class, this, "k", w);
            } catch (Exception e) { throw new RuntimeException(e); }
            if (w != null) w.a((pm) this);
        }
        public void d() { }
        public void a(gs who, int kind, int x, int y, int z, int data) { if (kind == 2000) Quiet.silent(); if (LIVE || kind != 2001) super.a(who, kind, x, y, z, data); }
        public void a(int x, int y, int z) { }
        public void b(int x0, int y0, int z0, int x1, int y1, int z1) { }
        public void a(String s, int x, int y, int z) { if (LIVE) super.a(s, x, y, z); }
        public void a(String s, double x, double y, double z, float v, float p) { if (LIVE) super.a(s, x, y, z, v, p); }
        public void a(String s, double x, double y, double z, double vx, double vy, double vz) { }
        public void a(sn e) { }
        public void b(sn e) { }
        public void e() { }
        public void a(int x, int y, int z, ow t) { }
    }
    static class Effects extends dn { Effects() { super(null, null); } public void a() { } public void a(fd w) { } public void a(xw e) { } public void a(int x, int y, int z, int f) { } public void a(int x, int y, int z, int id, int m) { } }
    static class Toast extends vu { Toast() { super(null); } public void a(ny a) { } public void b(ny a) { hinted = true; } }
    static class Loading extends mk { Loading(Minecraft m) { super(m); } public void a(String s) { } public void b(String s) { } public void c(String s) { } public void d(String s) { } public void a(int n) { } }
    /** Aims, but does not draw. */
    static class View extends px { View(Minecraft m) { super(m); }
        public void a() { if (LIVE) try { set(px.class, this, "l", (Integer) get(px.class, this, "l") + 1); c.a(); rain(); heard.addAll(early); early.clear(); } catch (Exception e) { throw new RuntimeException(e); } }
        /** Drops around the viewer, for the sound they make. They are entities, but nobody else counts them. */
        void rain() throws Exception {
            Object ids = get(sn.class, null, "a");
            if (get(px.class, this, "J") == null) set(px.class, this, "J", new Random(0)); // Seeded again in each tick.
            Method rain = px.class.getDeclaredMethod("c");
            rain.setAccessible(true);
            Det.apart(() -> rain.invoke(this));
            set(sn.class, null, "a", ids);
        }
    }
    static class Arm extends ra {
        int dips;
        Arm(Minecraft m) { super(m); }
        public void a() { if (LIVE) super.a(); }
        public void b() { dips++; super.b(); }
        public void c() { dips++; super.c(); }
    }
    static class Totals extends xi { Totals() { super(null, null); } public void b() { } public void c() { } public void d() { } }
    static class Control extends os {
        Control(Minecraft m) { super(m); }
        public gs b(fd w) {
            Me me = new Me(a, w);
            if (LIVE) try { set(sn.class, me, "bs", new Random(seed + 77)); } catch (Exception e) { throw new RuntimeException(e); }
            return me;
        }
    }
    /** The player as he is, without the picture of an item flying to him, which would draw random numbers. */
    static class Me extends dc {
        Me(Minecraft m, fd w) { super(m, w, m.k, w.t.g); }
        public void b(sn item, int n) { }
    }

    /** Never touches the disk. */
    static class NoSave implements wt {
        public ei c() { return null; }
        public void b() { }
        public bf a(xa x) { return null; }
        public void a(ei a, List b) { }
        public void a(ei a) { }
        public File a(String s) { return null; }
    }
}
