// Oracle: prints Beta 1.7.3's block table from the real jar, one JSON line per block id.
// Obfuscated names (b1.7.3 client): uu = Block, uu.m = block list, bn = id, bo = hardness,
// uu.q = light opacity per id, uu.s = light emission per id. Observes values only; no game code is copied.
import java.lang.reflect.Field;

public class BlockTableOracle {
    public static void main(String[] args) throws Exception {
        Class<?> block = Class.forName("uu");
        Object[] list = (Object[]) block.getField("m").get(null);
        int[] opacity = (int[]) block.getField("q").get(null);
        int[] light = (int[]) block.getField("s").get(null);
        Field hardness = block.getDeclaredField("bo");
        hardness.setAccessible(true);
        for (int id = 0; id < 256; id++) {
            Object b = list[id];
            if (b == null) continue;
            float h = hardness.getFloat(b);
            System.out.println("{\"id\":" + id + ",\"hardness\":" + h + ",\"opacity\":" + opacity[id] + ",\"light\":" + light[id] + "}");
        }
    }
}
