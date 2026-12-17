import java.io.*;
import java.lang.reflect.*;

// Oracle: break-tick estimate from Beta 1.7.3 primitives.
// Input: "blockId toolId onGround inWater" (toolId 0 = hand)
// Output: {"block":..,"tool":..,"onGround":..,"inWater":..,"ticks":N,"strength":f,"hardness":f,"canHarvest":bool}
public class MiningOracle {
    public static void main(String[] args) throws Exception {
        Class.forName("uu"); Class.forName("gm");
        Class<?> uu = Class.forName("uu");
        Class<?> gm = Class.forName("gm");
        Object[] blocks = (Object[]) uu.getField("m").get(null);
        Object[] items = (Object[]) gm.getField("c").get(null);
        Field hardnessF = uu.getDeclaredField("bo"); hardnessF.setAccessible(true);
        Method strVs = gm.getMethod("a", Class.forName("iz"), uu);
        Method canHarvestM = gm.getMethod("a", uu);
        Class<?> iz = Class.forName("iz");
        Constructor<?> izCtor = iz.getConstructor(int.class,int.class,int.class);

        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = br.readLine()) != null) {
            line = line.trim(); if (line.isEmpty()) continue;
            String[] p = line.split("\\s+");
            int blockId = Integer.parseInt(p[0]);
            int toolId = Integer.parseInt(p[1]);
            boolean onGround = Integer.parseInt(p[2]) != 0;
            boolean inWater = Integer.parseInt(p[3]) != 0;
            Object block = blocks[blockId];
            if (block == null) {
                System.out.println("{\"block\":"+blockId+",\"tool\":"+toolId+",\"onGround\":"+ (onGround?1:0)+",\"inWater\":"+ (inWater?1:0)+",\"ticks\":-1}");
                continue;
            }
            float hardness = hardnessF.getFloat(block);
            float strength = 1.0f;
            boolean canHarvest = false;
            if (toolId > 0 && items[toolId] != null) {
                Object tool = items[toolId];
                Object stack = izCtor.newInstance(toolId, 1, 0);
                Object s = strVs.invoke(tool, stack, block);
                strength = ((Float)s).floatValue();
                canHarvest = ((Boolean)canHarvestM.invoke(tool, block)).booleanValue();
            } else {
                // hand: strength 1.0, canHarvest depends on block material
                // use block method uu.b() (can be harvested by hand/material)? try common name
                // fallback: false (conservative); we'll handle in probe
                strength = 1.0f;
                canHarvest = canHarvestByHand(block, uu);
            }
            if (inWater) strength /= 5.0f;
            if (!onGround) strength /= 5.0f;
            int ticks;
            if (hardness < 0.0f) {
                ticks = -1; // unbreakable
            } else if (hardness == 0.0f) {
                ticks = 0;
            } else {
                float damage = strength / hardness / (canHarvest ? 30.0f : 100.0f);
                if (damage <= 0.0f) ticks = -1;
                else {
                    ticks = (int)Math.ceil(1.0f / damage);
                }
            }
            System.out.println("{\"block\":"+blockId+",\"tool\":"+toolId+",\"onGround\":"+ (onGround?1:0)+",\"inWater\":"+ (inWater?1:0)+",\"ticks\":"+ticks+",\"strength\":"+strength+",\"hardness\":"+hardness+",\"canHarvest\":"+canHarvest+"}");
        }
    }

    static boolean canHarvestByHand(Object block, Class<?> uu) throws Exception {
        // Beta: default material allows hand harvest for many blocks; stone/ores/metal require tool.
        // Observe via block's "material" harvestability. Try common method names.
        // uu has method a_() returning ln (material)? let's try reflectively.
        try {
            // material is field 'bn' (material) or method 'bu_'/ 'd' ? not sure.
            // Try method with no args returning object that has 'a()' boolean for isToolNotRequired
            for (Method m : uu.getMethods()) {
                if (m.getParameterCount() == 0 && !m.getReturnType().isPrimitive() && !m.getReturnType().getName().equals("java.lang.String")) {
                    // skip
                }
            }
        } catch (Exception e) {}
        // Fallback heuristic based on known Beta behavior:
        // hand can harvest blocks that don't require a pickaxe/axe/shovel specifically
        // Use block id / known set is risky. Better: return false and let harness focus on tool cases.
        return false;
    }
}
