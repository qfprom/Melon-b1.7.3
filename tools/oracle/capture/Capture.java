import java.awt.image.BufferedImage;
import java.io.*;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.util.*;
import net.minecraft.client.Minecraft;
import org.lwjgl.opengl.GL11;

/**
 * Plays the real client by script and takes pictures, without a window (HiddenDisplay). Start it with CaptureLoader.
 *
 * Arguments: game folder, width, height, random seed. The game folder must be a scratch one: options, saves and
 * statistics are written there. Commands come in on stdin, one per line, and each gets one line back, "ok ..." or
 * "error ...". Our client takes the same commands on its control port with --stepped; tools/visual_parity.py
 * sends both the same script. The commands under "building" exist only here.
 */
public class Capture {
    static PrintStream out;
    static Game mc;
    static long seed;
    static float partial = 1;

    public static void main(String[] a) throws Exception {
        out = new PrintStream(new FileOutputStream(FileDescriptor.out), true, "UTF-8");
        System.setOut(System.err);
        File home = new File(a[0]).getAbsoluteFile();
        if (!home.getPath().replace('\\', '/').contains("/.local/")) throw new IllegalArgumentException("the game folder has to be below .local");
        home.mkdirs();
        HiddenDisplay.width = Integer.parseInt(a[1]);
        HiddenDisplay.height = Integer.parseInt(a[2]);
        seed = Long.parseLong(a[3]);
        CaptureRt.resetWorld(seed);
        CaptureRt.resetScene(seed);
        // The folder is chosen once; everything the game reads or writes is below it.
        set(Minecraft.class, null, "af", home);
        mc = new Game();
        mc.k = new gr("Player", "");
        // The first window and the achievement map each make a picture of items, which takes a random number. Not during a scene.
        Class.forName("id");
        Class.forName("dv");
        // Our title screen draws its splash number from this seed.
        ((Random) get(fu.class, null, "a")).setSeed(CaptureRt.START ^ 0x5DEECE66L);
        mc.a();
        // Sounds stay off, because options.txt has them at zero while the game starts. The screens show them on.
        mc.z.a = mc.z.b = 1;
        mc.K = "60 fps, 0 chunk updates";
        say("ready " + GL11.glGetString(GL11.GL_RENDERER) + " | " + GL11.glGetString(GL11.GL_VERSION));

        BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        String line;
        while ((line = in.readLine()) != null) {
            line = line.trim();
            if (line.equals("quit")) break;
            if (line.isEmpty()) continue;
            try { say(("ok " + run(line)).trim()); }
            catch (Throwable t) { t.printStackTrace(); say("error " + t); }
        }
        HiddenDisplay.destroy();
        System.exit(0);
    }

    static void say(String s) { out.println(s.replace('\n', ' ').replace('\r', ' ')); }
    static int i(String s) { return Integer.parseInt(s); }
    static double d(String s) { return Double.parseDouble(s); }

