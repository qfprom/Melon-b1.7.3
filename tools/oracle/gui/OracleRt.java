/** Runtime stand-in with fixed memory numbers for the F3 text. */
public class OracleRt {
    public static long max = 1 << 30, total = 1 << 29, free = 1 << 28;
    private static final OracleRt RT = new OracleRt();

    public static OracleRt getRuntime() { return RT; }
    public long maxMemory() { return max; }
    public long totalMemory() { return total; }
    public long freeMemory() { return free; }
    public int availableProcessors() { return 1; }
}
