import java.io.*;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.zip.InflaterInputStream;

/**
 * Oracle for the save format: runs the real Beta 1.7.3 classes over NBT, regions and world folders.
 * One command per run; see main. tools/test_nbt_save_parity.py drives it.
 */
public class SaveOracle {
    static Random rnd;
    static PrintStream out;
    static File scratch;

    public static void main(String[] a) throws Exception {
        out = new PrintStream(new FileOutputStream(FileDescriptor.out), false, "UTF-8");
        System.setOut(System.err); // the game prints there
        Class.forName("uu");
        switch (a[0]) {
            case "cases": scratch = new File(a[1]); rnd = new Random(Long.parseLong(a[2])); cases(Integer.parseInt(a[3])); break;
            case "damaged": damaged(); break;
            case "region": region(new File(a[1]), a[2]); break;
            case "make-world": rnd = new Random(Long.parseLong(a[3])); makeWorld(new File(a[1]), a[2], Boolean.parseBoolean(a[4])); break;
            case "dump": dump(new File(a[1]), a[2]); break;
            case "resave": resave(new File(a[1]), a[2]); break;
            case "open": openInGame(new File(a[1]), a[2]); break;
            case "list": list(new File(a[1])); break;
            case "rename": new hi(new File(a[1])).a(a[2], new String(hex(a[3]), "UTF-8")); break;
            case "delete": new hi(new File(a[1])).c(a[2]); break;
            case "convert": convert(new File(a[1]), a[2]); break;
            case "names": names(new File(a[1])); break;
            case "ids": ids(new File(a[1]), a[2], a[3].split(",")); break;
            case "stats": rnd = new Random(Long.parseLong(a[1])); stats(Integer.parseInt(a[2])); break;
            case "stats-check": statsCheck(); break;
            case "guids": guids(); break;
            default: throw new IllegalArgumentException(a[0]);
        }
        out.flush();
        System.exit(0);
    }

    // ---- NBT cases: "kind input output", hex, or ERR when the game throws ----

    static final String[] TILES = {"Furnace", "Chest", "RecordPlayer", "Trap", "Sign", "MobSpawner", "Music", "Piston"};
    static final String[] ENTITIES = {"Arrow", "Snowball", "Item", "Painting", "Mob", "Monster", "Creeper", "Skeleton", "Spider",
        "Giant", "Zombie", "Slime", "Ghast", "PigZombie", "Pig", "Sheep", "Cow", "Chicken", "Squid", "Wolf", "PrimedTnt",
        "FallingSand", "Minecart", "Boat"};

    static void cases(int rounds) throws Exception {
        fd world = newWorld(scratch, "cases", 1L);
        for (int i = 0; i < rounds; i++) {
            nu tree = new nu();
            fillRandom(tree, 0);
            emit("nbt", tree, tree);
            for (String id : ENTITIES) entityCase(id, world);
            entityCase("Nonsense", world);
            for (String id : TILES) tileCase(id);
            playerCase(world);
            levelCase();
            mapCase();
        }
    }

    static void entityCase(String id, fd world) throws Exception {
        nu in = new nu();
        sn fresh = jc.a(id, world);
        if (fresh instanceof hl) ((hl) fresh).a = new iz(1, 1, 0);
        if (fresh instanceof qv) ((qv) fresh).e = iq.values()[0];
        if (fresh != null) fresh.c(in); else in.a("id", id);
        if (id.equals("Minecart")) {
            in.a("Type", 0);
            in.a("PushX", 0.0);
            in.a("PushZ", 0.0);
            in.a("Fuel", (short) 0);
            in.a("Items", new sp());
        }
        if (id.equals("Creeper")) in.a("powered", false);
        if (fresh != null) mutate(in);
        if (id.equals("Minecart")) in.a("Type", rnd.nextInt(5) - 1);
        String o;
        try {
            sn e = jc.a(in, world);
            nu back = new nu();
            o = e == null ? "NONE" : e.c(back) ? hex(bytes(back)) : "UNSAVED";
        } catch (RuntimeException ex) { o = "ERR"; }
        out.println("entity " + hex(bytes(in)) + " " + o);
    }

