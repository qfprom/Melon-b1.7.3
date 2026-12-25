import java.io.*;
import java.lang.reflect.Field;
import java.net.URL;
import java.nio.file.*;
import java.util.*;
import net.minecraft.client.Minecraft;
import org.lwjgl.input.Mouse;
import org.lwjgl.opengl.Display;
import paulscode.sound.SoundSystem;

/**
 * Runs the client shell parts of the real jar: options, timer, mouse look, movement keys, GUI scale
 * and sounds. The first argument picks the part, the script comes on stdin, one JSON line comes out
 * per result. Floats are printed as raw bits.
 */
public class ShellOracle {
    static final sun.misc.Unsafe UNSAFE;
    static {
        try {
            Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
            f.setAccessible(true);
            UNSAFE = (sun.misc.Unsafe) f.get(null);
        } catch (Exception e) {
            throw new Error(e);
        }
    }

    @SuppressWarnings("unchecked")
    static <T> T blank(Class<T> type) throws Exception { return (T) UNSAFE.allocateInstance(type); }

    static void set(Class<?> owner, String field, Object target, Object value) throws Exception {
        Field f = owner.getDeclaredField(field);
        f.setAccessible(true);
        f.set(target, value);
    }

    static Object get(Class<?> owner, String field, Object target) throws Exception {
        Field f = owner.getDeclaredField(field);
        f.setAccessible(true);
        return f.get(target);
    }

    static int bits(float v) { return Float.floatToRawIntBits(v); }
    static String hex(byte[] b) { return HexFormat.of().formatHex(b); }

    static List<String> log = new ArrayList<>();
    static void flush() {
        StringBuilder s = new StringBuilder("{\"log\":[");
        for (int i = 0; i < log.size(); i++) s.append(i > 0 ? "," : "").append('"').append(log.get(i)).append('"');
        System.out.println(s.append("]}"));
        log.clear();
    }

    static abstract class Client extends Minecraft {
        Client() { super(null, null, null, 0, 0, false); }
        @Override public void i() { log.add("pause"); }
    }
    static class PlainClient extends Client {
        @Override public void a(mh crash) {}
    }
    static class World3D extends n {
        World3D() { super(null, null); }
        @Override public void a() { log.add("chunks"); }
    }
    static class Textures extends ji {
        Textures() { super(null, null); }
        @Override public void b() { log.add("textures"); }
    }
    static class Volumes extends yo {
        @Override public void a() { log.add("volume"); }
    }

    static ht setting(String name) throws Exception { return (ht) ht.class.getField(name).get(null); }

