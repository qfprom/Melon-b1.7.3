import java.lang.reflect.Field;
import java.util.List;
import java.util.Map;

// Oracle: every crafting recipe, smelting recipe and furnace fuel value registered by the jar.
public class RecipeListOracle {
    static Object get(Object o, String field) throws Exception {
        Field f = o.getClass().getDeclaredField(field);
        f.setAccessible(true);
        return f.get(o);
    }
    static String stack(iz s) { return s == null ? "null" : "[" + s.c + "," + s.a + "," + s.i() + "]"; }

    public static void main(String[] args) throws Exception {
        Class.forName("uu");
        Class.forName("gm");
        for (Object r : hk.a().b()) {
            boolean shaped = r instanceof is;
            StringBuilder b = new StringBuilder("{\"kind\":\"" + (shaped ? "shaped" : "shapeless") + "\",\"out\":" + stack(((dt) r).b()));
            Object[] parts = shaped ? (Object[]) get(r, "d") : ((List<?>) get(r, "b")).toArray();
            if (shaped) b.append(",\"w\":").append(get(r, "b")).append(",\"h\":").append(get(r, "c"));
            b.append(",\"in\":[");
            for (int i = 0; i < parts.length; i++) b.append(i == 0 ? "" : ",").append(stack((iz) parts[i]));
            System.out.println(b.append("]}"));
        }
        for (Object e : ey.a().b().entrySet()) {
            Map.Entry<?, ?> m = (Map.Entry<?, ?>) e;
            System.out.println("{\"kind\":\"smelt\",\"in\":" + m.getKey() + ",\"out\":" + stack((iz) m.getValue()) + "}");
        }
        java.lang.reflect.Method fuel = sk.class.getDeclaredMethod("a", iz.class);
        fuel.setAccessible(true);
        sk furnace = new sk();
        for (int id = 1; id < gm.c.length; id++) {
            if (gm.c[id] == null) continue;
            int ticks = (Integer) fuel.invoke(furnace, new iz(id, 1, 0));
            if (ticks != 0) System.out.println("{\"kind\":\"fuel\",\"id\":" + id + ",\"ticks\":" + ticks + "}");
        }
    }
}
