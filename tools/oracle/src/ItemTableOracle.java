// Oracle: Beta 1.7.3 item table (max stack, max damage) from the real jar.
// Observes values only. uu must init before gm.
import java.lang.reflect.Field;
public class ItemTableOracle {
    public static void main(String[] args) throws Exception {
        Class.forName("uu"); // init blocks/stats so gm static init is safe
        Class<?> gm = Class.forName("gm");
        Object[] items = (Object[]) gm.getField("c").get(null);
        Field bf = gm.getDeclaredField("bf"); bf.setAccessible(true);
        Field bg = gm.getDeclaredField("bg"); bg.setAccessible(true);
        Field a = gm.getDeclaredField("a"); a.setAccessible(true);
        for (int id = 0; id < items.length; id++) {
            Object it = items[id];
            if (it == null) continue;
            int maxStack = bg.getInt(it);
            int maxDamage = a.getInt(it);
            System.out.println("{\"id\":" + id + ",\"maxStack\":" + maxStack + ",\"maxDamage\":" + maxDamage + "}");
        }
    }
}
