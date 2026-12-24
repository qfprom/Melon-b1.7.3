import java.io.*;
import java.lang.foreign.*;
import java.lang.invoke.MethodHandle;
import java.nio.*;
import java.nio.file.*;
import java.util.*;
import org.lwjgl.BufferUtils;
import org.lwjgl.openal.AL10;
import paulscode.sound.*;

/**
 * What the player hears: the real SoundManager and sound library over the real OpenAL, without a sound card.
 *
 * `calls` plays sounds through the game and prints every OpenAL setting they end up with. OpenAL writes to a
 * file then (ALSOFT_DRIVERS=wave). `render` gives such settings back to OpenAL's loopback device and
 * stores the mixed samples. Argument 2 of `render` is the path of the OpenAL library.
 */
public class MixOracle {
    static class Options extends kv {
        @Override public void b() {}
    }

    static final int GAIN = 0x100A, PITCH = 0x1003, POSITION = 0x1004, ROLLOFF = 0x1021, RELATIVE = 0x202, BUFFER = 0x1009,
        REFERENCE = 0x1020, ORIENTATION = 0x100F, VELOCITY = 0x1006, LOOPING = 0x1007;

    static String floats(FloatBuffer b, int n) {
        StringBuilder s = new StringBuilder("[");
        for (int i = 0; i < n; i++) s.append(i > 0 ? "," : "").append(ShellOracle.bits(b.get(i)));
        return s.append("]").toString();
    }
    static String source(int id, int property) {
        FloatBuffer b = BufferUtils.createFloatBuffer(16);
        AL10.alGetSource(id, property, b);
        return floats(b, property == POSITION || property == VELOCITY ? 3 : 1);
    }
    static String listener(int property) {
        FloatBuffer b = BufferUtils.createFloatBuffer(16);
        AL10.alGetListener(property, b);
        return floats(b, property == ORIENTATION ? 6 : property == GAIN ? 1 : 3);
    }

    /** Waits until the library's own thread has run every command. */
    static void settle(SoundSystem system) throws Exception {
        Field2 queue = new Field2(SoundSystem.class, "commandQueue");
        for (int i = 0; i < 400; i++) {
            Thread.sleep(5);
            synchronized (SoundSystemConfig.THREAD_SYNC) {
                if (((List<?>) queue.of(system)).isEmpty()) {
                    // The command taken last may still be running; it holds THREAD_SYNC while it does.
                    if (i > 1) return;
                }
            }
        }
        throw new IllegalStateException("the sound library did not finish its commands");
    }
    /** Wait until a stream that was started plays. In the game there is a tick or more before anything asks. */
    static void begin(SoundSystem system) throws Exception {
        settle(system);
        Library library = (Library) ShellOracle.get(SoundSystem.class, "soundLibrary", system);
        for (int i = 0; i < 400 && startsStream(library); i++) Thread.sleep(5);
    }

    /** A stream has its channel, but its thread has not begun to fill it. */
    static boolean startsStream(Library library) {
        synchronized (SoundSystemConfig.THREAD_SYNC) {
            for (Object o : library.getSources().values()) {
                Source s = (Source) o;
                if (s.toStream && s.channel != null && s.channel.attachedSource == s && s.active() && !s.stopped() && !s.playing()) return true;
            }
        }
        return false;
    }

    static boolean anyPlaying(Library library) {
        synchronized (SoundSystemConfig.THREAD_SYNC) {
            for (Object o : library.getSources().values()) if (((Source) o).playing()) return true;
        }
        return false;
    }
    record Field2(Class<?> owner, String name) {
        Object of(Object target) throws Exception { return ShellOracle.get(owner, name, target); }
    }