    static String run(String line) throws Exception {
        String[] p = line.split(" +");
        String rest = line.contains(" ") ? line.substring(line.indexOf(' ') + 1) : "";
        fd w = mc.f;
        switch (p[0]) {
            // --- time and pictures ---
            case "step" -> { if (p.length > 2) partial = Float.parseFloat(p[2]); for (int n = 0; n < i(p[1]); n++) { tick(); frame(); } }
            case "frames" -> { if (p.length > 2) partial = Float.parseFloat(p[2]); for (int n = 0; n < i(p[1]); n++) frame(); }
            case "settle" -> { return "" + settle(i(p[1])); }
            case "shot" -> save(new File(rest));
            case "state" -> {
                String s = "screen " + (mc.r == null ? "none" : mc.r.getClass().getName()) + " ticks " + CaptureRt.ticks;
                return mc.h == null ? s : s + " pos " + mc.h.aM + " " + mc.h.aN + " " + mc.h.aO + " view " + mc.h.aS + " " + mc.h.aT + " health " + mc.h.Y
                    + " time " + w.t() + " entities " + w.b.size() + " pick " + (mc.y == null ? "-" : mc.y.a == jg.a ? mc.y.b + "," + mc.y.c + "," + mc.y.d + ":" + w.a(mc.y.b, mc.y.c, mc.y.d) : "entity");
            }
            case "entities" -> {
                StringBuilder s = new StringBuilder();
                for (Object o : w.b) { sn e = (sn) o; s.append(jc.b(e)).append(' ').append(e.aM + " " + e.aN + " " + e.aO).append(e.aH == null ? "" : " on " + jc.b(e.aH)).append(';'); }
                return s.toString();
            }
            // The next number of each source. A tick starts them anew, so looking changes nothing.
            case "dice" -> { return CaptureRt.seed() + " " + Double.doubleToLongBits(CaptureRt.random()) + " " + w.r.nextLong(); }
            case "chunks" -> {
                StringBuilder s = new StringBuilder();
                for (Object o : (List<?>) get(ok.class, get(fd.class, w, "v"), "f")) { lm c = (lm) o; s.append(c.j).append(' ').append(c.k).append(';'); }
                return s.toString();
            }
            // --- input ---
            case "pointer" -> HiddenMouse.move(i(p[1]), mc.e - 1 - i(p[2]));
            case "down" -> HiddenMouse.button(i(p[1]), true);
            case "up" -> HiddenMouse.button(i(p[1]), false);
            case "keydown" -> { int k = org.lwjgl.input.Keyboard.getKeyIndex(p[1]); if (k == 0) throw new IllegalArgumentException("no key " + p[1]); HiddenKeyboard.press(k, p[1].length() == 1 ? Character.toLowerCase(p[1].charAt(0)) : '\0'); }
            case "keyup" -> HiddenKeyboard.release(org.lwjgl.input.Keyboard.getKeyIndex(p[1]));
            case "type" -> { for (char c : rest.toCharArray()) { HiddenKeyboard.press(0, c); HiddenKeyboard.release(0); } }
            // --- the game ---
            case "start" -> { reseed(); enter(p[1], p[1], 0); }
            case "leave" -> { mc.a((da) null); mc.a((fd) null); mc.a(new fu()); }
            case "chat" -> mc.v.a(rest);
            case "record" -> mc.v.b(rest);
            case "award" -> { for (int n = 1; n < p.length; n++) mc.I.a((ny) ep.e.get(i(p[n])), 1); }
            case "count" -> mc.I.a(jl.a(i(p[1])), i(p[2]));
            case "toast" -> mc.u.a((ny) ep.e.get(i(p[1])));
            // The angle at which dropped items start is random, in the order chunks load.
            case "hover" -> { for (Object e : w.b) if (e instanceof hl item) item.d = Float.parseFloat(p[1]); }
            // Another player, as a server would report him: name, place, yaw, item in hand. He has no skin address, so nothing is downloaded.
            case "stranger" -> {
                xz s = new xz(w, p[1]);
                s.bA = null;
                s.b(d(p[2]), d(p[3]), d(p[4]), Float.parseFloat(p[5]), 0F);
                if (i(p[6]) != 0) s.c.a[s.c.c] = new iz(i(p[6]), 1, 0);
                w.b(s);
                startDice();
            }
            // Beta saves nobody's seat, so riders sit down here.
            case "ride" -> nearest(p[1]).i(nearest(p[2]));
            // For scenes that are worth nothing without a rider.
            case "riding" -> { if (nearest(p[1]).aH == null) throw new IllegalStateException(p[1] + " does not ride"); }
            case "open" -> mc.a(screen(p[1], rest));
            case "particle" -> { for (int n = 0; n < i(p[2]); n++) w.a(p[1], d(p[3]), d(p[4]), d(p[5]), d(p[6]), d(p[7]), d(p[8])); }
            case "crumbs" -> mc.j.a(i(p[1]), i(p[2]), i(p[3]), i(p[4]), i(p[5]));

            // --- building ---
            case "create" -> { reseed(); enter(p[1], p[1], Long.parseLong(p[2])); return mc.f.u().a + " " + mc.f.u().b + " " + mc.f.u().c; }
            // The first free cell above the ground in this column.
            case "top" -> { return p[1] + " " + w.d(i(p[1]), i(p[2])) + " " + p[2]; }
            case "where" -> { return mc.h.aM + " " + mc.h.aW.b + " " + mc.h.aO; }
            // Makes the chunks around a block, this many in each direction.
            case "load" -> {
                int cx = i(p[1]) >> 4, cz = i(p[2]) >> 4, r = i(p[3]);
                for (int x = cx - r; x <= cx + r; x++) for (int z = cz - r; z <= cz + r; z++) w.a(x * 16, 64, z * 16);
                light();
            }
            // The same land around the player in both games, so that distant mobs live and vanish alike.
            case "land" -> {
                int cx = (int) Math.floor(mc.h.aM) >> 4, cz = (int) Math.floor(mc.h.aO) >> 4, r = i(p[1]);
                for (int x = cx - r; x <= cx + r; x++) for (int z = cz - r; z <= cz + r; z++) w.c(x, z);
                light();
                startDice();
            }
            case "id" -> { return w.a(i(p[1]), i(p[2]), i(p[3])) + " " + w.e(i(p[1]), i(p[2]), i(p[3])); }
            case "snow" -> { return snow(i(p[1])); }
            // Without neighbour updates, so that things stay as they are put.
            case "block" -> w.a(i(p[1]), i(p[2]), i(p[3]), i(p[4]), i(p[5]));
            case "place" -> w.b(i(p[1]), i(p[2]), i(p[3]), i(p[4]), i(p[5]));
            case "fill" -> { for (int x = i(p[1]); x <= i(p[4]); x++) for (int y = i(p[2]); y <= i(p[5]); y++) for (int z = i(p[3]); z <= i(p[6]); z++) w.a(x, y, z, i(p[7]), i(p[8])); }
            case "tile" -> { if (w.b(i(p[1]), i(p[2]), i(p[3])) == null) throw new IllegalStateException("no tile entity"); }
            case "put" -> ((lw) w.b(i(p[1]), i(p[2]), i(p[3]))).a(i(p[4]), new iz(i(p[5]), i(p[6]), i(p[7])));
            case "sign" -> { String[] t = rest.split(" +", 4); String[] l = t[3].split("\\|", -1); yk s = (yk) w.b(i(t[0]), i(t[1]), i(t[2])); for (int n = 0; n < 4; n++) s.a[n] = n < l.length ? l[n] : ""; }
            case "burn" -> { sk f = (sk) w.b(i(p[1]), i(p[2]), i(p[3])); f.a = i(p[4]); f.b = i(p[5]); f.c = i(p[6]); }
            case "spawner" -> ((cy) w.b(i(p[1]), i(p[2]), i(p[3]))).a(p[4]);
            case "summon" -> summon(p);
            case "nether" -> { mc.m(); mc.a((da) null); }
            case "cave" -> { return cave(i(p[1]), i(p[2]), i(p[3])); }
            case "sea" -> { return sea(i(p[1]), i(p[2]), i(p[3])); }
            case "clear" -> { for (Object o : new ArrayList<Object>(w.b)) if (o != mc.h) w.e((sn) o); }
            case "light" -> light();
            default -> throw new IllegalArgumentException("unknown command " + p[0]);
        }
        return "";
    }

