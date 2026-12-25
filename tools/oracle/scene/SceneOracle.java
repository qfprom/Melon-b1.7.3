import java.io.*;
import java.lang.reflect.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.*;
import javax.imageio.ImageIO;
import net.minecraft.client.Minecraft;
import org.lwjgl.opengl.GL11;

/**
 * Runs Beta's whole world renderer without a window: sky, terrain, particles, water, weather, clouds, camera, fog.
 *
 * Input: a line "scene key=value ..." starts a scene, the lines after it act on it (tick, frame, spawn, break, hit,
 * set, move, target, view, textures). Every "frame" writes its draws to the output file, every "tick" its sounds.
 */
public class SceneOracle {
    static sun.misc.Unsafe unsafe;
    static Map<String, String> args = new HashMap<>();
    static int seed, baseX, baseZ;
    static final int REACH = 2;

    static int hash(int x, int y, int z) {
        int h = x * 73856093 ^ y * 19349663 ^ z * 83492791 ^ seed * 1000003;
        h ^= h >>> 13;
        h *= 1540483477;
        return h ^ h >>> 15;
    }

    // ---- the test world; examples/scene_probe.rs builds the same one ----

    static final int[] SURFACE = { 0x020, 0x030, 0x040, 0x0c0, 0x120, 0x121, 0x122, 0x140, 0x180, 0x2c0, 0x3c0, 0x4f0, 0x580, 0x590, 0x010, 0x020, 0x020, 0x020 };
    static final int[] PLANTS = { 0x1f1, 0x250, 0x325, 0x2c1, 0x1e0, 0x330, 0x4e0, 0x510, 0x550, 0x370, 0x1f2, 0x4c5, 0x060, 0x412, 0x351 };

    static int ground(int x, int z) { return 44 + (hash(x >> 2, 0, z >> 2) & 7); }

    /** Block and metadata, `id << 4 | meta`. */
    static int blockAt(int x, int y, int z) {
        int g = ground(x, z), h = hash(x, y, z);
        if (y == 0) return 0x070;
        if (y < g) return 0x010;
        boolean pond = (hash(x >> 3, 1, z >> 3) & 3) == 0;
        if (y == g) return SURFACE[(h >>> 1) % SURFACE.length];
        if (pond && y <= 49) return (hash(x >> 3, 2, z >> 3) & 7) == 0 ? 0x0b0 : y == 49 && (h & 15) == 0 ? 0x4f0 : 0x090;
        if (y == g + 1) return (h & 7) == 0 ? PLANTS[(h >>> 4) % PLANTS.length] : 0;
        if (y == 56) return (h & 31) == 0 ? 0x140 : 0;
        return 0;
    }

    static int top(int x, int z) {
        for (int y = 60; y > 0; y--) if (blockAt(x, y, z) != 0) return y;
        return 0;
    }

    static class Provider implements cl {
        final Map<Long, lm> made = new HashMap<>();
        fd world;
        public boolean a(int x, int z) { return Math.abs(x - baseX) <= REACH && Math.abs(z - baseZ) <= REACH; }
        public lm b(int cx, int cz) {
            return made.computeIfAbsent((long) cx << 32 | cz & 0xffffffffL, k -> make(cx, cz));
        }
        lm make(int cx, int cz) {
            if (!a(cx, cz)) return new li(world, new byte[32768], cx, cz);
            lm c = new lm(world, new byte[32768], cx, cz);
            for (int x = 0; x < 16; x++) for (int z = 0; z < 16; z++) {
                int wx = cx * 16 + x, wz = cz * 16 + z, top = top(wx, wz);
                c.h[z << 4 | x] = (byte) (top + 1);
                for (int y = 0; y < 128; y++) {
                    int b = blockAt(wx, y, wz), h = hash(wx, y + 500, wz);
                    c.b[x << 11 | z << 7 | y] = (byte) (b >> 4);
                    c.e.a(x, y, z, b & 15);
                    c.f.a(x, y, z, world.t.e ? 0 : y > top ? 15 : (h >>> 4) % 15);
                    c.g.a(x, y, z, (h >>> 9 & 3) == 0 ? h >>> 12 & 15 : 0);
                }
            }
            return c;
        }
        public lm c(int x, int z) { return b(x, z); }
        public void a(cl g, int x, int z) { }
        public boolean a(boolean b, yb p) { return true; }
        public boolean a() { return false; }
        public boolean b() { return false; }
        public String c() { return ""; }
    }

