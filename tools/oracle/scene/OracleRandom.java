/** `new Random()` with a seed that is the same on every run. Beta's own classes are patched to use it. */
public class OracleRandom extends java.util.Random {
    static long state, base;

    /** Starts the row of seeds over. */
    public static void restart(long seed) { state = 8682522807148012L; base = seed; }

    static long next() { return (state *= 1181783497276652981L) ^ base; }

    public OracleRandom() { super(next()); }
    public OracleRandom(long seed) { super(seed); }
}