    /**
     * `sound NAME FILE`, `record NAME FILE` and `music NAME FILE` register files, `volumes MUSIC SOUND`;
     * `listen X Y Z YAW` moves the player; `world NAME X Y Z VOLUME PITCH`, `interface NAME VOLUME PITCH`,
     * `disc NAME X Y Z` (`-` for none) and `song` play; `end SOURCE` ends one that plays; `playing` lists the sources that play; `show` prints the settings; `stop` silences everything.
     */
    static void calls(BufferedReader in) throws Exception {
        yo sound = new yo();
        kv options = new Options();
        options.a = options.b = 1.0F;
        sound.a(options);
        SoundSystem system = (SoundSystem) ShellOracle.get(yo.class, "a", null);
        ls player = ShellOracle.blank(ShellOracle.Player.class);
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split("\t");
            float[] f = new float[w.length];
            for (int i = 1; i < w.length; i++) try { f[i] = Float.parseFloat(w[i]); } catch (NumberFormatException e) { }
            switch (w[0]) {
                case "sound": sound.a(w[1], new File(w[2])); break;
                case "record": sound.b(w[1], new File(w[2])); break;
                case "music": sound.c(w[1], new File(w[2])); break;
                case "volumes": options.a = f[1]; options.b = f[2]; sound.a(); break;
                case "listen":
                    player.aJ = player.aM = Double.parseDouble(w[1]);
                    player.aK = player.aN = Double.parseDouble(w[2]);
                    player.aL = player.aO = Double.parseDouble(w[3]);
                    player.aU = player.aS = f[4];
                    sound.a(player, 1.0F);
                    break;
                // The library starts sounds after all other waiting commands, so what replaces what in a burst depends on
                // how fast its thread wakes up. One at a time there is only one outcome.
                case "world": sound.b(w[1], f[2], f[3], f[4], f[5], f[6]); settle(system); break;
                case "interface": sound.a(w[1], f[2], f[3]); settle(system); break;
                case "disc": sound.a(w[1].equals("-") ? null : w[1], f[2], f[3], f[4], 1.0F, 1.0F); begin(system); break;
                case "song": ShellOracle.set(yo.class, "i", sound, 0); sound.c(); begin(system); break;
                case "end":
                    // Beta only ever stops what plays. The library would stop whoever has the channel now.
                    settle(system);
                    if (system.playing(w[1])) system.stop(w[1]);
                    break;
                case "playing": {
                    settle(system);
                    Library library = (Library) ShellOracle.get(SoundSystem.class, "soundLibrary", system);
                    // Streams stop on their own thread; give it time to notice.
                    Thread.sleep(60);
                    TreeSet<String> names = new TreeSet<>();
                    synchronized (SoundSystemConfig.THREAD_SYNC) {
                        for (Object o : library.getSources().values()) if (((Source) o).playing()) names.add('"' + ((Source) o).sourcename + '"');
                    }
                    StringBuilder owners = new StringBuilder();
                    for (String n : (String[]) ShellOracle.get(Library.class, "normalChannelSourceNames", library)) owners.append(owners.length() == 0 ? "\"" : ",\"").append(n == null || n.isEmpty() ? "" : n).append('"');
                    System.out.println("{\"playing\":" + names + ",\"next\":" + ShellOracle.get(Library.class, "nextNormalChannel", library) + ",\"channels\":[" + owners + "]}");
                    break;
                }
                case "stop":
                    for (int i = 0; i < 256; i++) system.removeSource("sound_" + i);
                    system.stop("BgMusic");
                    system.stop("streaming");
                    settle(system);
                    break;
                case "show": {
                    settle(system);
                    Library library = (Library) ShellOracle.get(SoundSystem.class, "soundLibrary", system);
                    StringBuilder s = new StringBuilder("{\"sources\":[");
                    List<Source> playing = new ArrayList<>();
                    // A stream only counts as playing once its own thread has filled the first buffers.
                    for (int i = 0; i < 200 && !anyPlaying(library); i++) Thread.sleep(5);
                    synchronized (SoundSystemConfig.THREAD_SYNC) {
                        for (Object o : library.getSources().values()) {
                            Source source = (Source) o;
                            if (source.playing() && source.channel != null) playing.add(source);
                        }
                        playing.sort(Comparator.comparing(q -> q.sourcename));
                        for (Source p : playing) {
                            IntBuffer ids = (IntBuffer) ShellOracle.get(p.channel.getClass(), "ALSource", p.channel);
                            int id = ids.get(0);
                            if (s.charAt(s.length() - 1) == '}') s.append(',');
                            s.append("{\"name\":\"").append(p.sourcename).append("\",\"file\":\"").append(p.filenameURL.getFilename())
                                .append("\",\"gain\":").append(source(id, GAIN)).append(",\"pitch\":").append(source(id, PITCH))
                                .append(",\"pos\":").append(source(id, POSITION)).append(",\"velocity\":").append(source(id, VELOCITY))
                                .append(",\"rolloff\":").append(source(id, ROLLOFF)).append(",\"reference\":").append(source(id, REFERENCE))
                                .append(",\"relative\":").append(AL10.alGetSourcei(id, RELATIVE))
                                .append(",\"looping\":").append(p.toStream ? 0 : AL10.alGetSourcei(id, LOOPING))
                                .append(",\"stream\":").append(p.toStream).append("}");
                        }
                    }
                    System.out.println(s.append("],\"ears\":").append(listener(POSITION)).append(",\"facing\":").append(listener(ORIENTATION))
                        .append(",\"master\":").append(listener(GAIN)).append(",\"model\":").append(AL10.alGetInteger(AL10.AL_DISTANCE_MODEL)).append("}"));
                    break;
                }
                default: throw new IllegalArgumentException(line);
            }
        }
        system.cleanup();
    }

    static final Linker LINKER = Linker.nativeLinker();
    static SymbolLookup openal;
    static final ValueLayout.OfInt INT = ValueLayout.JAVA_INT;
    static final ValueLayout.OfFloat FLOAT = ValueLayout.JAVA_FLOAT;
    static final AddressLayout POINTER = ValueLayout.ADDRESS;

    static Object call(String name, MemoryLayout result, Object... args) throws Throwable {
        MemoryLayout[] types = new MemoryLayout[args.length];
        for (int i = 0; i < args.length; i++) types[i] = args[i] instanceof Integer ? INT : args[i] instanceof Float ? FLOAT : POINTER;
        FunctionDescriptor type = result == null ? FunctionDescriptor.ofVoid(types) : FunctionDescriptor.of(result, types);
        MethodHandle h = LINKER.downcallHandle(openal.find(name).orElseThrow(), type);
        return h.invokeWithArguments(args);
    }

    /** `RATE FRAMES OUT CHANNELS SOURCE_RATE PCM gain pitch x y z rolloff relative | ears x3 | facing x6 | master` with raw float bits. */
    static void render(BufferedReader in, String library) throws Throwable {
        Arena arena = Arena.global();
        openal = SymbolLookup.libraryLookup(library, arena);
        for (String line; (line = in.readLine()) != null; ) {
            String[] w = line.split("\t");
            int rate = Integer.parseInt(w[0]), frames = Integer.parseInt(w[1]);
            float[] f = new float[w.length];
            for (int i = 6; i < w.length; i++) f[i] = Float.intBitsToFloat(Integer.parseInt(w[i]));
            MemorySegment device = (MemorySegment) call("alcLoopbackOpenDeviceSOFT", POINTER, MemorySegment.NULL);
            // Stereo, 32-bit float samples.
            MemorySegment wanted = arena.allocateFrom(INT, 0x1990, 0x1501, 0x1991, 0x1406, 0x1007, rate, 0);
            MemorySegment context = (MemorySegment) call("alcCreateContext", POINTER, device, wanted);
            if (context.address() == 0) throw new IllegalStateException("no loopback context");
            call("alcMakeContextCurrent", ValueLayout.JAVA_BYTE, context);
            MemorySegment id = arena.allocate(INT);
            byte[] pcm = Files.readAllBytes(Path.of(w[5]));
            call("alGenBuffers", null, 1, id);
            int buffer = id.get(INT, 0);
            call("alBufferData", null, buffer, w[3].equals("2") ? 0x1103 : 0x1101, arena.allocateFrom(ValueLayout.JAVA_BYTE, pcm), pcm.length, Integer.parseInt(w[4]));
            call("alGenSources", null, 1, id);
            int source = id.get(INT, 0);
            call("alListenerfv", null, POSITION, arena.allocateFrom(FLOAT, f[13], f[14], f[15]));
            call("alListenerfv", null, ORIENTATION, arena.allocateFrom(FLOAT, Arrays.copyOfRange(f, 16, 22)));
            call("alListenerf", null, GAIN, f[22]);
            call("alSourcei", null, source, BUFFER, buffer);
            call("alSourcef", null, source, GAIN, f[6]);
            call("alSourcef", null, source, PITCH, f[7]);
            call("alSourcefv", null, source, POSITION, arena.allocateFrom(FLOAT, f[8], f[9], f[10]));
            call("alSourcef", null, source, ROLLOFF, f[11]);
            call("alSourcePlay", null, source);
            MemorySegment out = arena.allocate(FLOAT, frames * 2L);
            call("alcRenderSamplesSOFT", null, device, out, frames);
            int error = (int) call("alGetError", INT);
            if (error != 0) throw new IllegalStateException("OpenAL error " + error);
            Files.write(Path.of(w[2]), out.toArray(ValueLayout.JAVA_BYTE));
            call("alcMakeContextCurrent", ValueLayout.JAVA_BYTE, MemorySegment.NULL);
            call("alcDestroyContext", null, context);
            call("alcCloseDevice", ValueLayout.JAVA_BYTE, device);
            System.out.println("{\"done\":true}");
        }
    }

    public static void main(String[] args) throws Throwable {
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        PrintStream json = System.out;
        if (args[0].equals("calls")) calls(in); else render(in, args[1]);
        json.flush();
        Runtime.getRuntime().halt(0);
    }
}
