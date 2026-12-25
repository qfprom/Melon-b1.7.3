import java.io.*;
import java.util.*;
import net.minecraft.client.Minecraft;
import org.lwjgl.input.Keyboard;
import org.lwjgl.input.Mouse;
import org.lwjgl.opengl.Display;

/**
 * Runs the real client tick (Minecraft.k) and the real player controllers on scripted input. World,
 * renderer and player are blank objects that write down the calls they get. The script is described in
 * tools/test_client_tick_parity.py.
 */
public class TickOracle {
    static final List<String> log = ShellOracle.log;
    static final List<String> requests = new ArrayList<>();
    static final Map<String, Integer> blocks = new HashMap<>();
    static boolean useResult, airResult;
    static int consumed;

    static class Client extends Minecraft {
        Client() { super(null, null, null, 0, 0, false); }
        @Override public void a(mh crash) {}
        // Opening a screen turns drawing back on, which needs a window.
        @Override public void a(da screen) { super.a(screen); w = true; }
        @Override public void j() { requests.add("fullscreen"); }
        // Would ask the network for a typed command; there is none here.
        @Override public boolean b(String chat) { return false; }
    }

    static class Options extends kv {
        @Override public void b() {}
    }

    static class Player extends dc {
        boolean asleep;
        Player() { super(null, null, null, 0); }
        @Override public boolean N() { return asleep; }
        @Override public void D() { log.add("drop"); }
        @Override public void J() { log.add("swing"); }
        @Override public iz G() { return null; }
        @Override public boolean b(uu block) { return false; }
        @Override public void a(vr stat, int amount) {}
        @Override public void a(String chat) { log.add("chat " + chat); }
    }

    static class World extends fd {
        Player player;
        World() { super((fd) null, null); }
        @Override public cl w() { return null; }
        @Override public int a(int x, int y, int z) { return blocks.getOrDefault(x + " " + y + " " + z, 0); }
        @Override public int e(int x, int y, int z) { return 0; }
        @Override public boolean f(int x, int y, int z, int id) {
            log.add("break " + x + " " + y + " " + z);
            blocks.remove(x + " " + y + " " + z);
            return true;
        }
        @Override public void d(int x, int y, int z, int meta) {}
        @Override public void b(int x, int y, int z, int a, int b, int c) {}
        @Override public void a(gs who, int x, int y, int z, int face) { log.add("hit " + x + " " + y + " " + z + " " + face); }
        @Override public void a(gs who, int effect, int x, int y, int z, int data) { log.add("click " + x + " " + y + " " + z); }
        @Override public void e(int effect, int x, int y, int z, int data) {}
        @Override public void g(sn entity) {}
        @Override public void g() {
            player.a.a(player);
            uo m = player.a;
            log.add("tick " + ShellOracle.bits(m.a) + " " + ShellOracle.bits(m.b) + " " + m.d + " " + m.e);
        }
        @Override public void a(boolean monsters, boolean animals) {}
        @Override public void l() {}
        @Override public void q(int x, int y, int z) {}
    }

    static class Particles extends dn {
        Particles() { super(null, null); }
        @Override public void a() {}
        @Override public void a(int x, int y, int z, int face) { log.add("chips " + x + " " + y + " " + z + " " + face); }
        @Override public void a(int x, int y, int z, int id, int meta) {}
    }

    static class Clouds extends n {
        Clouds() { super(null, null); }
        @Override public void d() {}
        @Override public void a() {}
    }

    static class Camera extends px {
        Camera() { super(null); }
        @Override public void a(float partial) {}
        @Override public void a() { log.add("renderer"); c.a(); }
    }

    static class Hand extends ra {
        Hand() { super(null); }
        @Override public void b() { log.add("placed"); super.b(); }
        @Override public void c() { log.add("used"); super.c(); }

        /** The item on screen, and its height at the last tick and now. */
        String state() throws Exception {
            iz item = (iz) ShellOracle.get(ra.class, "b", this);
            return (item == null ? "-" : item.c + ":" + item.i()) + " " + ShellOracle.bits((float) ShellOracle.get(ra.class, "d", this))
                + " " + ShellOracle.bits((float) ShellOracle.get(ra.class, "c", this));
        }
    }

    static class Textures extends ji {
        Textures() { super(null, null); }
        @Override public int b(String path) { return 0; }
        @Override public void a() {}
    }

    static class Stats extends xi {
        Stats() { super(null, null); }
        @Override public void d() {}
        @Override public void b() {}
        @Override public void c() {}
        @Override public void a(vr stat, int amount) {}
    }

    static class Hud extends uq {
        Hud() { super(null); }
        @Override public void a() {}
        @Override public void b() {}
    }

    static class Grab extends vy {
        Grab() { super(null); }
        @Override public void a() { requests.add("grab true"); }
        @Override public void b() { requests.add("grab false"); }
        @Override public void c() {}
    }

