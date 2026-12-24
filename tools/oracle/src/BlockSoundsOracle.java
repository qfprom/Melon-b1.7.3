import java.lang.reflect.Field;

/** Prints the sound set of every Beta block: break sound, step sound, volume, pitch. */
public class BlockSoundsOracle {
    public static void main(String[] args) throws Exception {
        Field soundOf = uu.class.getDeclaredField("by");
        soundOf.setAccessible(true);
        for (int id = 1; id < 256; id++) {
            uu block = uu.m[id];
            if (block == null) continue;
            ct set = (ct) soundOf.get(block);
            System.out.println("{\"id\":" + id + ",\"break\":\"" + set.a() + "\",\"step\":\"" + set.d()
                + "\",\"volume\":" + set.b() + ",\"pitch\":" + set.c() + "}");
        }
        System.out.flush();
        System.exit(0);
    }
}
