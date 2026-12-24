/** Key codes and names of the real LWJGL. Run without the stub folder on the class path. */
public class KeyNamesOracle {
    public static void main(String[] args) throws Exception {
        java.lang.reflect.Method name = Class.forName("org.lwjgl.input.Keyboard").getMethod("getKeyName", int.class);
        for (int code = 0; code < 256; code++) {
            Object n = name.invoke(null, code);
            if (n != null) System.out.println("{\"code\":" + code + ",\"name\":\"" + n + "\"}");
        }
    }
}