    static class Wire extends nb {
        Wire() { super(null, null, 0); }
        @Override public void b(ki packet) {
            if (packet instanceof ho) log.add("slot " + ((ho) packet).a);
            if (!(packet instanceof jv)) return;
            jv dig = (jv) packet;
            String place = dig.a + " " + dig.b + " " + dig.c + " " + dig.d;
            log.add((dig.e == 0 ? "hit " : "dug ") + place);
        }
    }

    static class Container extends dw {
        @Override public boolean b(gs player) { return true; }
    }

    static boolean use(gs player, int x, int y, int z, int face) {
        log.add("use " + x + " " + y + " " + z + " " + face);
        iz held = player.c.b();
        if (held != null) held.a -= consumed;
        return useResult;
    }

    static class Local extends os {
        Local(Minecraft client) { super(client); }
        @Override public boolean a(gs p, fd w, iz item, int x, int y, int z, int face) { return use(p, x, y, z, face); }
        @Override public boolean a(gs p, fd w, iz item) { log.add("air"); return airResult; }
        @Override public void a(gs p, sn e) { log.add("interact " + e.aD); }
        @Override public void b(gs p, sn e) { log.add("attack " + e.aD); }
        @Override public iz a(int window, int slot, int button, boolean shift, gs p) { return null; }
        @Override public void a(int window, gs p) {}
    }

    static class Remote extends xk {
        Remote(Minecraft client, nb wire) { super(client, wire); }
        @Override public boolean a(gs p, fd w, iz item, int x, int y, int z, int face) { return use(p, x, y, z, face); }
        @Override public boolean a(gs p, fd w, iz item) { log.add("air"); return airResult; }
        @Override public void a(gs p, sn e) { log.add("interact " + e.aD); }
        @Override public void b(gs p, sn e) { log.add("attack " + e.aD); }
        @Override public iz a(int window, int slot, int button, boolean shift, gs p) { return null; }
        @Override public void a(int window, gs p) {}
    }

    static final Map<Class<?>, String> SCREENS = Map.of(oz.class, "Pause", ch.class, "GameOver", gh.class, "Sleeping", ue.class, "Inventory", gc.class, "Chat");

    /** Loads a world the way the screens do, while these keys (code, down) are pressed. */
    static class Loading extends da {
        final int[] keys;
        boolean clicked, ticked;
        Loading(int[] keys) { this.keys = keys; }

        void load() {
            client.a((da) null);
            for (int i = 0; i < keys.length; i += 2) {
                Keyboard.down[keys[i]] = keys[i + 1] == 1;
                Keyboard.events.add(new int[]{keys[i], keys[i + 1]});
            }
            player.a = new lr(client.z);
            client.a((da) null);
        }
        @Override protected void a(int x, int y, int button) { if (clicked) load(); }
        @Override protected void a(char letter, int key) { if (!ticked) super.a(letter, key); }
        @Override public void a() {
            if (!ticked) return;
            for (int i = 0; i < keys.length; i += 2) Keyboard.down[keys[i]] = keys[i + 1] == 1;
            client.a((da) null);
        }
    }

    static void load(String how, int[] keys) throws Exception {
        start(how.equals("joined"));
        Loading screen = new Loading(keys);
        client.a(screen);
        screen.clicked = how.equals("button");
        screen.ticked = how.equals("joined");
        if (screen.clicked) Mouse.events.add(new int[]{0, 1, 0});
        // A server lets go of its last screen in a tick, after that screen has read the keys.
        if (screen.ticked) for (int i = 0; i < keys.length; i += 2) Keyboard.events.add(new int[]{keys[i], keys[i + 1]});
        client.k();
        if (how.equals("drawn")) screen.load();
        Hand hand = ShellOracle.blank(Hand.class);
        ShellOracle.set(ra.class, "a", hand, client);
        client.t.c = hand;
        ShellOracle.Recorder.playing.clear();
        log.clear();
        requests.removeIf(r -> !r.equals("fullscreen"));
    }

    static File sounds;
    static Client client;
    static Player player;

    static void start(boolean remote) throws Exception {
        log.clear();
        requests.clear();
        blocks.clear();
        useResult = airResult = false;
        consumed = 0;
        Mouse.events.clear();
        Keyboard.events.clear();
        Arrays.fill(Mouse.down, false);
        Arrays.fill(Keyboard.down, false);
        Display.active = true;
        client = ShellOracle.blank(Client.class);
        client.d = 854;
        client.e = 480;
        client.z = new Options();
        client.w = true;
        ShellOracle.set(Minecraft.class, "T", client, new py(20.0f));
        player = ShellOracle.blank(Player.class);
        player.a = new lr(client.z);
        ShellOracle.set(dc.class, "b", player, client);
        player.Y = 20;
        player.c = ShellOracle.blank(ix.class);
        player.c.a = new iz[36];
        Container container = new Container();
        player.d = container;
        player.e = container;
        World world = ShellOracle.blank(World.class);
        world.player = player;
        world.B = remote;
        player.aI = world;
        client.f = world;
        client.h = player;
        client.i = player;
        client.t = ShellOracle.blank(Camera.class);
        client.t.c = ShellOracle.blank(Hand.class);
        ShellOracle.set(ra.class, "a", client.t.c, client);
        client.j = ShellOracle.blank(Particles.class);
        client.g = ShellOracle.blank(Clouds.class);
        client.p = ShellOracle.blank(Textures.class);
        client.I = ShellOracle.blank(Stats.class);
        client.v = ShellOracle.blank(Hud.class);
        client.C = ShellOracle.blank(Grab.class);
        client.c = remote ? new Remote(client, ShellOracle.blank(Wire.class)) : new Local(client);
        client.B = new yo();
        client.B.a(client.z);
        ShellOracle.Recorder.playing.clear();
        // The game's own reader of the sound folder, which F3+S runs again.
        cz files = ShellOracle.blank(cz.class);
        files.a = sounds;
        ShellOracle.set(cz.class, "b", files, client);
        ShellOracle.set(Minecraft.class, "U", client, files);
        files.a();
        client.a((da) null);
        log.clear();
        requests.clear();
    }