    /** Climate as a simple pattern around values the case picks. */
    static class Climate extends xv {
        double heat, wet, sky;
        Climate() { super(); }
        double heat(int x) { return Math.min(1, heat + (x >> 3 & 7) * 0.03); }
        double wet(int z) { return Math.min(1, wet + (z >> 3 & 7) * 0.03); }
        public double b(int x, int z) { return sky + (x >> 4 & 3) * 0.1; }
        public kd[] a(kd[] out, int x, int z, int w, int d) {
            a = new double[w * d];
            b = new double[w * d];
            out = new kd[w * d];
            for (int i = 0; i < w; i++) for (int j = 0; j < d; j++) {
                a[i * d + j] = heat(x + i);
                b[i * d + j] = wet(z + j);
                int dim = Integer.parseInt(args.get("dim"));
                out[i * d + j] = dim == -1 ? kd.l : dim == 1 ? kd.m : kd.a(heat(x + i), wet(z + j));
            }
            return out;
        }
    }

    // ---- plumbing ----

    static Object blank(Class<?> c) throws Exception { return unsafe.allocateInstance(c); }

    static Field field(Class<?> c, String name, Class<?> type) throws Exception {
        for (; c != null; c = c.getSuperclass())
            for (Field f : c.getDeclaredFields())
                if (f.getName().equals(name) && (type == null || f.getType() == type)) { f.setAccessible(true); return f; }
        throw new NoSuchFieldException(name);
    }

    static void set(Object o, Class<?> c, String name, Class<?> type, Object value) throws Exception {
        Field f = field(c, name, type);
        boolean fixed = Modifier.isStatic(f.getModifiers());
        unsafe.putObject(fixed ? unsafe.staticFieldBase(f) : o, fixed ? unsafe.staticFieldOffset(f) : unsafe.objectFieldOffset(f), value);
    }

    static float num(String k, float d) { return args.containsKey(k) ? Float.parseFloat(args.get(k)) : d; }
    static long whole(String k) { return Long.parseLong(args.get(k)); }
    static boolean flag(String k) { return "1".equals(args.get(k)); }
    static double[] nums(String k) { return Arrays.stream(args.get(k).split(",")).mapToDouble(Double::parseDouble).toArray(); }

    static abstract class Game extends Minecraft { Game() { super(null, null, null, 0, 0, false); } }
    static class RunnableGame extends Game { public void a(mh m) { } }

    static class Textures extends ji {
        static final List<String> names = new ArrayList<>();
        Textures() { super(null, null); }
        public int b(String name) {
            name = name.startsWith("/") ? name.substring(1) : name;
            if (!names.contains(name)) { names.add(name); GL11.textureNames.put(names.size(), name); }
            return names.indexOf(name) + 1;
        }
        public int a(java.awt.image.BufferedImage img) { return 0; }
        public void b(int id) { GL11.glBindTexture(3553, id); }
    }

    static final List<double[]> hands = new ArrayList<>();

    /** Notes where the hand and the overlays would be drawn. Hands and screen overlays have a harness of their own. */
    static class Hand extends ra {
        Hand() { super(null); }
        public void a() { }
        public void a(float partial) { hands.add(GL11.viewMatrix()); }
        public void b(float partial) { hands.add(GL11.viewMatrix()); }
    }

    /** The renderer with the crosshair target given instead of looked up. */
    static class Renderer extends px {
        vf target;
        Renderer() { super(game); }
        public void a(float partial) { game.y = target; }
    }