    static void tileCase(String id) throws Exception {
        nu in = new nu();
        in.a("id", id);
        for (String k : new String[]{"x", "y", "z"}) in.a(k, 0);
        switch (id) {
            case "Furnace": in.a("BurnTime", (short) 0); in.a("CookTime", (short) 0); in.a("Items", new sp()); break;
            case "Chest": case "Trap": in.a("Items", new sp()); break;
            case "RecordPlayer": in.a("Record", 0); break;
            case "Sign": for (int i = 1; i < 5; i++) in.a("Text" + i, ""); break;
            case "MobSpawner": in.a("EntityId", ""); in.a("Delay", (short) 0); break;
            case "Music": in.a("note", (byte) 0); break;
            case "Piston": in.a("blockId", 0); in.a("blockData", 0); in.a("facing", 0); in.a("progress", 0f); in.a("extending", false); break;
        }
        mutate(in);
        if (id.equals("Furnace") && map(in).get("Items") instanceof sp) {
            // The game crashes on a furnace whose fuel is not an item, so that is left out.
            sp all = in.l("Items"), kept = new sp();
            for (int i = 0; i < all.c(); i++) {
                nu item = (nu) all.a(i);
                if (item.c("Slot") != 1 || gm.c[item.d("id")] != null) kept.a(item);
            }
            in.a("Items", kept);
        }
        String o;
        try {
            nu back = new nu();
            ow.c(in).b(back);
            o = hex(bytes(back));
        } catch (RuntimeException ex) { o = "ERR"; }
        out.println("tile " + hex(bytes(in)) + " " + o);
    }

    static dc player(fd world) { return new dc(null, world, new gr("tester", "-"), 0); }

    static void playerCase(fd world) throws Exception {
        nu in = new nu();
        player(world).d(in);
        for (String k : new String[]{"SpawnX", "SpawnY", "SpawnZ"}) in.a(k, 0);
        mutate(in);
        // Waking looks at the block under the player, so keep it near the origin.
        sp pos = new sp();
        for (int i = 0; i < 3; i++) pos.a(new sz(rnd.nextDouble() * 60));
        in.a("Pos", pos);
        String o;
        try {
            dc p = player(world);
            p.e(in);
            nu back = new nu();
            p.d(back);
            o = hex(bytes(back));
        } catch (RuntimeException ex) { o = "ERR"; }
        out.println("player " + hex(bytes(in)) + " " + o);
    }

    static void levelCase() throws Exception {
        nu in = new ei(0L, "").a();
        if (rnd.nextBoolean()) in.a("Player", new nu());
        mutate(in);
        String o;
        try {
            nu data = new ei(in).a();
            data.a("LastPlayed", 0L);
            nu root = new nu();
            root.a("Data", data);
            o = hex(bytes(root));
        } catch (RuntimeException ex) { o = "ERR"; }
        nu root = new nu();
        root.a("Data", in);
        out.println("level " + hex(bytes(root)) + " " + o);
    }

    static void mapCase() throws Exception {
        nu in = new nu();
        iu map = new iu("map_0");
        map.b(in);
        mutate(in);
        // The game itself crashes on maps larger than 128, so those are left out.
        int w = rnd.nextInt(129), h = rnd.nextInt(129);
        if (rnd.nextInt(4) == 0) w = h = 128;
        in.a("width", (short) w);
        in.a("height", (short) h);
        byte[] colors = new byte[w * h];
        rnd.nextBytes(colors);
        in.a("colors", colors);
        String o;
        try {
            map.a(in);
            nu back = new nu();
            map.b(back);
            o = hex(bytes(back));
        } catch (RuntimeException ex) { o = "ERR"; }
        out.println("map " + hex(bytes(in)) + " " + o);
    }

    static void emit(String kind, nu in, nu back) throws IOException { out.println(kind + " " + hex(bytes(in)) + " " + hex(bytes(back))); }

