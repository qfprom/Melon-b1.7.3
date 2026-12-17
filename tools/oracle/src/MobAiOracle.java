import java.io.*; import java.lang.reflect.*;
public class MobAiOracle {
    public static void main(String[] args) throws Exception {
        File tmp = new File(".local/tmpworld_mobai"); tmp.mkdirs();
        Object save = Class.forName("fm").getConstructor(File.class,String.class,boolean.class).newInstance(tmp,"w",false);
        Object world = Class.forName("fd").getConstructor(Class.forName("wt"),String.class,long.class).newInstance(save,"w",1L);
        // concrete living entities
        String[] classes = {"ar","bx","cn","dl","fr","gb","gi","gz","ii","uz","wh","ww","xt","ya"};
        for(String n: classes){
            try{
                Class<?> c=Class.forName(n);
                Constructor<?> ctor = c.getConstructor(Class.forName("fd"));
                Object e = ctor.newInstance(world);
                int health = -1;
                try { Field f = Class.forName("ls").getDeclaredField("Y"); f.setAccessible(true); health = f.getInt(e); } catch(Exception ex) {}
                String sup = c.getSuperclass().getName();
                System.out.println("{\"class\":\""+n+"\",\"super\":\""+sup+"\",\"health\":"+health+"}");
            }catch(Throwable t){
                System.out.println("{\"class\":\""+n+"\",\"error\":\""+t.toString().replace("\"","'")+"\"}");
            }
        }
    }
}
