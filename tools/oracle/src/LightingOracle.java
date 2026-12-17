import java.io.*; import java.lang.reflect.*;
public class LightingOracle {
    public static void main(String[] args) throws Exception {
        Class<?> uu = Class.forName("uu");
        Field mF = uu.getDeclaredField("m"); mF.setAccessible(true);
        Object[] blocks = (Object[])mF.get(null);
        Field lightValue = uu.getDeclaredField("s"); lightValue.setAccessible(true);
        Field lightOpacity = uu.getDeclaredField("q"); lightOpacity.setAccessible(true);
        int[] lv = (int[]) lightValue.get(null);
        int[] lo = (int[]) lightOpacity.get(null);
        for(int id=0; id<=96; id++){
            int em = (id < lv.length) ? lv[id] : 0;
            int op = (id < lo.length) ? lo[id] : 0;
            System.out.println("{\"id\":"+id+",\"emission\":"+em+",\"opacity\":"+op+"}");
        }
    }
}