    /** Randomises every value, keeping its type; sometimes drops a key or gives it another type. */
    static void mutate(nu c) throws Exception {
        for (Object o : new ArrayList<Object>(c.c())) {
            ij tag = (ij) o;
            String key = tag.b();
            if (key.equals("id")) continue;
            int dice = rnd.nextInt(250);
            if (dice == 0) { map(c).remove(key); continue; }
            if (dice == 1) { c.a(key, rnd.nextBoolean() ? new xb("odd") : new pp(3)); continue; }
            if (tag instanceof nu) mutate((nu) tag);
            else if (tag instanceof sp) c.a(key, list(key, (sp) tag));
            else c.a(key, value(key, tag));
        }
    }

    static ij list(String key, sp old) throws Exception {
        sp l = new sp();
        if (key.equals("Items") || key.equals("Inventory")) {
            for (int n = rnd.nextInt(30); n > 0; n--) {
                nu item = new nu();
                int slot = rnd.nextInt(8) == 0 ? rnd.nextInt(256) : key.equals("Inventory") && rnd.nextInt(4) == 0 ? 99 + rnd.nextInt(6) : rnd.nextInt(37);
                item.a("Slot", (byte) slot);
                int[] ids = {0, 1 + rnd.nextInt(130), 250 + rnd.nextInt(120), 2255 + rnd.nextInt(4)};
                item.a("id", (short) ids[rnd.nextInt(4)]);
                item.a("Count", (byte) (rnd.nextInt(4) == 0 ? rnd.nextInt() : 1 + rnd.nextInt(64)));
                item.a("Damage", (short) (rnd.nextInt(3) == 0 ? rnd.nextInt() : 0));
                l.a(item);
            }
            return l;
        }
        int n = rnd.nextInt(200) == 0 ? old.c() - 1 : old.c();
        for (int i = 0; i < n; i++) {
            if (old.a(i) instanceof p) l.a(new p(number()));
            else l.a(new sz(key.equals("Motion") ? rnd.nextGaussian() * 6 : number()));
        }
        return l;
    }

    static float number() { return rnd.nextInt(5) == 0 ? rnd.nextInt(7) - 3 : (rnd.nextFloat() - 0.5f) * (rnd.nextBoolean() ? 100 : 100000); }

    static ij value(String key, ij tag) {
        int small = rnd.nextInt(6) - 1;
        boolean s = rnd.nextBoolean();
        if (tag instanceof qp) return new qp((byte) (s ? small : rnd.nextInt()));
        if (tag instanceof ul) return new ul((short) (s ? small : rnd.nextInt()));
        if (tag instanceof pp) return new pp(s ? small : rnd.nextInt());
        if (tag instanceof mi) return new mi(s ? small : rnd.nextLong());
        if (tag instanceof p) return new p(number());
        if (tag instanceof sz) return new sz(number());
        if (tag instanceof xb) return new xb(key.equals("Motive") && s ? iq.values()[rnd.nextInt(25)].A : text());
        if (tag instanceof hn) { byte[] b = new byte[rnd.nextInt(20)]; rnd.nextBytes(b); return new hn(b); }
        throw new IllegalStateException(key);
    }

    static String text() {
        StringBuilder b = new StringBuilder();
        for (int n = rnd.nextInt(24); n > 0; n--) {
            switch (rnd.nextInt(8)) {
                case 0: b.append((char) rnd.nextInt(32)); break;
                case 1: b.append((char) (0x80 + rnd.nextInt(0x780))); break;
                case 2: b.append((char) (0x800 + rnd.nextInt(0xD000))); break;
                case 3: b.appendCodePoint(0x10000 + rnd.nextInt(0xFFFFF)); break;
                default: b.append((char) (32 + rnd.nextInt(95)));
            }
        }
        // A cut surrogate pair has no Rust equivalent: keep the 15-character sign cut off pairs.
        if (b.length() > 15 && Character.isHighSurrogate(b.charAt(14))) b.setLength(14);
        return b.toString();
    }

    static void fillRandom(nu c, int depth) {
        for (int n = rnd.nextInt(depth == 0 ? 60 : 8); n > 0; n--) c.a(text(), randomTag(1 + rnd.nextInt(depth > 3 ? 8 : 10), depth));
    }