    static Minecraft game;
    static kv options;
    static ji textures;
    static fd world;
    static dc player;
    static n terrain;
    static Renderer camera;
    static final List<String> sounds = new ArrayList<>();
    static List<aw> animated;

    static void seedChance(long seed) throws Exception {
        Math.random();
        Class<?> holder = Class.forName("java.lang.Math$RandomNumberGeneratorHolder");
        Field f = holder.getDeclaredField("randomNumberGenerator");
        f.setAccessible(true);
        ((Random) f.get(null)).setSeed(seed);
    }

    static void scene() throws Exception {
        seed = (int) whole("seed");
        baseX = (int) num("bx", 0);
        baseZ = (int) num("bz", 0);
        int dim = Integer.parseInt(args.get("dim"));

        world = (fd) blank(fd.class);
        for (Field f : fd.class.getDeclaredFields()) {
            if (Modifier.isStatic(f.getModifiers())) continue;
            Object v = f.getType() == List.class || f.getType() == ArrayList.class ? new ArrayList<Object>()
                : f.getType() == Set.class ? new HashSet<Object>() : null;
            if (v != null) unsafe.putObject(world, unsafe.objectFieldOffset(f), v);
        }
        field(fd.class, "H", long.class).setLong(world, 16777215L); // cloud colour, an initializer blank() skips
        xa rules = xa.a(dim);
        set(world, fd.class, "t", xa.class, rules);
        set(world, fd.class, "x", ei.class, new ei((long) seed, "test"));
        set(world, fd.class, "r", Random.class, new Random(1));
        rules.a(world);
        Climate climate = new Climate();
        climate.heat = nums("climate")[0];
        climate.wet = nums("climate")[1];
        climate.sky = nums("climate")[2];
        rules.b = climate;
        Provider provider = new Provider();
        provider.world = world;
        set(world, fd.class, "v", cl.class, provider);

        options = (kv) blank(kv.class);
        set(game, Minecraft.class, "z", kv.class, options);
        options.e = (int) num("distance", 0);
        options.j = flag("fancy");
        cv.a = options.j;
        options.k = flag("smooth");
        options.f = flag("bob");
        options.A = flag("third");
        options.g = flag("ana");
        game.d = (int) nums("size")[0];
        game.e = (int) nums("size")[1];
        game.f = world;

        player = new dc(game, world, new gr("local", ""), 0);
        player.a = new uo();
        game.h = player;
        game.i = player;
        weather();
        view();

        uu.m[65].a(0, 0, 0, 1, 1, 1); // ladders keep the bounds of the last ladder asked about
        GL11.dropLists();
        GL11.reset();
        camera = new Renderer();
        camera.c = (Hand) blank(Hand.class);
        game.t = camera;
        game.g = terrain = new n(game, textures);
        seedChance(whole("chance"));
        OracleRandom.restart(whole("chance"));
        game.j = new dn(world, textures);
        terrain.a(world);
        List<Object> listeners = new ArrayList<>();
        listeners.add(Proxy.newProxyInstance(SceneOracle.class.getClassLoader(), new Class<?>[] { pm.class }, (self, m, a) -> {
            if (m.getName().equals("a") && a != null && a.length == 7 && a[0] instanceof String) m.invoke(terrain, a);
            if (m.getName().equals("a") && a != null && a.length == 6 && a[4] instanceof Float)
                sounds.add("[\"" + a[0] + "\"," + a[1] + "," + a[2] + "," + a[3] + "," + a[4] + "," + a[5] + "]");
            return null;
        }));
        set(world, fd.class, "u", List.class, listeners);
        sounds.clear();
        xw.l = xw.m = xw.n = 0;
    }

    static void weather() throws Exception {
        world.x.a((long) Double.parseDouble(args.get("time")));
        double[] w = nums("weather");
        for (int i = 0; i < 4; i++) field(fd.class, "ijkl".substring(i, i + 1), float.class).setFloat(world, (float) w[i]);
        world.n = (int) num("flash", 0);
        world.f = (int) num("dim_sky", 0);
    }

