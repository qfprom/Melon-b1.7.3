/** Stand-ins for clock and memory calls. The harness patches the jar copy so Beta reads these. */
public class OracleSys {
    public static final java.io.PrintStream out = new java.io.PrintStream(java.io.OutputStream.nullOutputStream());
    public static final java.io.PrintStream err = out;
    public static long millis = 0;

    public static long currentTimeMillis() { return millis; }
    public static long nanoTime() { return millis * 1000000L; }
    public static String getProperty(String k) { return System.getProperty(k); }
    public static String getProperty(String k, String d) { return System.getProperty(k, d); }
    public static String getenv(String k) { return System.getenv(k); }
    public static void arraycopy(Object a, int i, Object b, int j, int n) { System.arraycopy(a, i, b, j, n); }
    public static void gc() { }
    public static void exit(int c) { throw new IllegalStateException("exit " + c); }
}