    static ij randomTag(int type, int depth) {
        if (type == 9) {
            sp l = new sp();
            int element = 1 + rnd.nextInt(depth > 3 ? 8 : 10);
            for (int n = rnd.nextInt(5); n > 0; n--) l.a(randomTag(element, depth + 1));
            return l;
        }
        if (type == 10) { nu c = new nu(); fillRandom(c, depth + 1); return c; }
        return value("", ij.a((byte) type));
    }

    // ---- region files ----

    /** ops: "x,z,length" writes, "reopen". Each write's bytes come from its number, like the probe's. */
    static void region(File file, String ops) throws Exception {
        qj r = new qj(file);
        Method write = qj.class.getDeclaredMethod("a", int.class, int.class, byte[].class, int.class);
        write.setAccessible(true);
        int n = 0;
        for (String line : Files.readAllLines(Paths.get(ops))) {
            if (line.equals("reopen")) { r.b(); r = new qj(file); continue; }
            String[] p = line.split(",");
            byte[] data = new byte[Integer.parseInt(p[2])];
            n++;
            for (int i = 0; i < data.length; i++) data[i] = (byte) (n * 31 + i * 7);
            write.invoke(r, Integer.parseInt(p[0]), Integer.parseInt(p[1]), data, data.length);
            out.println(r.a());
        }
        r.b();
    }

    // ---- whole worlds ----

    static fd newWorld(File saves, String name, long seed) { return new fd(new hi(saves).a(name, false), name, seed); }

    static class Progress implements yb {
        final List<Integer> seen = new ArrayList<Integer>();
        public void b(String s) {}
        public void d(String s) {}
        public void a(int percent) { seen.add(percent); }
    }

    /** Generates a small world with every entity and tile entity, in region or in old format. */
    static void makeWorld(File saves, String name, boolean oldFormat) throws Exception {
        wt storage = oldFormat ? new tq(saves).a(name, true) : new hi(saves).a(name, true);
        long seed = rnd.nextLong();
        fd world = new fd(storage, name, seed);
        for (int dim = 0; dim >= -1; dim--) {
            xa provider = xa.a(dim);
            fd w = dim == 0 ? world : new fd(world, provider);
            bf store = storage.a(provider);
            for (int i = 0; i < 14; i++) {
                int cx = rnd.nextInt(80) - 40, cz = rnd.nextInt(80) - 40;
                lm chunk = new lm(w, new byte[32768], cx, cz);
                for (int j = 0; j < chunk.b.length; j++) chunk.b[j] = (byte) (j % 128 < 60 ? rnd.nextInt(i == 0 ? 256 : 97) : 0);
                for (wi nibbles : new wi[]{chunk.e, chunk.f, chunk.g}) rnd.nextBytes(nibbles.a);
                rnd.nextBytes(chunk.h);
                chunk.n = rnd.nextBoolean();
                for (String id : ENTITIES) {
                    if (rnd.nextInt(3) != 0) continue;
                    sn e = jc.a(id, w);
                    if (e == null) continue;
                    e.e(cx * 16 + rnd.nextDouble() * 16, rnd.nextDouble() * 140 - 5, cz * 16 + rnd.nextDouble() * 16);
                    if (e instanceof hl) ((hl) e).a = new iz(1 + rnd.nextInt(96), 1 + rnd.nextInt(64), 0);
                    if (e instanceof qv) {
                        qv painting = (qv) e;
                        painting.e = iq.values()[rnd.nextInt(25)];
                        painting.b = cx * 16 + 8;
                        painting.c = 8 + rnd.nextInt(100);
                        painting.d = cz * 16 + 8;
                        painting.b(rnd.nextInt(4));
                    }
                    chunk.a(e);
                }
                for (int t = 0; t < TILES.length; t++) {
                    nu c = new nu();
                    c.a("id", TILES[t]);
                    c.a("x", cx * 16 + t);
                    c.a("y", 64 + rnd.nextInt(8));
                    c.a("z", cz * 16 + rnd.nextInt(16));
                    // A chunk only accepts a tile entity on a block that has one.
                    int[] blocks = {61, 54, 84, 23, 63, 52, 25, 36};
                    chunk.b[t << 11 | (c.e("z") - cz * 16) << 7 | c.e("y")] = (byte) blocks[t];
                    if (t == 1) c.a("Items", list("Items", new sp()));
                    if (t == 4) c.a("Text2", "sign " + i);
                    chunk.a(ow.c(c));
                }
                store.a(w, chunk);
            }
        }
        dc p = player(world);
        p.e(rnd.nextDouble() * 100, 70, rnd.nextDouble() * 100);
        p.c.a[rnd.nextInt(36)] = new iz(276, 1, rnd.nextInt(1000));
        p.c.b[rnd.nextInt(4)] = new iz(310, 1, 0);
        world.x().a(rnd.nextInt(1000), 64, -rnd.nextInt(1000));
        world.x().a(rnd.nextLong());
        world.x().b(rnd.nextBoolean());
        world.x().f(rnd.nextInt(168000));
        if (oldFormat) world.x().d(0);
        storage.a(world.x(), Collections.singletonList(p));
        iu map = new iu("map_" + world.b("map"));
        rnd.nextBytes(map.f);
        map.b = rnd.nextInt();
        map.e = (byte) rnd.nextInt(5);
        map.a();
        world.a(map.a, map);
        world.z.a();
        rj.a();
    }