    static void enter(String folder, String name, long worldSeed) throws Exception {
        mc.c = new os(mc);
        mc.a(folder, name, worldSeed);
        mc.a((da) null);
        // The frame after loading would notice that the title no longer pauses the game.
        mc.o = false;
        // Particles of an earlier world leave no trace.
        CaptureRt.resetParticles(seed);
        set(dn.class, mc.j, "d", new Random(CaptureRt.particleSeed()));
        startDice();
    }

    static void startDice() throws Exception {
        // What the world and the player draw from starts from the clock. Ours starts like this.
        reseedWorld(seed * 31 + CaptureRt.ticks);
        set(fd.class, mc.f, "Q", 6000);
        // Entities got theirs in the order the chunks were loaded, so each starts from its place instead.
        for (sn e : new ArrayList<sn>(mc.f.b)) {
            if (e != mc.h) set(sn.class, e, "bs", new Random(seed + (long) Math.floor(e.aM * 32) * 341873 + (long) Math.floor(e.aO * 32) * 132897));
            // These two have drawn a pace from it already.
            if (e instanceof uw) set(uw.class, e, "c", 10);
            if (e instanceof xt) set(xt.class, e, "l", 0.15F);
        }
        set(sn.class, mc.h, "bs", new Random(seed + 77));
    }

    static void reseed() throws Exception {
        long s = seed * 31 + CaptureRt.ticks;
        CaptureRt.resetWorld(s);
        for (uu b : uu.m) if (b != null) for (Field f : b.getClass().getDeclaredFields()) if (f.getType() == Random.class) { f.setAccessible(true); f.set(b, new Random(s)); }
        if (mc != null && mc.f != null) reseedWorld(s);
    }