    /** Player state by obfuscated field names, which the harness picks. */
    static void view() throws Exception {
        double[] p = nums("pos");
        player.bf = 1.62f;
        player.bg = .6f;
        player.bh = 1.8f;
        player.e(p[3], p[4], p[5]);
        player.aJ = player.bl = p[0];
        player.aK = player.bm = p[1];
        player.aL = player.bn = p[2];
        if (args.containsKey("drawn")) {
            double[] from = nums("drawn");
            player.bl = from[0];
            player.bm = from[1];
            player.bn = from[2];
        }
        for (Map.Entry<String, String> e : args.entrySet()) {
            if (!e.getKey().startsWith("p.")) continue;
            String[] name = e.getKey().split("\\."); // p.class.field
            Field f = field(Class.forName(name[1]), name[2], null);
            if (f.getType() == int.class) f.setInt(player, Integer.parseInt(e.getValue()));
            else if (f.getType() == boolean.class) f.setBoolean(player, e.getValue().equals("1"));
            else f.setFloat(player, Float.parseFloat(e.getValue()));
        }
    }

    static String numbers(List<double[]> v) { return numbers(v.stream().flatMapToDouble(Arrays::stream).toArray()); }

    static String numbers(double[] v) {
        StringBuilder s = new StringBuilder("[");
        for (int i = 0; i < v.length; i++) s.append(i > 0 ? "," : "").append((float) v[i]);
        return s.append(']').toString();
    }

    static String frame(float partial, DataOutputStream out) throws Exception {
        GL11.reset();
        px.a = options.g; // the game sets it at the start of a frame, before terrain is built
        terrain.a((ls) player, 0, partial); // moves the grid along, so that new sections can be built below
        // entities are left out for as long as this counts down
        field(n.class, "I", int.class).setInt(terrain, 1 << 30);
        for (int tries = 0; tries < 5000 && !terrain.a((ls) player, false); tries++) { }
        GL11.reset();
        hands.clear();
        camera.a(partial, 0L);
        StringBuilder s = new StringBuilder("{\"clear\":[");
        for (int i = 0; i < 3; i++) s.append(i > 0 ? "," : "").append(GL11.clearColor[i]);
        s.append("],\"projection\":").append(numbers(GL11.projections));
        s.append(",\"hand\":").append(numbers(hands));
        s.append(",\"particles\":\"").append(game.j.b()).append("\",\"draws\":[");
        boolean first = true;
        for (GL11.Draw d : GL11.draws) {
            s.append(first ? "" : ",").append("[\"").append(d.state).append("\",").append(d.size).append(']');
            first = false;
            ByteBuffer b = ByteBuffer.allocate(d.size * 4).order(ByteOrder.LITTLE_ENDIAN);
            b.asFloatBuffer().put(d.vert, 0, d.size);
            out.write(b.array());
        }
        return s.append("]}").toString();
    }

    static void act(String[] w) throws Exception {
        double[] v = new double[w.length];
        for (int i = 1; i < w.length; i++) try { v[i] = Double.parseDouble(w[i]); } catch (NumberFormatException e) { }
        switch (w[0]) {
            case "spawn": terrain.a(w[1], v[2], v[3], v[4], v[5], v[6], v[7]); break;
            case "break": game.j.a((int) v[1], (int) v[2], (int) v[3], (int) v[4], (int) v[5]); break;
            case "hit": {
                int x = (int) v[1], y = (int) v[2], z = (int) v[3], id = world.a(x, y, z);
                if (id > 0) uu.m[id].a((xp) world, x, y, z);
                game.j.a(x, y, z, (int) v[4]);
                break;
            }
            case "set": {
                int x = (int) v[1], y = (int) v[2], z = (int) v[3];
                lm c = world.c(x >> 4, z >> 4);
                c.b[(x & 15) << 11 | (z & 15) << 7 | y] = (byte) v[4];
                c.e.a(x & 15, y, z & 15, (int) v[5]);
                terrain.a(x, y, z);
                break;
            }
            case "anaglyph": options.g = v[1] == 1; break;
            case "target": {
                if (w.length == 1) { camera.target = null; break; }
                camera.target = new vf((int) v[1], (int) v[2], (int) v[3], 1, bt.b(v[1], v[2], v[3]));
                terrain.i = (float) v[4];
                break;
            }
            default: throw new IllegalArgumentException(w[0]);
        }
    }

