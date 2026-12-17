import java.io.*;
import java.lang.reflect.*;
import java.util.*;

// Oracle: Beta 1.7.3 worldgen. Input: "seed cx cz" per line.
// Generates chunk with terrain+populate (neighbors generated) and outputs blocks/meta/heightmap as base64.
public class WorldgenOracle {
    public static void main(String[] args) throws Exception {
        Class<?> uu = Class.forName("uu"); // init
        Class<?> gm = Class.forName("gm");
        Class<?> fm = Class.forName("fm");
        Class<?> fd = Class.forName("fd");
        Class<?> cl = Class.forName("cl");

        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        Map<Long, Object> worlds = new HashMap<Long, Object>();
        Map<Long, Object> providers = new HashMap<Long, Object>();
        String line;
        while ((line = br.readLine()) != null) {
            line = line.trim(); if (line.isEmpty()) continue;
            String[] p = line.split("\\s+");
            long seed = Long.parseLong(p[0]);
            int cx = Integer.parseInt(p[1]);
            int cz = Integer.parseInt(p[2]);

            Object prov = providers.get(seed);
            if (prov == null) {
                File tmp = new File(".local/wg_" + seed);
                tmp.mkdirs();
                Object save = fm.getConstructor(File.class, String.class, boolean.class).newInstance(tmp, "w", false);
                Object world = fd.getConstructor(Class.forName("wt"), String.class, long.class).newInstance(save, "w", seed);
                Field v = fd.getDeclaredField("v"); v.setAccessible(true);
                prov = v.get(world);
                worlds.put(seed, world);
                providers.put(seed, prov);
            }
            Method b = prov.getClass().getMethod("b", int.class, int.class);
            Method a = prov.getClass().getMethod("a", cl, int.class, int.class);
            // ensure neighbors exist
            for (int dx=-2; dx<=2; dx++) for (int dz=-2; dz<=2; dz++) b.invoke(prov, cx+dx, cz+dz);
            // populate target (and surrounding for better edge consistency)
            for (int dx=-1; dx<=1; dx++) for (int dz=-1; dz<=1; dz++) {
                try { a.invoke(prov, prov, cx+dx, cz+dz); } catch (Exception e) { /* ignore */ }
            }
            Object chunk = b.invoke(prov, cx, cz);
            Class<?> lm = chunk.getClass();
            byte[] blocks = (byte[]) lm.getField("b").get(chunk);
            Object metaNib = lm.getField("e").get(chunk);
            Field wa = metaNib.getClass().getDeclaredField("a"); wa.setAccessible(true);
            byte[] meta = (byte[]) wa.get(metaNib);
            byte[] hm = (byte[]) lm.getField("h").get(chunk);
            String b64b = Base64.getEncoder().encodeToString(blocks);
            String b64m = Base64.getEncoder().encodeToString(meta);
            String b64h = Base64.getEncoder().encodeToString(hm);
            System.out.println("{\"seed\":"+seed+",\"cx\":"+cx+",\"cz\":"+cz+",\"blocks\":\""+b64b+"\",\"meta\":\""+b64m+"\",\"heightmap\":\""+b64h+"\"}");
            System.out.flush();
        }
    }
}
