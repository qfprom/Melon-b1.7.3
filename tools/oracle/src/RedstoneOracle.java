import java.io.*; import java.lang.reflect.*;
public class RedstoneOracle {
    public static void main(String[] args) throws Exception {
        Class<?> uu = Class.forName("uu");
        Field mF = uu.getDeclaredField("m"); mF.setAccessible(true);
        Object[] blocks = (Object[])mF.get(null);
        // redstone-related block IDs
        int[] ids = {55,69,70,71,72,75,76,77,93,94};
        for(int id: ids){
            Object b = blocks[id];
            String cn = b==null?"null":b.getClass().getName();
            System.out.println("{\"id\":"+id+",\"class\":\""+cn+"\"}");
        }
    }
}
