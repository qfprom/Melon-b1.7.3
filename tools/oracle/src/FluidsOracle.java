import java.io.*; import java.lang.reflect.*;
public class FluidsOracle {
    public static void main(String[] args) throws Exception {
        Class<?> uu = Class.forName("uu");
        Field mF = uu.getDeclaredField("m"); mF.setAccessible(true);
        Object[] blocks = (Object[])mF.get(null);
        // tickRate() = e()
        Method tickRate = uu.getMethod("e");
        for(int id : new int[]{0,8,9,10,11}){
            Object b = blocks[id];
            if(b==null){
                System.out.println("{\"id\":"+id+",\"tickRate\":0,\"isLiquid\":false}");
                continue;
            }
            int tr = (Integer)tickRate.invoke(b);
            String cn = b.getClass().getName();
            boolean isLiquid = cn.equals("om") || cn.equals("nx") || cn.equals("rp");
            // better: check instanceof rp
            boolean liq = Class.forName("rp").isInstance(b);
            System.out.println("{\"id\":"+id+",\"tickRate\":"+tr+",\"isLiquid\":"+liq+",\"class\":\""+cn+"\"}");
        }
    }
}
