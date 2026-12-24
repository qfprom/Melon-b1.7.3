import java.io.*;
import java.lang.reflect.*;
import java.util.*;

/**
 * Oracle for chunk data. Each input line is one map chunk packet in hex. The game's own packet class and client
 * world apply it to fresh chunks around the origin. Output: a hash per chunk and array.
 */
public class RegionOracle {
    public static void main(String[] args) throws Exception {
        PrintStream out = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        Class.forName("uu");
        Field f = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        f.setAccessible(true);
        nb handler = (nb) ((sun.misc.Unsafe) f.get(null)).allocateInstance(nb.class);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            byte[] data = new byte[line.length() / 2];
            for (int i = 0; i < data.length; i++) data[i] = (byte) Integer.parseInt(line.substring(i * 2, i * 2 + 2), 16);
            ef packet = (ef) ki.a(new DataInputStream(new ByteArrayInputStream(data)), false);
            mm world = new mm(handler, 1L, 0);
            StringBuilder sb = new StringBuilder();
            for (int x = -2; x < 3; x++) for (int z = -2; z < 3; z++) world.a(x, z, true);
            world.a(packet.a, packet.b, packet.c, packet.d, packet.e, packet.f, packet.g);
            for (int x = -2; x < 3; x++) for (int z = -2; z < 3; z++) {
                lm c = world.c(x, z);
                for (byte[] a : new byte[][] {c.b, c.e.a, c.g.a, c.f.a})
                    sb.append(sb.length() > 0 ? "," : "").append(Arrays.hashCode(a));
            }
            out.println("[" + sb + "]");
        }
        out.flush();
        System.exit(0);
    }
}