    /** Everything the game reads from a world folder, as text. */
    static void dump(File saves, String name) throws Exception {
        hi format = new hi(saves);
        ei level = format.b(name);
        if (level == null) { out.println("no level"); return; }
        nu data = level.a();
        data.a("LastPlayed", 0L);
        data.a("SizeOnDisk", 0L);
        fd world = newWorld(scratchFor(saves), "dump", 1L);
        if (level.h() != null) {
            // Loading wraps the rotation, so show the player as loaded, not as stored.
            dc p = player(world);
            p.e(level.h());
            nu loaded = new nu();
            p.d(loaded);
            data.a("Player", loaded);
        }
        out.println("level " + hex(bytes(data)));
        File dir = new File(saves, name);
        for (String dim : new String[]{"", "DIM-1"}) {
            File base = dim.isEmpty() ? dir : new File(dir, dim);
            File[] files = new File(base, "region").listFiles();
            if (files == null) continue;
            Arrays.sort(files);
            ld store = new ld(base);
            for (File f : files) {
                String[] p = f.getName().split("\\.");
                if (p.length != 4 || !p[3].equals("mcr")) continue;
                int rx = Integer.parseInt(p[1]), rz = Integer.parseInt(p[2]);
                for (int i = 0; i < 1024; i++) {
                    int cx = rx * 32 + i % 32, cz = rz * 32 + i / 32;
                    if (rj.c(base, cx, cz) == null) continue;
                    lm chunk = store.a(world, cx, cz);
                    nu c = new nu();
                    to.a(chunk, world, c);
                    nu stored = as.a((DataInput) rj.c(base, cx, cz)).k("Level");
                    c.a("LastUpdate", 0L);
                    // The game shows a chunk that was moved by hand here, with its tile entities in the same blocks,
                    // but leaves its old numbers in it.
                    sp tiles = c.l("TileEntities");
                    for (int t = 0; t < tiles.c(); t++) {
                        nu tile = (nu) tiles.a(t);
                        tile.a("x", tile.e("x") + (cx - chunk.j) * 16);
                        tile.a("z", tile.e("z") + (cz - chunk.k) * 16);
                    }
                    c.a("xPos", cx);
                    c.a("zPos", cz);
                    c.a("TileEntities", sorted(c.l("TileEntities")));
                    if (System.getenv("SAVE_FULL") != null) out.println("full " + cx + " " + cz + " " + hex(bytes(c)));
                    out.println("chunk " + dim + " " + cx + " " + cz + " " + hex(java.security.MessageDigest.getInstance("MD5").digest(bytes(c)))
                        + " entities " + c.l("Entities").c() + " tiles " + c.l("TileEntities").c() + " saved " + stored.f("LastUpdate"));
                }
            }
        }
        File[] datas = new File(dir, "data").listFiles();
        if (datas != null) {
            Arrays.sort(datas);
            for (File f : datas) {
                if (!f.getName().startsWith("map_")) continue;
                iu map = new iu("x");
                map.a(as.a(new FileInputStream(f)).k("data"));
                nu c = new nu();
                map.b(c);
                out.println("map " + f.getName() + " " + hex(bytes(c)));
            }
        }
        rj.a();
    }

