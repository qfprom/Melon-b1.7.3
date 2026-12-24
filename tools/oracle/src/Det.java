import java.util.Random;

/** Repeatable stand-ins for the JVM's unseeded randomness. See DetLoader. */
public class Det {
    private static Random seeds = new Random(1), math = new Random(2);

    public static void reset(long s) { seeds = new Random(s); math = new Random(s ^ 0x5DEECL); }
    public static long seed() { return seeds.nextLong(); }
    public static double random() { return math.nextDouble(); }

    /** Runs something that must not move the others' chances, such as particles that only one side makes. */
    public static void apart(java.util.concurrent.Callable<?> work) throws Exception {
        Random[] before = {seeds, math};
        reset(0);
        try { work.call(); } finally { seeds = before[0]; math = before[1]; }
    }
}
