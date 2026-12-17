import java.io.*;
import java.lang.reflect.*;
import java.util.*;

class DummyDw extends dw {
    public boolean b(gs p) { return false; }
    public void a(lw l) { }
}

// Oracle: Beta 1.7.3 crafting matcher. Input lines: "w h v0 v1 ..." (-1 = empty).
// Output JSON lines: {"w":..,"h":..,"grid":[...],"out":null} or out={"id":..,"count":..,"damage":..}
public class RecipesOracle {
    public static void main(String[] args) throws Exception {
        Class.forName("uu"); // init blocks
        Class.forName("gm"); // init items
        Class<?> hk = Class.forName("hk");
        Object mgr = hk.getMethod("a").invoke(null);
        Method match = hk.getMethod("a", Class.forName("mq"));
        Class<?> mq = Class.forName("mq");
        Constructor<?> mqCtor = mq.getConstructor(Class.forName("dw"), int.class, int.class);
        Class<?> iz = Class.forName("iz");
        Constructor<?> izCtor = iz.getConstructor(int.class, int.class, int.class);
        Method set = mq.getMethod("a", int.class, iz);
        Field ida = iz.getDeclaredField("c"); ida.setAccessible(true); // itemID
        Field counta = iz.getDeclaredField("a"); counta.setAccessible(true); // stackSize
        Field dama = iz.getDeclaredField("d"); dama.setAccessible(true); // itemDamage

        Object dummy = new DummyDw();

        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = br.readLine()) != null) {
            line = line.trim();
            if (line.isEmpty()) continue;
            String[] parts = line.split("\\s+");
            int w = Integer.parseInt(parts[0]);
            int h = Integer.parseInt(parts[1]);
            Object inv = mqCtor.newInstance(dummy, w, h);
            StringBuilder grid = new StringBuilder("[");
            for (int i = 0; i < w*h; i++) {
                int v = Integer.parseInt(parts[2+i]);
                if (i>0) grid.append(',');
                if (v < 0) { grid.append("null"); }
                else {
                    grid.append(v);
                    Object stack = izCtor.newInstance(v, 1, 0);
                    set.invoke(inv, i, stack);
                }
            }
            grid.append("]");
            Object out = match.invoke(mgr, inv);
            if (out == null) {
                System.out.println("{\"w\":"+w+",\"h\":"+h+",\"grid\":"+grid+",\"out\":null}");
            } else {
                int oid = ida.getInt(out);
                int oc = counta.getInt(out);
                int od = dama.getInt(out);
                System.out.println("{\"w\":"+w+",\"h\":"+h+",\"grid\":"+grid+",\"out\":{\"id\":"+oid+",\"count\":"+oc+",\"damage\":"+od+"}}");
            }
        }
    }
}