    /** What reaches the GPU of a picture file, and of the same pixels sent the way maps are. */
    static String upload(String name) throws Exception {
        java.awt.image.BufferedImage img = ImageIO.read(Minecraft.class.getResource("/" + name));
        ji real = new ji(null, options);
        real.a(img, 1);
        long file = Arrays.hashCode(GL11.sent);
        int w = img.getWidth(), h = img.getHeight();
        real.a(img.getRGB(0, 0, w, h, null, 0, w), w, h, 1);
        return "{\"upload\":[" + GL11.sent.length + "," + file + "," + Arrays.hashCode(GL11.sent) + "]}";
    }

    static void startTextures() throws Exception {
        seedChance(whole("chance"));
        animated = Arrays.asList(new cg(), new vs(), new hs(), new av(game), new ku(game), new oh(), (aw) Class.forName("if").getConstructor().newInstance(),
            new sd(0), new sd(1));
    }

    static String tickTextures() {
        StringBuilder s = new StringBuilder("{\"textures\":[");
        for (aw a : animated) {
            a.c = options.g;
            a.a();
            StringBuilder hex = new StringBuilder();
            for (byte b : a.a) hex.append(String.format("%02x", b & 255));
            s.append(a == animated.get(0) ? "" : ",").append("[").append(a.f).append(',').append(a.b).append(',').append(a.e).append(",\"").append(hex).append("\"]");
        }
        return s.append("]}").toString();
    }

    public static void main(String[] argv) throws Exception {
        PrintStream out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16));
        System.setOut(System.err);
        Field u = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        u.setAccessible(true);
        unsafe = (sun.misc.Unsafe) u.get(null);
        game = (Minecraft) blank(RunnableGame.class);
        set(null, Minecraft.class, "a", Minecraft.class, game);
        set(game, Minecraft.class, "S", cx.class, blank(cx.class));
        textures = (ji) blank(Textures.class);
        game.p = textures;
        for (String[] map : new String[][] { { "/misc/grasscolor.png", "grass" }, { "/misc/foliagecolor.png", "" } }) {
            int[] px = new int[65536];
            ImageIO.read(Minecraft.class.getResource(map[0])).getRGB(0, 0, 256, 256, px, 0, 256);
            if (map[1].isEmpty()) jh.a(px); else ia.a(px);
        }
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        try (FileOutputStream file = new FileOutputStream(argv[0]); DataOutputStream draws = new DataOutputStream(new BufferedOutputStream(file, 1 << 20))) {
            for (String line; (line = in.readLine()) != null;) {
                String[] w = line.trim().split(" ");
                boolean fresh = w[0].equals("scene");
                if (fresh) args.clear();
                for (String s : w) if (s.indexOf('=') > 0) args.put(s.substring(0, s.indexOf('=')), s.substring(s.indexOf('=') + 1));
                switch (w[0]) {
                    case "": break;
                    case "scene": scene(); break;
                    case "view": view(); weather(); break;
                    case "tick":
                        camera.a();
                        game.j.a();
                        terrain.d();
                        out.println("{\"sounds\":[" + String.join(",", sounds) + "]}");
                        sounds.clear();
                        break;
                    case "frame": out.println(frame(num("partial", 1), draws)); break;
                    case "textures": startTextures(); break;
                    case "upload": out.println(upload(w[1])); break;
                    case "texture": out.println(tickTextures()); break;
                    default: act(w);
                }
            }
            draws.write("done".getBytes()); // tells the reader that the file is whole
            draws.flush();
            file.getFD().sync();
        }
        out.flush();
    }
}
