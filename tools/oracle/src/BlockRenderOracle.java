import java.io.*;
import java.lang.reflect.*;
import net.minecraft.client.Minecraft;

/**
 * Runs the real block renderer on small test worlds and prints the vertices it hands to the tessellator.
 * Input lines: fancy smooth nether dimming mode arg x y z cells. Cells cover 7x7x7 blocks around the block
 * (x fastest, then z, then y), five hex digits each: id (2), metadata, skylight, block light.
 */
public class BlockRenderOracle {
    static sun.misc.Unsafe unsafe;

    static Object blank(Class<?> c) throws Exception { return unsafe.allocateInstance(c); }

    static Field open(Class<?> c, String name, Class<?> type) throws Exception {
        for (Field f : c.getDeclaredFields())
            if (f.getName().equals(name) && f.getType() == type) { f.setAccessible(true); return f; }
        throw new NoSuchFieldException(name);
    }

    static void set(Object o, Class<?> c, String name, Class<?> type, Object value) throws Exception {
        Field f = open(c, name, type);
        boolean fixed = Modifier.isStatic(f.getModifiers());
        unsafe.putObject(fixed ? unsafe.staticFieldBase(f) : o,
            fixed ? unsafe.staticFieldOffset(f) : unsafe.objectFieldOffset(f), value);
    }

    static abstract class Game extends Minecraft { Game() { super(null, null, null, 0, 0, false); } }
    static class RunnableGame extends Game { public void a(mh m) {} }

    /** Climate with a simple pattern instead of noise. */
    static class Climate extends xv {
        Climate() { super(); }
        public kd[] a(int x, int z, int w, int d) {
            a = new double[w * d];
            b = new double[w * d];
            for (int i = 0; i < w; i++) for (int j = 0; j < d; j++) {
                a[i * d + j] = (((x + i) * 7 + (z + j) * 13) & 15) / 15.0;
                b[i * d + j] = (((x + i) * 5 + (z + j) * 3) & 15) / 15.0;
            }
            return null;
        }
    }

    static float[] table(int dimension) throws Exception {
        xa dim = xa.a(dimension);
        Method m = null;
        for (Class<?> c = dim.getClass(); m == null; c = c.getSuperclass())
            try { m = c.getDeclaredMethod("e"); } catch (NoSuchMethodException e) { }
        m.setAccessible(true);
        m.invoke(dim);
        return dim.f;
    }

    public static void main(String[] args) throws Exception {
        PrintStream out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16));
        System.setOut(System.err);
        Field u = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        u.setAccessible(true);
        unsafe = (sun.misc.Unsafe) u.get(null);

        Minecraft game = (Minecraft) blank(RunnableGame.class);
        kv settings = (kv) blank(kv.class);
        set(game, Minecraft.class, "z", kv.class, settings);
        set(null, Minecraft.class, "a", Minecraft.class, game);

        int[] grass = new int[65536], leaves = new int[65536];
        for (int i = 0; i < 65536; i++) {
            grass[i] = (i * 40503 + 12345) & 0xffffff;
            leaves[i] = (i * 30011 + 54321) & 0xffffff;
        }
        ia.a(grass);
        jh.a(leaves);

        nw tess = nw.a;
        open(nw.class, "b", boolean.class).set(null, false); // quads, not triangles
        int[] raw = (int[]) open(nw.class, "g", int[].class).get(tess);
        Field count = open(nw.class, "h", int.class), busy = open(nw.class, "w", boolean.class);
        Method reset = nw.class.getDeclaredMethod("d");
        reset.setAccessible(true);
        float[][] tables = { table(0), table(-1) };

        fd world = (fd) blank(fd.class);
        xa dim = xa.a(0);
        set(world, fd.class, "t", xa.class, dim);
        dim.b = new Climate();

        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null;) {
            if (line.isEmpty()) continue;
            String[] p = line.split(" ");
            settings.j = p[0].equals("1");
            settings.k = (Integer.parseInt(p[1]) & 1) != 0;
            px.a = settings.g = (Integer.parseInt(p[1]) & 2) != 0;
            uu.L.a(settings.j);
            // The game copies this once a frame: a second, tinted layer on the sides of grass.
            cv.a = settings.j;
            dim.f = tables[Integer.parseInt(p[2])];
            world.f = Integer.parseInt(p[3]);
            int mode = Integer.parseInt(p[4]), arg = Integer.parseInt(p[5]);
            int x = Integer.parseInt(p[6]), y = Integer.parseInt(p[7]), z = Integer.parseInt(p[8]);
            ew view = (ew) blank(ew.class);
            int cx = (x - 3) >> 4, cz = (z - 3) >> 4;
            lm[][] chunks = new lm[2][2];
            for (int i = 0; i < 4; i++) chunks[i & 1][i >> 1] = new lm(world, new byte[32768], cx + (i & 1), cz + (i >> 1));
            open(ew.class, "a", int.class).setInt(view, cx);
            open(ew.class, "b", int.class).setInt(view, cz);
            set(view, ew.class, "c", lm[][].class, chunks);
            set(view, ew.class, "d", fd.class, world);
            int at = 0;
            for (int by = y - 3; by <= y + 3; by++) for (int bz = z - 3; bz <= z + 3; bz++) for (int bx = x - 3; bx <= x + 3; bx++, at += 5) {
                if (by < 0 || by > 127) continue;
                int v = Integer.parseInt(p[9].substring(at, at + 5), 16);
                lm c = chunks[(bx >> 4) - cx][(bz >> 4) - cz];
                c.b[(bx & 15) << 11 | (bz & 15) << 7 | by] = (byte) (v >> 12);
                c.e.a(bx & 15, by, bz & 15, v >> 8 & 15);
                c.f.a(bx & 15, by, bz & 15, v >> 4 & 15);
                c.g.a(bx & 15, by, bz & 15, v & 15);
            }
            uu block = uu.m[view.a(x, y, z)];
            cv r = new cv(view);
            StringBuilder s = new StringBuilder("[");
            try {
                tess.b();
                tess.b((double) -x, (double) -y, (double) -z);
                switch (mode) {
                    case 0: r.b(block, x, y, z); break;
                    case 1: r.a(block, x, y, z, arg); break;
                    case 2: r.d(block, x, y, z); break;
                    case 3: r.a(block, x, y, z, arg == 1); break;
                    case 4: r.a(block, x, y, z); break;
                }
                int n = count.getInt(tess);
                for (int i = 0; i < n; i++) {
                    if (i > 0) s.append(',');
                    s.append('[');
                    for (int k = 0; k < 5; k++) s.append(Float.intBitsToFloat(raw[i * 8 + k])).append(',');
                    s.append(raw[i * 8 + 5] & 0xffffffffL).append(']');
                }
            } catch (RuntimeException e) {
                s.setLength(1);
                s.append('"').append(e.toString().replace('"', '\'')).append('"');
            }
            tess.b(0.0, 0.0, 0.0);
            busy.setBoolean(tess, false);
            reset.invoke(tess);
            out.println(s.append("]"));
        }
        out.flush();
    }
}