    /** `file HEX`, then `cycle SETTING DELTA` or `slide SETTING VALUE`, then `save`. */
    static void options(BufferedReader in) throws Exception {
        Path dir = Files.createTempDirectory("melon-options");
        Path file = dir.resolve("options.txt");
        kv options = null;
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            switch (w[0]) {
                case "file":
                    Files.write(file, HexFormat.of().parseHex(w.length > 1 ? w[1] : ""));
                    PlainClient client = blank(PlainClient.class);
                    client.g = blank(World3D.class);
                    client.p = blank(Textures.class);
                    client.B = blank(Volumes.class);
                    options = new kv(client, dir.toFile());
                    break;
                case "cycle": options.a(setting(w[1]), Integer.parseInt(w[2])); break;
                case "slide": options.a(setting(w[1]), Float.parseFloat(w[2])); break;
                case "save":
                    options.b();
                    System.out.println("{\"file\":\"" + hex(Files.readAllBytes(file)) + "\",\"effects\":\"" + String.join(" ", log) + "\"}");
                    log.clear();
            }
        }
        Files.deleteIfExists(file);
        Files.deleteIfExists(dir);
    }

    /** Clock the rewritten timer class reads. */
    public static class FakeClock {
        public static long wall, mono;
        public static long currentTimeMillis() { return wall; }
        public static long nanoTime() { return mono; }
    }

    /** Copy of a class with every reference to `from` replaced in the constant pool. */
    static byte[] retarget(byte[] code, String from, String to) throws IOException {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(code));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        out.writeLong(in.readLong());
        int count = in.readUnsignedShort();
        out.writeShort(count);
        for (int i = 1; i < count; i++) {
            int tag = in.readUnsignedByte();
            out.writeByte(tag);
            if (tag == 1) {
                String s = in.readUTF();
                out.writeUTF(s.equals(from) ? to : s);
            } else if (tag == 5 || tag == 6) {
                out.writeLong(in.readLong());
                i++;
            } else {
                out.write(in.readNBytes(tag == 7 || tag == 8 || tag == 16 ? 2 : tag == 15 ? 3 : 4));
            }
        }
        in.transferTo(out);
        return bytes.toByteArray();
    }

    /** `start WALL_MS MONO_NS` creates a timer, `frame WALL_MS MONO_NS` advances it. */
    static void timer(BufferedReader in) throws Exception {
        byte[] code = retarget(py.class.getResourceAsStream("/py.class").readAllBytes(), "java/lang/System", "ShellOracle$FakeClock");
        Class<?> type = new ClassLoader(ShellOracle.class.getClassLoader()) {
            Class<?> define() { return defineClass("py", code, 0, code.length); }
        }.define();
        Object timer = null;
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            FakeClock.wall = Long.parseLong(w[1]);
            FakeClock.mono = Long.parseLong(w[2]);
            if (w[0].equals("start")) {
                timer = type.getConstructor(float.class).newInstance(20.0f);
            } else {
                type.getMethod("a").invoke(timer);
                System.out.println("{\"ticks\":" + type.getField("b").getInt(timer) + ",\"partial\":" + bits(type.getField("c").getFloat(timer)) + "}");
            }
        }
    }

    static class Player extends dc {
        Player() { super(null, null, null, 0); }
        @Override public void a(nu tag) {}
    }
    static class Hands extends vy {
        Hands() { super(null); }
    }

    /** `start SENSITIVITY INVERT SMOOTH`, then `move DX DY` or `inactive MS_SINCE_FOCUS`. */
    static void mouse(BufferedReader in) throws Exception {
        PlainClient client = null;
        px camera = null;
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            if (w[0].equals("start")) {
                client = blank(PlainClient.class);
                client.z = new kv();
                client.z.c = Float.parseFloat(w[1]);
                client.z.d = w[2].equals("1");
                client.z.E = w[3].equals("1");
                client.h = blank(Player.class);
                client.C = blank(Hands.class);
                client.N = true;
                client.w = true;
                camera = blank(px.class);
                set(px.class, "j", camera, client);
                set(px.class, "n", camera, new cu());
                set(px.class, "o", camera, new cu());
            } else if (w[0].equals("move")) {
                Display.active = true;
                Mouse.dx = Integer.parseInt(w[1]);
                Mouse.dy = Integer.parseInt(w[2]);
                camera.b(0.0f);
                System.out.println("{\"view\":[" + bits(client.h.aS) + "," + bits(client.h.aT) + "," + bits(client.h.aU) + "," + bits(client.h.aV) + "]}");
            } else {
                Display.active = false;
                set(px.class, "H", camera, System.currentTimeMillis() - Long.parseLong(w[1]));
                camera.b(0.0f);
                flush();
            }
        }
    }

    /** `W H GUI_SCALE` */
    static void scale(BufferedReader in) throws Exception {
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            kv options = new kv();
            options.I = Integer.parseInt(w[2]);
            qq s = new qq(options, Integer.parseInt(w[0]), Integer.parseInt(w[1]));
            System.out.println("{\"scale\":[" + s.a() + "," + s.b() + "," + s.c + "," + Double.doubleToRawLongBits(s.a) + "," + Double.doubleToRawLongBits(s.b) + "]}");
        }
    }

    /** `bind INDEX CODE`, `key CODE DOWN`, `reset`; every key prints the movement of that tick. */
    static void keys(BufferedReader in) throws Exception {
        kv options = new kv();
        lr movement = new lr(options);
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            if (w[0].equals("bind")) options.w[Integer.parseInt(w[1])].b = Integer.parseInt(w[2]);
            else if (w[0].equals("reset")) movement.a();
            else {
                movement.a(Integer.parseInt(w[1]), w[2].equals("1"));
                movement.a((gs) null);
                System.out.println("{\"move\":[" + bits(movement.a) + "," + bits(movement.b) + "," + movement.d + "," + movement.e + "]}");
            }
        }
    }

    /** Records what the sound manager asks the sound library to do. */
    static class Recorder extends SoundSystem {
        static final Set<String> playing = new HashSet<>();
        static void create(boolean priority, boolean streaming, String name, URL url, String file, float x, float y, float z, int model, float range) {
            playing.remove(name);
            String path = url.getPath();
            log.add("create " + name + " " + priority + " " + streaming + " " + file + " " + path.substring(path.lastIndexOf('/') + 1)
                + " " + bits(x) + " " + bits(y) + " " + bits(z) + " " + (model == 2 ? bits(range) : -1));
        }
        @Override public void backgroundMusic(String name, URL url, String file, boolean loop) { create(true, true, name, url, file, 0, 0, 0, 0, 0); }
        @Override public void newSource(boolean priority, String name, URL url, String file, boolean loop, float x, float y, float z, int model, float range) {
            create(priority, false, name, url, file, x, y, z, model, range);
        }
        @Override public void newStreamingSource(boolean priority, String name, URL url, String file, boolean loop, float x, float y, float z, int model, float range) {
            create(priority, true, name, url, file, x, y, z, model, range);
        }
        @Override public void setPitch(String name, float v) { log.add("pitch " + name + " " + bits(v)); }
        @Override public void setVolume(String name, float v) { log.add("volume " + name + " " + bits(v)); }
        @Override public void play(String name) { playing.add(name); log.add("play " + name); }
        @Override public void stop(String name) { playing.remove(name); log.add("stop " + name); }
        @Override public boolean playing(String name) { return playing.contains(name); }
        @Override public void setListenerPosition(float x, float y, float z) { log.add("ears " + bits(x) + " " + bits(y) + " " + bits(z)); }
        @Override public void setListenerOrientation(float a, float b, float c, float d, float e, float f) {
            log.add("look " + bits(a) + " " + bits(b) + " " + bits(c) + " " + bits(d) + " " + bits(e) + " " + bits(f));
        }
    }

    /** World that hands sounds straight to the renderer's listener, as the real one does. */
    static class SoundWorld extends fd {
        n listener;
        SoundWorld() { super((fd) null, null); }
        @Override public void a(double x, double y, double z, String name, float volume, float pitch) { listener.a(name, x, y, z, volume, pitch); }
        @Override public void a(String record, int x, int y, int z) { listener.a(record, x, y, z); }
        @Override public void a(String particle, double x, double y, double z, double a, double b, double c) {}
    }
    static class Listener extends n {
        Listener() { super(null, null); }
        @Override public void a(String particle, double x, double y, double z, double a, double b, double c) {
            StringBuilder s = new StringBuilder(particle);
            for (double v : new double[]{x, y, z, a, b, c}) s.append(' ').append(Double.doubleToRawLongBits(v));
            log.add(s.toString());
        }
    }
    static class Hud extends uq {
        Hud() { super(null); }
        @Override public void b(String record) { log.add("overlay " + record); }
    }
    static class NoParticles extends dn {
        NoParticles() { super(null, null); }
        @Override public void a(int x, int y, int z, int id, int meta) {}
        @Override public void a(xw particle) {}
    }

    /** See tools/test_client_sound_parity.py for the script format. */
    static void sounds(BufferedReader in) throws Exception {
        PlainClient client = null;
        SoundWorld world = null;
        n listener = null;
        yo sound = null;
        Player player = null;
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            float[] f = new float[w.length];
            for (int i = 1; i < w.length; i++) try { f[i] = Float.parseFloat(w[i]); } catch (NumberFormatException e) { }
            switch (w[0]) {
                case "start": {
                    sound = new yo();
                    Random manager = new Random(Long.parseLong(w[1]));
                    set(yo.class, "h", sound, manager);
                    set(yo.class, "i", sound, manager.nextInt(12000));
                    String[] pools = {"b", "c", "d"};
                    for (int i = 0; i < 3; i++) set(hr.class, "c", get(yo.class, pools[i], sound), new Random(Long.parseLong(w[2 + i])));
                    set(yo.class, "a", null, blank(Recorder.class));
                    set(yo.class, "g", null, true);
                    Recorder.playing.clear();
                    client = blank(PlainClient.class);
                    client.z = new kv();
                    sound.a(client.z);
                    client.B = sound;
                    player = blank(Player.class);
                    client.i = player;
                    client.h = player;
                    client.v = blank(Hud.class);
                    client.j = blank(NoParticles.class);
                    world = blank(SoundWorld.class);
                    world.r = new Random(Long.parseLong(w[1]));
                    listener = blank(Listener.class);
                    set(n.class, "t", listener, client);
                    set(n.class, "k", listener, world);
                    world.listener = listener;
                    break;
                }
                case "file":
                    // The reader of the folder reports files that cannot be added and goes on, see cz.a.
                    try { client.a(w[1], new File("/r/" + w[1])); } catch (Exception e) { }
                    break;
                case "volumes": client.z.a = f[1]; client.z.b = f[2]; sound.a(); break;
                case "music": for (int i = Integer.parseInt(w[1]); i > 0; i--) sound.c(); break;
                case "finish": Recorder.playing.remove(w[1]); break;
                case "player":
                    player.aJ = Double.parseDouble(w[1]); player.aK = Double.parseDouble(w[2]); player.aL = Double.parseDouble(w[3]);
                    player.aM = Double.parseDouble(w[4]); player.aN = Double.parseDouble(w[5]); player.aO = Double.parseDouble(w[6]);
                    player.aU = f[7]; player.aS = f[8];
                    break;
                case "listen": sound.a(player, f[1]); break;
                case "at": sound.b(w[1], f[2], f[3], f[4], f[5], f[6]); break;
                case "world": listener.a(w[1], Double.parseDouble(w[2]), Double.parseDouble(w[3]), Double.parseDouble(w[4]), f[5], f[6]); break;
                case "interface": sound.a(w[1], f[2], f[3]); break;
                case "record": sound.a(w[1].equals("-") ? null : w[1], f[2], f[3], f[4], f[5], 1.0f); break;
                case "effect": listener.a((gs) null, Integer.parseInt(w[1]), Integer.parseInt(w[2]), Integer.parseInt(w[3]), Integer.parseInt(w[4]), Integer.parseInt(w[5]));
            }
            flush();
        }
    }

    /** `FILE_NAME HEX`: descrambles a .mus file. */
    static void mus(BufferedReader in) throws Exception {
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            byte[] data = HexFormat.of().parseHex(w[1]);
            InputStream stream = new np(null, new File("/r/" + w[0]).toURI().toURL(), new ByteArrayInputStream(data));
            byte[] out = new byte[data.length];
            for (int at = 0; at < out.length; ) at += stream.read(out, at, Math.min(37, out.length - at));
            System.out.println("{\"data\":\"" + hex(out) + "\"}");
        }
    }

    /** `DISTANCE RANGE PITCH`: gain and pitch the sound library ends up with. */
    static void gain(BufferedReader in) throws Exception {
        Class<?> type = paulscode.sound.libraries.SourceLWJGLOpenAL.class;
        java.lang.reflect.Method gain = type.getDeclaredMethod("calculateGain");
        gain.setAccessible(true);
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split(" ");
            paulscode.sound.Source source = (paulscode.sound.Source) blank(type);
            set(paulscode.sound.Source.class, "attModel", source, 2);
            set(paulscode.sound.Source.class, "distanceFromListener", source, Float.parseFloat(w[0]));
            set(paulscode.sound.Source.class, "distOrRoll", source, Float.parseFloat(w[1]));
            gain.invoke(source);
            source.setPitch(Float.parseFloat(w[2]));
            System.out.println("{\"gain\":" + bits(source.gain) + ",\"pitch\":" + bits(source.getPitch()) + "}");
        }
    }

    /** `SOUND_FILE<TAB>RAW_FILE`: decodes a file with the jar's codecs into raw little-endian samples. */
    static void decode(BufferedReader in) throws Exception {
        paulscode.sound.SoundSystemConfig.setCodec("ogg", paulscode.sound.codecs.CodecJOrbis.class);
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split("\t");
            paulscode.sound.ICodec codec = w[0].endsWith(".mus") ? new io()
                : w[0].endsWith(".wav") ? new paulscode.sound.codecs.CodecWav() : new paulscode.sound.codecs.CodecJOrbis();
            codec.initialize(new File(w[0]).toURI().toURL());
            // Records are streamed by the game and too long for readAll's size limit.
            ByteArrayOutputStream data = new ByteArrayOutputStream();
            int nulls = 0;
            while (!codec.endOfStream()) {
                paulscode.sound.SoundBuffer piece = codec.read();
                if (piece == null || piece.audioData == null) { nulls++; continue; }
                data.write(piece.audioData);
            }
            javax.sound.sampled.AudioFormat f = codec.getAudioFormat();
            Files.write(Path.of(w[1]), data.toByteArray());
            System.out.println("{\"rate\":" + (int) f.getSampleRate() + ",\"channels\":" + f.getChannels() + ",\"nulls\":" + nulls + "}");
        }
    }

    public static void main(String[] args) throws Exception {
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        switch (args[0]) {
            case "options": options(in); break;
            case "timer": timer(in); break;
            case "mouse": mouse(in); break;
            case "scale": scale(in); break;
            case "keys": keys(in); break;
            case "sounds": sounds(in); break;
            case "mus": mus(in); break;
            case "gain": gain(in); break;
            case "decode": decode(in); break;
            default: throw new IllegalArgumentException(args[0]);
        }
        System.out.flush();
        Runtime.getRuntime().halt(0);
    }
}
