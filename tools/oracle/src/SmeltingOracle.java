import java.lang.reflect.*;
import java.util.*;

// Oracle: Beta 1.7.3 smelting recipes. Prints JSON lines {in:id,out:{id,count,damage}} for each recipe.
public class SmeltingOracle {
    public static void main(String[] args) throws Exception {
        Class.forName("uu"); Class.forName("gm");
        Class<?> ey = Class.forName("ey");
        Object mgr = ey.getMethod("a").invoke(null);
        Map map = (Map) ey.getMethod("b").invoke(mgr);
        Class<?> iz = Class.forName("iz");
        Field ida = iz.getDeclaredField("c"); ida.setAccessible(true);
        Field counta = iz.getDeclaredField("a"); counta.setAccessible(true);
        Field dama = iz.getDeclaredField("d"); dama.setAccessible(true);
        // sort by input id for stable output
        List<Integer> keys = new ArrayList<Integer>();
        for (Object k : map.keySet()) keys.add(((Integer)k).intValue());
        Collections.sort(keys);
        for (int inId : keys) {
            Object out = map.get(Integer.valueOf(inId));
            int oid = ida.getInt(out);
            int oc = counta.getInt(out);
            int od = dama.getInt(out);
            System.out.println("{\"in\":"+inId+",\"out\":{\"id\":"+oid+",\"count\":"+oc+",\"damage\":"+od+"}}");
        }
    }
}