    /** Mobs appear where the world's own numbers say. The two games load chunks at different times, which draws from them too. */
    static void reseedWorld(long s) throws Exception {
        mc.f.r = new Random(s ^ 0x77);
        mc.f.g = (int) s;
        for (Object t : mc.f.c) if (t instanceof az) set(az.class, t, "b", new Random(s));
    }

    static da screen(String name, String rest) {
        return switch (name) {
            case "none" -> null;
            case "title" -> new fu();
            case "chat" -> new gc();
            case "pause" -> new oz();
            case "dead" -> new ch();
            case "sleep" -> new gh();
            case "inventory" -> new ue(mc.h);
            case "disconnected" -> new ex("disconnect.disconnected", rest.substring(name.length()).trim());
            default -> throw new IllegalArgumentException("unknown screen " + name);
        };
    }

    static void tick() throws Exception {
        CaptureRt.ticks++;
        // The loop around the tick counts too, and a held button clicks again by that count. At 6000 it would ask a server for the login.
        int v = (int) get(Minecraft.class, mc, "V") + 1;
        set(Minecraft.class, mc, "V", v == 6000 ? 6001 : v);
        reseed();
        mc.k();
        // The game spreads light while it draws, so how far it gets in a tick depends on the frame rate. Here it always finishes.
        if (mc.f != null) light();
    }

    /** One turn of the game's own loop, without its timer and its sleep. */
    static void frame() throws Exception {
        eq.b();
        bt.b();
        cv.a = mc.z.j;
        GL11.glEnable(GL11.GL_TEXTURE_2D);
        if (mc.f != null) mc.f.j();
        if (mc.h != null && mc.h.L()) mc.z.A = false;
        if (!mc.w) {
            if (mc.c != null) mc.c.a(partial);
            mc.t.b(partial);
        }
        if (mc.z.B) {
            var graph = Minecraft.class.getDeclaredMethod("a", long.class);
            graph.setAccessible(true);
            graph.invoke(mc, 0L);
        } else set(Minecraft.class, mc, "M", CaptureRt.nanos());
        mc.u.a();
        mc.o = !mc.l() && mc.r != null && mc.r.c();
        int error = GL11.glGetError();
        if (error != 0) System.err.println("GL error " + error);
    }

    /** A dry spot below ground where one can see six blocks north, within `r` blocks: "x y z" of the feet. */
    static String cave(int cx, int cz, int r) {
        for (int y = 12; y < 50; y++) for (int x = cx - r; x <= cx + r; x++) for (int z = cz - r; z <= cz + r; z++) {
            boolean good = mc.f.h(x, y - 1, z);
            for (int n = 0; good && n <= 6; n++) good = mc.f.a(x, y, z - n) == 0 && mc.f.a(x, y + 1, z - n) == 0 && mc.f.a(eb.a, x, y, z - n) == 0;
            if (good) return x + " " + y + " " + z;
        }
        throw new IllegalStateException("no cave");
    }

    /** The nearest place where it snows, searched in steps of 64 blocks: "x z". */
    static String snow(int rings) {
        for (int r = 0; r <= rings; r++) for (int x = -r; x <= r; x++) for (int z = -r; z <= r; z++)
            if (Math.max(Math.abs(x), Math.abs(z)) == r && mc.f.a().a(x * 64, z * 64).c()) return x * 64 + " " + z * 64;
        throw new IllegalStateException("no snow");
    }

    /** A place with at least six blocks of water: "x y z" of the surface. */
    static String sea(int cx, int cz, int r) {
        for (int x = cx - r; x <= cx + r; x += 4) for (int z = cz - r; z <= cz + r; z += 4) {
            boolean good = true;
            for (int n = 0; good && n < 6; n++) good = mc.f.a(x, 62 - n, z) == 9;
            if (good) return x + " 62 " + z;
        }
        throw new IllegalStateException("no sea");
    }

    static void light() { while (mc.f.j()) { } }