    /** Loads and saves every chunk of the Overworld. */
    static void resave(File saves, String name) throws Exception {
        File base = new File(saves, name);
        fd world = newWorld(scratchFor(saves), "resave", 1L);
        ld store = new ld(base);
        for (File f : new File(base, "region").listFiles()) {
            String[] p = f.getName().split("\\.");
            for (int i = 0; i < 1024; i++) {
                lm chunk = store.a(world, Integer.parseInt(p[1]) * 32 + i % 32, Integer.parseInt(p[2]) * 32 + i / 32);
                if (chunk != null) store.a(world, chunk);
            }
        }
        rj.a();
    }

    static File scratchFor(File saves) { return new File(saves.getAbsoluteFile().getParentFile(), "oracle-scratch"); }

    static sp sorted(sp list) {
        List<nu> all = new ArrayList<nu>();
        for (int i = 0; i < list.c(); i++) all.add((nu) list.a(i));
        all.sort(Comparator.comparingInt((nu t) -> t.e("x")).thenComparingInt(t -> t.e("y")).thenComparingInt(t -> t.e("z")));
        sp s = new sp();
        for (nu t : all) s.a(t);
        return s;
    }

    /** Opens the world the way the game does, puts the player in, and reports what it sees. */
    static void openInGame(File saves, String name) throws Exception {
        fd world = newWorld(saves, name, 99L);
        out.println("new " + world.s + " seed " + world.x().b() + " time " + world.x().f() + " spawn " + world.x().c() + "," + world.x().d() + "," + world.x().e()
            + " rain " + world.x().o() + "," + world.x().p());
        dc p = player(world);
        world.a(p);
        nu c = new nu();
        p.d(c);
        out.println("player " + hex(bytes(c)));
        out.println("next map " + world.b("map"));
        world.a(true, (yb) null);
        rj.a();
        ei saved = new hi(saves).b(name);
        out.println("saved version " + saved.k() + " player " + (saved.h() != null));
    }

    static void list(File saves) throws Exception {
        List<?> worlds = new hi(saves).b();
        Collections.sort((List<vb>) worlds);
        for (Object o : worlds) {
            vb w = (vb) o;
            out.println(hex(w.a().getBytes("UTF-8")) + " " + hex(w.b().getBytes("UTF-8")) + " " + w.e() + " " + w.c() + " " + w.d());
        }
    }

    static void convert(File saves, String name) {
        hi format = new hi(saves);
        out.println("old " + format.a(name));
        Progress progress = new Progress();
        if (format.a(name)) format.a(name, progress);
        rj.a();
        out.println("old " + format.a(name));
        out.println("progress " + progress.seen);
    }

    // ---- the create world screen ----

    static abstract class Game extends net.minecraft.client.Minecraft {
        Game() { super(null, null, null, 0, 0, false); }
    }
    static String captured;
    static class RealGame extends Game {
        public void a(mh crash) {}
        public void a(da screen) {}
        public void a(String folder, String name, long seed) {
            captured = hex(folder.getBytes(StandardCharsets.UTF_8)) + " " + hex(name.getBytes(StandardCharsets.UTF_8)) + " " + seed;
        }
    }