    public static void main(String[] args) throws Exception {
        ShellOracle.set(yo.class, "a", null, ShellOracle.blank(ShellOracle.Recorder.class));
        ShellOracle.set(yo.class, "g", null, true);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        long gap = 0;
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            int[] v = new int[w.length];
            for (int i = 1; i < w.length; i++) try { v[i] = Integer.parseInt(w[i]); } catch (NumberFormatException e) { }
            switch (w[0]) {
                case "sounds": sounds = new File(line.substring(7)); break;
                case "start": start(v[1] == 1); break;
                case "load": load(w[1], Arrays.copyOfRange(v, 2, v.length)); break;
                case "button":
                    Mouse.down[v[1]] = v[2] == 1;
                    Mouse.events.add(new int[]{v[1], v[2], 0});
                    break;
                case "wheel": Mouse.events.add(new int[]{-1, 0, v[1]}); break;
                case "key":
                    Keyboard.down[v[1]] = v[2] == 1;
                    Keyboard.events.add(new int[]{v[1], v[2]});
                    break;
                case "pick":
                    if (v.length == 1) {
                        client.y = null;
                    } else if (v.length == 2) {
                        Player target = ShellOracle.blank(Player.class);
                        target.aD = v[1];
                        client.y = ShellOracle.blank(vf.class);
                        client.y.a = jg.b;
                        client.y.g = target;
                    } else {
                        client.y = ShellOracle.blank(vf.class);
                        client.y.a = jg.a;
                        client.y.b = v[1];
                        client.y.c = v[2];
                        client.y.d = v[3];
                        client.y.e = v[4];
                    }
                    break;
                case "block": blocks.put(v[1] + " " + v[2] + " " + v[3], v[4]); break;
                case "item":
                    // An equal stack in the same slot stays the same object. Melon has no other notion of a stack.
                    iz old = player.c.a[v[1]];
                    if (old != null && v[2] > 0 && old.c == v[3] && old.i() == v[4]) { old.a = v[2]; break; }
                    player.c.a[v[1]] = v[2] > 0 ? new iz(v[3], v[2], v[4]) : null; break;
                case "wear": if ((client.l() || client.r == null || !client.r.c()) && player.c.b() != null && player.c.b().c > 255) player.c.b().b(player.c.b().i() + v[1]); break;
                case "result": useResult = v[1] == 1; airResult = v[2] == 1; consumed = v[3]; break;
                case "player": player.Y = v[1]; player.asleep = v[2] == 1; break;
                case "active": Display.active = v[1] == 1; break;
                case "unfocused": {
                    Camera camera = (Camera) client.t;
                    ShellOracle.set(px.class, "j", camera, client);
                    ShellOracle.set(px.class, "H", camera, System.currentTimeMillis() - v[1]);
                    ShellOracle.set(px.class, "n", camera, new cu());
                    ShellOracle.set(px.class, "o", camera, new cu());
                    boolean active = Display.active;
                    Display.active = false;
                    camera.b(0.0f);
                    Display.active = active;
                    break;
                }
                case "gap": gap = v[1]; break;
                default: {
                    client.o = !client.l() && client.r != null && client.r.c();
                    ShellOracle.set(Minecraft.class, "P", client, System.currentTimeMillis() - gap);
                    gap = 0;
                    ShellOracle.set(Minecraft.class, "V", client, (int) ShellOracle.get(Minecraft.class, "V", client) + 1);
                    client.k();
                    String screen = client.r == null ? "none" : SCREENS.getOrDefault(client.r.getClass(), client.r.getClass().getName());
                    log.add("hand " + ((Hand) client.t.c).state());
                    log.addAll(requests);
                    requests.clear();
                    log.add("state " + screen + " " + client.N + " " + client.z.z + " " + client.z.B + " " + client.z.A + " " + client.z.E
                        + " " + player.c.c + " " + client.z.e + " " + client.o);
                    ShellOracle.flush();
                }
            }
        }
        System.out.flush();
        Runtime.getRuntime().halt(0);
    }
}