    /** Brings the picture to rest without moving the world: the view's own ticks, light, and every chunk mesh. */
    static int settle(int ticks) throws Exception {
        // Ours loads this land around the player ahead of need. The game does it as its frames come to need it, up to
        // one chunk less far out (see docs/KNOWN_DIFFERENCES.md), and other land would mean other animals.
        if (mc.h != null) {
            int cx = (int) mc.h.aM >> 4, cz = (int) mc.h.aO >> 4, r = Math.max(10, (Math.min(64 << 3 - mc.z.e, 400) / 16 + 1) / 2 + 1);
            for (int x = cx - r; x <= cx + r; x++) for (int z = cz - r; z <= cz + r; z++) { mc.f.a(x * 16, 64, z * 16); light(); }
        }
        light();
        for (int n = 0; n < ticks; n++) {
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, mc.p.b("/terrain.png"));
            mc.p.a();
            mc.t.a();
            mc.g.d();
        }
        // The first frame places the sections around the camera. The game then looks at a sixteenth of them per
        // frame to see which are in view.
        frame();
        int rounds = 0;
        List<?> waiting = (List<?>) get(n.class, mc.g, "m");
        while (!waiting.isEmpty() && rounds++ < 100_000) { mc.g.a(mc.i, false); light(); }
        for (int n = 0; n < 17; n++) frame();
        return waiting.size();
    }

    /** summon Name x y z yaw pitch [Tag=1b|1s|1i ...] [Item=id,count,damage] */
    /** "me", "stranger", or the nearest entity with this name in save files. */
    static sn nearest(String name) {
        if (name.equals("me")) return mc.h;
        sn best = null;
        for (Object o : mc.f.b) {
            sn e = (sn) o;
            if (e != mc.h && name.equals(e instanceof gs ? "stranger" : jc.b(e)) && (best == null || e.g(mc.h) < best.g(mc.h))) best = e;
        }
        if (best == null) throw new IllegalArgumentException("nobody is called " + name);
        return best;
    }

    static void summon(String[] p) throws Exception {
        nu t = new nu();
        t.a("id", p[1]);
        t.a("Pos", numbers(true, d(p[2]), d(p[3]), d(p[4])));
        t.a("Motion", numbers(true, 0, 0, 0));
        t.a("Rotation", numbers(false, d(p[5]), d(p[6])));
        t.a("Health", (short) 20);
        t.a("Air", (short) 300);
        t.a("OnGround", true);
        for (int n = 7; n < p.length; n++) {
            String k = p[n].substring(0, p[n].indexOf('=')), v = p[n].substring(p[n].indexOf('=') + 1);
            if (k.equals("Item")) { String[] s = v.split(","); t.a("Item", new iz(i(s[0]), i(s[1]), i(s[2])).a(new nu())); continue; }
            String number = v.substring(0, v.length() - 1);
            switch (v.charAt(v.length() - 1)) {
                case 'b' -> t.a(k, Byte.parseByte(number));
                case 's' -> t.a(k, Short.parseShort(number));
                case 'i' -> t.a(k, i(number));
                case 'f' -> t.a(k, Float.parseFloat(number));
                // Text ends in an underscore.
                default -> t.a(k, number);
            }
        }
        sn e = jc.a(t, mc.f);
        if (e == null) throw new IllegalArgumentException("no entity " + p[1]);
        if (!mc.f.b(e)) throw new IllegalStateException("not added");
    }

    static sp numbers(boolean wide, double... v) {
        sp l = new sp();
        for (double x : v) l.a(wide ? new sz(x) : new p((float) x));
        return l;
    }

    static void save(File to) throws IOException {
        int w = HiddenDisplay.width, h = HiddenDisplay.height;
        BufferedImage image = new BufferedImage(w, h, BufferedImage.TYPE_INT_RGB);
        image.setRGB(0, 0, w, h, HiddenDisplay.pixels(), 0, w);
        to.getAbsoluteFile().getParentFile().mkdirs();
        if (!javax.imageio.ImageIO.write(image, "png", to)) throw new IOException("no PNG writer");
    }

    static Field field(Class<?> c, String n) throws Exception { Field f = c.getDeclaredField(n); f.setAccessible(true); return f; }
    static Object get(Class<?> c, Object o, String n) throws Exception { return field(c, n).get(o); }
    static void set(Class<?> c, Object o, String n, Object v) throws Exception { field(c, n).set(o, v); }

    static class Game extends Minecraft {
        Game() { super(null, new Frame(), null, HiddenDisplay.width, HiddenDisplay.height, false); }
        public void a(mh crash) { throw new RuntimeException("the game crashed", crash.b); }
    }

    /** Never shown and never given a peer. The game only asks for its size. */
    static class Frame extends java.awt.Canvas {
        public int getWidth() { return HiddenDisplay.width; }
        public int getHeight() { return HiddenDisplay.height; }
        public java.awt.Graphics getGraphics() { return null; }
    }
}
