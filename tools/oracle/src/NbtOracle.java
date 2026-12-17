import java.io.*;
import java.lang.reflect.*;
import java.util.*;

// Oracle: NBT roundtrip cases. Writes a compound and outputs hex bytes.
public class NbtOracle {
    static String hex(byte[] b){ StringBuilder sb=new StringBuilder(); for(byte x:b) sb.append(String.format("%02x",x&255)); return sb.toString(); }
    public static void main(String[] args) throws Exception {
        // Build a compound tag nu
        Class<?> nu = Class.forName("nu");
        Object root = nu.getConstructor().newInstance();
        // set name? nu has name field; but as.a writes name via ij
        // use methods: a(String, int) etc.
        nu.getMethod("a", String.class, int.class).invoke(root, "intval", 42);
        nu.getMethod("a", String.class, String.class).invoke(root, "name", "hello");
        nu.getMethod("a", String.class, long.class).invoke(root, "longval", 123456789L);
        nu.getMethod("a", String.class, byte.class).invoke(root, "byteval", (byte)7);
        nu.getMethod("a", String.class, short.class).invoke(root, "shortval", (short)256);
        nu.getMethod("a", String.class, float.class).invoke(root, "floatval", 1.5f);
        nu.getMethod("a", String.class, double.class).invoke(root, "doubleval", 3.25d);
        // nested compound
        Object nested = nu.getConstructor().newInstance();
        nu.getMethod("a", String.class, int.class).invoke(nested, "x", 1);
        nu.getMethod("a", String.class, nu).invoke(root, "nested", nested);
        // write
        ByteArrayOutputStream baos = new ByteArrayOutputStream();
        DataOutputStream dos = new DataOutputStream(baos);
        Class<?> as = Class.forName("as");
        as.getMethod("a", nu, DataOutput.class).invoke(null, root, dos);
        dos.flush();
        System.out.println("{\"name\":\"root\",\"hex\":\""+hex(baos.toByteArray())+"\"}");
    }
}
