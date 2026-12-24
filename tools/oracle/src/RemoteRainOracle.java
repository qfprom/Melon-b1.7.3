import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.lang.reflect.Field;

// Oracle: lines "seed dimension x z", answered with whether rain falls there in Beta's world of a joined client.
public class RemoteRainOracle {
    public static void main(String[] args) throws Exception {
        Class.forName("uu");
        Field f = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        f.setAccessible(true);
        nb handler = (nb) ((sun.misc.Unsafe) f.get(null)).allocateInstance(nb.class);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        mm world = null;
        String known = "";
        for (String line; (line = in.readLine()) != null; ) {
            String[] p = line.split(" ");
            if (!known.equals(p[0] + p[1])) {
                world = new mm(handler, Long.parseLong(p[0]), Integer.parseInt(p[1]));
                known = p[0] + p[1];
                for (String name : new String[] {"i", "j"}) {
                    Field rain = fd.class.getDeclaredField(name);
                    rain.setAccessible(true);
                    rain.setFloat(world, 1);
                }
            }
            int x = Integer.parseInt(p[2]), z = Integer.parseInt(p[3]);
            world.a(x >> 4, z >> 4, true);
            System.out.println("[" + world.t(x, 70, z) + "]");
        }
        System.exit(0);
    }
}
