import java.util.Random;

/**
 * Clock and randomness for a captured run of the real client. Nothing here depends on the machine.
 *
 * Our client keeps three separate rows of random numbers where the game uses `Math.random` and `new Random()`
 * for everything: the world and its entities, particles, and animated textures. The game's draws are sorted
 * into the same three, so both sides see equal numbers however often the others draw.
 */
public class CaptureRt {
    /** 2026-07-15 12:00:00 UTC. The title screen has no special splash on that day. */
    public static final long START = 1784116800000L;
    private static final long PARTICLE_STEP = 1181783497276652981L, PARTICLE_START = 8682522807148012L;

    public static long ticks;
    private static Random seeds = new Random(1), math = new Random(1), textures = new Random(1), particles = new Random(1);
    private static long particleState = PARTICLE_START, particleBase = 1;

    /** Fifty milliseconds pass in a tick, and none between ticks. */
    public static long millis() { return START + ticks * 50; }
    public static long nanos() { return ticks * 50_000_000L; }

    /** The same start as `melon_core::entity::unseeded::reset`. */
    public static void resetWorld(long s) { seeds = new Random(s); math = new Random(s ^ 0x5DEECL); }
    /** The same start as our `Animated::new` and `Particles::new`. */
    public static void resetScene(long s) {
        textures = new Random(s);
        resetParticles(s);
    }
    public static void resetParticles(long s) {
        particles = new Random(s);
        particleState = PARTICLE_START;
        particleBase = s;
    }

    public static long seed() { return seeds.nextLong(); }
    public static long particleSeed() { return (particleState *= PARTICLE_STEP) ^ particleBase; }
    /** For `Entity`, whose constructor particles share. */
    public static long entitySeed(Object entity) { return entity instanceof xw ? particleSeed() : seed(); }

    public static double random() { return math.nextDouble(); }
    public static double textureRandom() { return textures.nextDouble(); }
    public static double particleRandom() { return particles.nextDouble(); }

    /** The debug screen shows the memory of the JVM, which our client has not got. */
    public static long maxMemory() { return 1; }
    public static long noMemory() { return 0; }
}
