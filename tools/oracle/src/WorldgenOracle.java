import java.io.*;
import java.lang.reflect.*;
import java.util.*;

/**
 * Oracle: Beta 1.7.3 overworld generation, split by stage.
 *
 * Input, one case per line:
 *   stages SEED CX CZ
 *       One unpopulated chunk. Prints climate, shape, surface and caves output separately.
 *   world SEED DIM DRAIN FANCY CX,CZ CX,CZ ...
 *       Loads the chunks in that order through a fresh real chunk cache, so population happens
 *       exactly when the game would do it. DRAIN=1 runs the light queue dry after each load,
 *       like the "Building terrain" screen. FANCY is the graphics option. Prints every loaded chunk
 *       in its final state, then the scheduled ticks and the next long of the world's random.
 *   noise SEED X Y Z XSIZE YSIZE ZSIZE XSCALE YSCALE ZSCALE AMPLITUDE
 *       One octave of gradient noise.
 *   random SEED BOUND COUNT
 *       COUNT nextLong values, then COUNT nextInt(BOUND) values.
 * Any exception aborts the run with a nonzero exit code.
 */
public class WorldgenOracle {
    static final long WORLD_RAND_SEED = 42L;

    static Object get(Class<?> c, Object o, String name) throws Exception {
        Field f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static Method method(Class<?> c, String name, Class<?>... args) throws Exception {
        Method m = c.getDeclaredMethod(name, args);
        m.setAccessible(true);
        return m;
    }

    static String b64(byte[] b) { return Base64.getEncoder().encodeToString(b); }

    static String doubles(double[] d) {
        java.nio.ByteBuffer bb = java.nio.ByteBuffer.allocate(d.length * 8).order(java.nio.ByteOrder.LITTLE_ENDIAN);
        for (double v : d) bb.putDouble(v);
        return b64(bb.array());
    }

    /** A real world whose save handler does nothing, so no file is written. */
    static Object newWorld(long seed, int dim) throws Exception {
        final Class<?> wt = Class.forName("wt");
        Object save = Proxy.newProxyInstance(wt.getClassLoader(), new Class<?>[] {wt}, new InvocationHandler() {
            public Object invoke(Object p, Method m, Object[] a) { return null; }
        });
        Class<?> fd = Class.forName("fd");
        Object world = fd.getConstructor(wt, String.class, long.class, Class.forName("xa"))
            .newInstance(save, "w", seed, dim == 1 ? make("ay") : null);
        ((Random) get(fd, world, "r")).setSeed(WORLD_RAND_SEED);
        // The constructor loads chunks while it looks for a spawn point. Start again with an empty cache.
        ((List<?>) get(fd, world, "C")).clear();
        ((Set<?>) get(fd, world, "E")).clear();
        ((Set<?>) get(fd, world, "F")).clear();
        Class<?> cl = Class.forName("cl");
        Object gen = Class.forName(dim == 1 ? "jd" : "yf").getConstructor(fd, long.class).newInstance(world, seed);
        Object cache = Class.forName("ok").getConstructor(fd, Class.forName("bf"), cl).newInstance(world, null, gen);
        Field v = fd.getDeclaredField("v");
        v.setAccessible(true);
        v.set(world, cache);
        return world;
    }

    static Object make(String type) throws Exception { return Class.forName(type).getConstructor().newInstance(); }

    static void fancy(boolean on) throws Exception {
        method(Class.forName("bk"), "a", boolean.class).invoke(get(Class.forName("uu"), null, "L"), on);
    }

    static void stages(String[] p, Map<Long, Object> worlds) throws Exception {
        long seed = Long.parseLong(p[1]);
        int cx = Integer.parseInt(p[2]), cz = Integer.parseInt(p[3]);
        Class<?> fd = Class.forName("fd"), yf = Class.forName("yf"), xv = Class.forName("xv"), cl = Class.forName("cl");
        Object world = worlds.get(seed);
        if (world == null) worlds.put(seed, world = newWorld(seed, 0));
        Object gen = yf.getConstructor(fd, long.class).newInstance(world, seed);
        Object climate = method(fd, "a").invoke(world);
        ((Random) get(yf, gen, "j")).setSeed(cx * 341873128712L + cz * 132897987541L);
        Class<?> biomeArray = Array.newInstance(Class.forName("kd"), 0).getClass();
        Object biomes = method(xv, "a", biomeArray, int.class, int.class, int.class, int.class)
            .invoke(climate, null, cx * 16, cz * 16, 16, 16);
        double[] temps = ((double[]) get(xv, climate, "a")).clone();
        double[] hums = ((double[]) get(xv, climate, "b")).clone();
        StringBuilder names = new StringBuilder();
        for (int i = 0; i < 256; i++) names.append(i == 0 ? "" : ",").append(get(Class.forName("kd"), Array.get(biomes, i), "n"));
        byte[] blocks = new byte[32768];
        method(yf, "a", int.class, int.class, byte[].class, biomeArray, double[].class).invoke(gen, cx, cz, blocks, biomes, temps);
        String shape = b64(blocks);
        method(yf, "a", int.class, int.class, byte[].class, biomeArray).invoke(gen, cx, cz, blocks, biomes);
        String surface = b64(blocks);
        Class<?> fv = Class.forName("fv");
        method(fv, "a", cl, fd, int.class, int.class, byte[].class).invoke(get(yf, gen, "u"), gen, world, cx, cz, blocks);
        double[] snow = (double[]) method(xv, "a", double[].class, int.class, int.class, int.class, int.class)
            .invoke(climate, null, cx * 16 + 8, cz * 16 + 8, 16, 16);
        System.out.println("{\"temps\":\"" + doubles(temps) + "\",\"hums\":\"" + doubles(hums) + "\",\"biomes\":\"" + names
            + "\",\"snow_temps\":\"" + doubles(snow) + "\",\"shape\":\"" + shape + "\",\"surface\":\"" + surface
            + "\",\"caves\":\"" + b64(blocks) + "\"}");
    }

    static String tiles(Object chunk) throws Exception {
        TreeMap<String, String> out = new TreeMap<String, String>();
        Class<?> ow = Class.forName("ow"), js = Class.forName("js"), iz = Class.forName("iz"), cy = Class.forName("cy");
        for (Object te : ((Map<?, ?>) get(Class.forName("lm"), chunk, "l")).values()) {
            String key = get(ow, te, "e") + "," + get(ow, te, "f") + "," + get(ow, te, "g");
            String body;
            if (cy.isInstance(te)) {
                body = "spawner " + get(cy, te, "i");
            } else if (js.isInstance(te)) {
                body = "chest";
                Object[] items = (Object[]) get(js, te, "a");
                for (int i = 0; i < items.length; i++) if (items[i] != null)
                    body += " " + i + ":" + get(iz, items[i], "c") + "x" + get(iz, items[i], "a") + "/" + get(iz, items[i], "d");
            } else {
                body = te.getClass().getName();
            }
            out.put(key, body);
        }
        StringBuilder s = new StringBuilder();
        for (Map.Entry<String, String> e : out.entrySet())
            s.append(s.length() == 0 ? "" : ",").append("\"").append(e.getKey()).append(" ").append(e.getValue()).append("\"");
        return s.toString();
    }

    static void world(String[] p) throws Exception {
        long seed = Long.parseLong(p[1]);
        int dim = Integer.parseInt(p[2]);
        boolean drain = p[3].equals("1");
        fancy(p[4].equals("1"));
        Class<?> fd = Class.forName("fd"), lm = Class.forName("lm"), wi = Class.forName("wi");
        Object world = newWorld(seed, dim);
        Method load = fd.getMethod("c", int.class, int.class);
        Method light = fd.getMethod("j");
        for (int i = 5; i < p.length; i++) {
            String[] c = p[i].split(",");
            load.invoke(world, Integer.parseInt(c[0]), Integer.parseInt(c[1]));
            if (drain) while ((Boolean) light.invoke(world)) { }
        }
        int loaded = ((Map<?, ?>) get(Class.forName("ok"), get(fd, world, "v"), "e")).size();
        for (int i = 5; i < p.length; i++) {
            String[] c = p[i].split(",");
            int cx = Integer.parseInt(c[0]), cz = Integer.parseInt(c[1]);
            Object chunk = load.invoke(world, cx, cz);
            System.out.println("{\"cx\":" + cx + ",\"cz\":" + cz
                + ",\"populated\":" + get(lm, chunk, "n")
                + ",\"blocks\":\"" + b64((byte[]) get(lm, chunk, "b"))
                + "\",\"meta\":\"" + b64((byte[]) get(wi, get(lm, chunk, "e"), "a"))
                + "\",\"heightmap\":\"" + b64((byte[]) get(lm, chunk, "h"))
                + "\",\"sky\":\"" + b64((byte[]) get(wi, get(lm, chunk, "f"), "a"))
                + "\",\"light\":\"" + b64((byte[]) get(wi, get(lm, chunk, "g"), "a"))
                + "\",\"tiles\":[" + tiles(chunk) + "]}");
        }
        StringBuilder ticks = new StringBuilder();
        for (Object t : (Set<?>) get(fd, world, "E")) {
            Class<?> qy = Class.forName("qy");
            ticks.append(ticks.length() == 0 ? "" : ",");
            for (String f : new String[] {"a", "b", "c", "d", "e"}) ticks.append(f.equals("a") ? "" : " ").append(get(qy, t, f));
        }
        long rand = ((Random) get(fd, world, "r")).nextLong();
        System.out.println("{\"loaded\":" + loaded + ",\"rand\":\"" + rand + "\",\"ticks\":\"" + ticks + "\"}");
    }

    static void noise(String[] p) throws Exception {
        Class<?> am = Class.forName("am");
        Object n = am.getConstructor(Random.class).newInstance(new Random(Long.parseLong(p[1])));
        double[] d = new double[10];
        for (int i = 0; i < 10; i++) d[i] = Double.parseDouble(p[i + 2]);
        int xs = (int) d[3], ys = (int) d[4], zs = (int) d[5];
        double[] out = new double[xs * ys * zs];
        Class<?> f = double.class, i = int.class;
        method(am, "a", double[].class, f, f, f, i, i, i, f, f, f, f)
            .invoke(n, out, d[0], d[1], d[2], xs, ys, zs, d[6], d[7], d[8], d[9]);
        System.out.println("{\"values\":\"" + doubles(out) + "\"}");
    }

    static void random(String[] p) {
        Random r = new Random(Long.parseLong(p[1]));
        int bound = Integer.parseInt(p[2]), count = Integer.parseInt(p[3]);
        StringBuilder longs = new StringBuilder(), ints = new StringBuilder();
        for (int i = 0; i < count; i++) longs.append(i == 0 ? "" : " ").append(r.nextLong());
        for (int i = 0; i < count; i++) ints.append(i == 0 ? "" : " ").append(r.nextInt(bound));
        System.out.println("{\"longs\":\"" + longs + "\",\"ints\":\"" + ints + "\"}");
    }

    public static void main(String[] args) throws Exception {
        PrintStream out = System.out;
        Class.forName("uu");
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        Map<Long, Object> worlds = new HashMap<Long, Object>();
        for (String line; (line = in.readLine()) != null; ) {
            line = line.trim();
            if (line.isEmpty()) continue;
            String[] p = line.split("\\s+");
            if (p[0].equals("stages")) stages(p, worlds);
            else if (p[0].equals("world")) world(p);
            else if (p[0].equals("noise")) noise(p);
            else if (p[0].equals("random")) random(p);
            else throw new IllegalArgumentException("unknown case: " + line);
            out.flush();
        }
    }
}
