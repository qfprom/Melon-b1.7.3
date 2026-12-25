import java.lang.classfile.*;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.reflect.*;
import java.util.*;
import net.minecraft.client.Minecraft;

/**
 * What happened in the real game, for tools/live_goals.py: a game that is equal proves nothing if nothing happened in it.
 *
 * Compares the game just before a tick, when the changes of the script are already made, with the game after it, and prints
 * `  did <count> <fact>`. Only reads, and never a chunk that is not there, so the game goes on as without it.
 */
public class Facts {
    /** Blocks this far around the player are watched. */
    static final int SIDE = 9, DOWN = 6, UP = 8;

    static final TreeMap<String, Integer> did = new TreeMap<>();

    static void add(String fact) { add(fact, 1); }
    static void add(String fact, int n) { did.merge(fact, n, Integer::sum); }

    /** Print and forget what happened since the last call. */
    static void tell(java.io.PrintStream out) { did.forEach((fact, n) -> out.println("  did " + n + " " + fact)); did.clear(); }

    record Thing(String name, int health, boolean burning, String marks) { }

    static fd world;
    static dc player;
    static int health, x, y, z;
    static boolean asleep, burning, wet;
    static sn ridden;
    static String screen;
    static Map<Object, Thing> things;
    static Map<String, Integer> owned;
    static Map<String, String> tiles;
    static int[] blocks;
    static final Set<Object> bolts = Collections.newSetFromMap(new IdentityHashMap<>());

    static void before(Minecraft mc) throws Exception {
        world = mc.f; player = mc.h;
        x = in.b(player.aM); y = in.b(player.aN); z = in.b(player.aO);
        health = player.Y; asleep = player.N(); burning = player.bv > 0; wet = player.ag(); ridden = player.aH;
        screen = screen(mc);
        things = things(world); owned = owned(player); tiles = tiles(world); blocks = blocks(world);
        bolts.clear(); bolts.addAll(world.e);
    }

    static void after(Minecraft mc) throws Exception {
        if (!screen(mc).equals(screen)) add("screen " + screen(mc));
        if (mc.f == null) return;
        dc p = mc.h;
        if (p != player) add("new-player");
        if (mc.f != world) { add("world " + mc.f.t.g); return; }
        if (p.Y < health) add("hurt Player", health - p.Y);
        if (p.Y > health && p == player) add("healed Player", p.Y - health);
        if (p != player) return;
        if (p.N() != asleep) add(asleep ? "woke" : "slept");
        if (p.P() == 100) add("slept-long");
        if (p.bv > 0 && !burning) add("caught-fire");
        if (p.ag() && !wet) add("into-water");
        if (p.aH != ridden) add(p.aH == null ? "got-off" : "got-on " + jc.b(p.aH));
        for (Object b : mc.f.e) if (!bolts.contains(b)) add("bolt");

        Map<Object, Thing> now = things(mc.f);
        now.forEach((e, t) -> {
            Thing old = things.get(e);
            if (old == null) { add("came " + t.name); return; }
            if (t.health < old.health) add("hurt " + t.name, old.health - t.health);
            if (t.health <= 0 && old.health > 0) add("died " + t.name);
            if (t.burning && !old.burning) add("caught-fire " + t.name);
            if (!t.marks.equals(old.marks)) add("changed " + t.name + " " + old.marks + ">" + t.marks);
        });
        things.forEach((e, t) -> { if (!now.containsKey(e)) add("went " + t.name); });

        Map<String, Integer> have = owned(p);
        for (String k : union(owned, have)) {
            int n = have.getOrDefault(k, 0) - owned.getOrDefault(k, 0);
            if (n != 0) add((n > 0 ? "got " : "lost ") + k, Math.abs(n));
        }
        Map<String, String> stores = tiles(mc.f);
        for (String k : union(tiles, stores)) {
            String a = tiles.get(k), b = stores.get(k);
            if (!Objects.equals(a, b)) add(b == null ? "tile-gone " + a : "tile " + b);
        }
        int[] land = blocks(mc.f);
        for (int n = 0; n < land.length; n++) if (land[n] != blocks[n] && land[n] >= 0 && blocks[n] >= 0) {
            int a = blocks[n] >> 4, b = land[n] >> 4;
            add(a == b ? "turned " + a + ":" + (blocks[n] & 15) + ">" + (land[n] & 15) : "block " + a + ">" + b);
        }
    }

    static Set<String> union(Map<String, ?> a, Map<String, ?> b) { Set<String> all = new TreeSet<>(a.keySet()); all.addAll(b.keySet()); return all; }

    static String screen(Minecraft mc) {
        da s = mc.r;
        return s == null ? "none" : s instanceof ue ? "Inventory" : s instanceof oo ? "Workbench" : s instanceof ov ? "Furnace" : s instanceof hp ? "Chest"
            : s instanceof gq ? "Dispenser" : s instanceof ch ? "GameOver" : s instanceof yc ? "Sign" : s instanceof oz ? "Pause" : s.getClass().getName();
    }

