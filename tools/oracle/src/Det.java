import java.util.Random;

/** Repeatable stand-ins for the JVM's unseeded randomness. See DetLoader. */
public class Det {
    private static Random seeds = new Random(1), math = new Random(2);

    public static void reset(long s) { seeds = new Random(s); math = new Random(s ^ 0x5DEECL); }
    public static long seed() { return seeds.nextLong(); }
    public static double random() { return math.nextDouble(); }
}