    /** stdin: "nameHex seedHex". Presses "create" on the real screen and prints what it asks for. */
    static void names(File saves) throws Exception {
        Field unsafeField = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        unsafeField.setAccessible(true);
        RealGame game = (RealGame) ((sun.misc.Unsafe) unsafeField.get(null)).allocateInstance(RealGame.class);
        Field format = net.minecraft.client.Minecraft.class.getDeclaredField("aa");
        format.setAccessible(true);
        format.set(game, new hi(saves));
        Field gameField = da.class.getDeclaredField("b");
        gameField.setAccessible(true);
        Field nameBox = fj.class.getDeclaredField("i"), seedBox = fj.class.getDeclaredField("j");
        nameBox.setAccessible(true);
        seedBox.setAccessible(true);
        Method folder = fj.class.getDeclaredMethod("k");
        folder.setAccessible(true);
        Method press = fj.class.getDeclaredMethod("a", ke.class);
        press.setAccessible(true);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            String[] p = line.split(" ", -1);
            fj screen = new fj(null);
            gameField.set(screen, game);
            nameBox.set(screen, new ro(screen, null, 0, 0, 0, 0, new String(hex(p[0]), "UTF-8")));
            seedBox.set(screen, new ro(screen, null, 0, 0, 0, 0, new String(hex(p[1]), "UTF-8")));
            folder.invoke(screen);
            press.invoke(screen, new ke(0, 0, 0, ""));
            out.println(captured);
        }
    }

    static void ids(File saves, String name, String[] kinds) {
        hc storage = new hc(new hi(saves).a(name, false));
        for (String kind : kinds) out.println(kind + " " + storage.a(kind));
    }

    // ---- statistics ----

    static List<vr> allStats() { List<vr> l = new ArrayList<vr>(); for (Object o : jl.b) l.add((vr) o); return l; }

    static void guids() { for (vr s : allStats()) out.println(s.e + "," + s.h); }

    static void stats(int count) throws Exception {
        List<vr> all = allStats();
        for (int i = 0; i < count; i++) {
            Map<vr, Integer> m = new HashMap<vr, Integer>();
            for (int n = rnd.nextInt(40); n > 0; n--) m.put(all.get(rnd.nextInt(all.size())), rnd.nextInt(3) == 0 ? rnd.nextInt() : rnd.nextInt(1000));
            String text = xi.a("Player" + i, "local", m);
            out.println("Player" + i + " " + hex(text.getBytes("UTF-8")) + " " + ids(m).toString().replace(" ", ""));
        }
    }

    static Map<Integer, Integer> ids(Map<vr, Integer> m) {
        Map<Integer, Integer> r = new TreeMap<Integer, Integer>();
        for (Map.Entry<vr, Integer> e : m.entrySet()) r.put(e.getKey().e, e.getValue());
        return r;
    }

    /** stdin: a statistics file per line, hex. Prints the values the game reads, by id. */
    /** Reads "zlib hex" and "gzip hex" the way the game reads chunks and all other files. */
    static void damaged() throws Exception {
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            String[] part = line.split(" ");
            InputStream data = new ByteArrayInputStream(hex(part[1]));
            try { out.println(hex(bytes(part[0].equals("gzip") ? as.a(data) : as.a((DataInput) new DataInputStream(new InflaterInputStream(data)))))); }
            catch (Exception | OutOfMemoryError e) { out.println("ERR"); }
        }
    }

    static void statsCheck() throws Exception {
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            String text = new String(hex(line), "UTF-8").replace("\r", "").replace("\n", "");
            Map<vr, Integer> m = null;
            try { m = xi.a(text); } catch (RuntimeException ex) { } // the game catches it one level up
            out.println(m == null ? "NONE" : ids(m).toString().replace(" ", ""));
        }
    }

    // ---- helpers ----

    static Map<String, ij> map(nu c) throws Exception {
        Field f = nu.class.getDeclaredField("a");
        f.setAccessible(true);
        return (Map<String, ij>) f.get(c);
    }

    static byte[] bytes(nu c) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        as.a(c, (DataOutput) new DataOutputStream(b));
        byte[] all = b.toByteArray();
        // A tag taken from inside a tree still has its name. Roots have none.
        int name = ((all[1] & 255) << 8) | (all[2] & 255);
        if (name == 0) return all;
        byte[] root = new byte[all.length - name];
        root[0] = all[0];
        System.arraycopy(all, 3 + name, root, 3, all.length - 3 - name);
        return root;
    }

    static String hex(byte[] b) { return b.length == 0 ? "-" : HexFormat.of().formatHex(b); }
    static byte[] hex(String s) { return s.equals("-") ? new byte[0] : HexFormat.of().parseHex(s); }
}