    static Map<Object, Thing> things(fd w) throws Exception {
        Map<Object, Thing> all = new IdentityHashMap<>();
        for (Object o : w.b) {
            sn e = (sn) o;
            if (e instanceof gs) continue;
            String marks = "";
            if (e instanceof wh || e instanceof dl || e instanceof gi) marks += e.ad().a(16);
            if (e instanceof gi d) marks += "," + d.A();
            if (e instanceof sl) marks += (Boolean) GameOracle.get(sl.class, e, "i") ? "stuck" : "";
            if (e instanceof yl c) marks += c.e > 0 ? "driven" : "";
            all.put(e, new Thing(e instanceof hl i ? "Item " + i.a.c : jc.b(e), e instanceof ls l ? l.Y : 0, e.bv > 0, marks));
        }
        return all;
    }

    /** What the player has on him and in the window for making things, by number and damage. */
    static Map<String, Integer> owned(dc p) {
        Map<String, Integer> all = new HashMap<>();
        List<iz> stacks = new ArrayList<>(Arrays.asList(p.c.a));
        stacks.addAll(Arrays.asList(p.c.b));
        stacks.add(p.c.i());
        for (iz t : stacks) if (t != null) all.merge(t.c + ":" + t.i(), t.a, Integer::sum);
        return all;
    }

    /** What stands in blocks and can change: text, contents, fire, records and notes. */
    static Map<String, String> tiles(fd w) throws Exception {
        Map<String, String> all = new HashMap<>();
        for (Object o : w.c) {
            ow t = (ow) o;
            if (t instanceof uk || w.b(t.e, t.f, t.g) != t) continue; // Not the blank twin that a furnace leaves behind.
            StringBuilder s = new StringBuilder();
            if (t instanceof sk f) s.append("Furnace ").append(f.a > 0 ? "burning" : "cold").append(" makes ").append(GameOracle.stack(f.f_(2)));
            else if (t instanceof lw c) { int n = 0; for (int k = 0; k < c.a(); k++) if (c.f_(k) != null) n += c.f_(k).a; s.append(t.getClass() == js.class ? "Chest " : "Dispenser ").append(n); }
            else if (t instanceof cy m) s.append("Spawner ").append(m.a > 20 ? "waits" : "soon");
            else if (t instanceof yk n) s.append("Sign ").append(String.join("|", n.a));
            else if (t instanceof eg j) s.append("Jukebox ").append(j.a);
            else if (t instanceof tn n) s.append("Note ").append(n.a);
            else s.append(t.getClass().getName());
            all.put(t.e + " " + t.f + " " + t.g, s.toString());
        }
        return all;
    }

    /** Number and metadata of each block around where the player was before the tick, or -1 where there is no land. */
    static int[] blocks(fd w) {
        int[] all = new int[(2 * SIDE + 1) * (DOWN + UP + 1) * (2 * SIDE + 1)];
        int n = 0;
        for (int X = x - SIDE; X <= x + SIDE; X++) for (int Z = z - SIDE; Z <= z + SIDE; Z++) {
            boolean there = w.i(X, 64, Z);
            for (int Y = y - DOWN; Y <= y + UP; Y++) all[n++] = there && Y >= 0 && Y < 128 ? w.a(X, Y, Z) << 4 | w.e(X, Y, Z) : -1;
        }
        return all;
    }

    // --- which place in the jar makes a sound ---

    static final StackWalker STACK = StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE);
    static final Map<String, Map<Integer, String>> PLACES = new HashMap<>();

    /** Note the places of tools/sound_events.tsv that the program is in just now. */
    static void sound(String kind) {
        STACK.forEach(f -> {
            if (f.getClassName().contains(".") && !f.getClassName().startsWith("net.minecraft")) return;
            String place = PLACES.computeIfAbsent(f.getClassName(), Facts::places).get(at(f.getMethodName() + f.getDescriptor(), f.getByteCodeIndex()));
            if (place != null) add(kind + " " + place);
        });
    }

    static int at(String method, int index) { return method.hashCode() * 31 + index; }

    /** The calls of a class that make sounds, by where they are in the loaded code. */
    static Map<Integer, String> places(String name) {
        Map<Integer, String> all = new HashMap<>();
        try (var file = Facts.class.getClassLoader().getParent().getResourceAsStream(name.replace('.', '/') + ".class")) {
            if (file == null) return all;
            Method rewrite = Facts.class.getClassLoader().getClass().getDeclaredMethod("rewrite", byte[].class);
            rewrite.setAccessible(true);
            for (MethodModel m : ClassFile.of().parse((byte[]) rewrite.invoke(null, (Object) file.readAllBytes())).methods()) {
                String method = m.methodName().stringValue() + m.methodType().stringValue();
                int n = 0, index = 0;
                for (CodeElement e : m.code().map(CodeModel::elementList).orElse(List.of())) {
                    if (e instanceof InvokeInstruction i && trace.SoundTrace.kind(i.owner().asInternalName(), i.name().stringValue(), i.type().stringValue()) != null)
                        all.put(at(method, index), name.substring(name.lastIndexOf('.') + 1) + "." + method + "#" + n++);
                    if (e instanceof Instruction i) index += i.sizeInBytes();
                }
            }
        } catch (Exception e) { throw new RuntimeException(e); }
        return all;
    }
}
