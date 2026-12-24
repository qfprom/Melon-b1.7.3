import java.io.*;
import java.lang.reflect.*;
import java.util.*;
import java.util.zip.Deflater;

/**
 * Oracle for protocol 14. Input: "seed cases-per-packet mutations-per-packet".
 *
 * Output, one JSON object per line:
 *   registry: every packet ID with the sides that accept it
 *   packet:   random fields written by the game, with the values the game reads back from its own bytes
 *   raw:      damaged bytes with the game's verdict (ok, eof, bad), the bytes it used and the values it read
 */
public class ProtocolOracle {
    static final PrintStream OUT = System.out;
    static Random rnd;

    /**
     * Fields in wire order. The letter before the colon says how to fill the field: n number, sN string of at most
     * N units, and one letter for each special type.
     */
    static final String[] SPECS = {
        "lz", "nz n:a s16:b n:c n:d", "mp s32:a", "pe s119:a", "hg n:a", "s n:a n:b n:c n:d", "rc n:a n:b n:c",
        "a n:a n:b n:c", "eu n:a", "ox n:a", "ig n:g", "af n:a n:b n:d n:c n:g", "vh n:e n:f n:g",
        "ev n:a n:b n:d n:c n:e n:f n:g", "jv n:e n:a n:b n:c n:d", "gx n:a n:b n:c n:d i:e", "ho n:a",
        "jz n:a n:e n:b n:c n:d", "nm n:a n:b", "ts n:a n:b", "mf n:a s16:b n:c n:d n:e n:f n:g n:h",
        "nd n:a n:h n:i n:l n:b n:c n:d n:e n:f n:g", "di n:a n:b", "so n:a n:h n:b n:c n:d n:i n:e n:f n:g",
        "jm n:a n:b n:c n:d n:e n:f n:g w:i", "vt n:a s13:f n:b n:c n:d n:e", "ql n:a n:b n:e n:f n:c n:d",
        "gj n:a n:b n:c n:d", "rv n:a", "uh n:a", "sv n:a n:b n:c n:d", "sb n:a n:e n:f",
        "pz n:a n:b n:c n:d n:e n:f", "rg n:a n:b n:c n:d n:e n:f", "jf n:a n:b", "ns n:a n:b", "ux n:a l:b",
        "se n:a n:b n:c", "ef n:a n:b n:c n:d n:e n:f z:g", "wu n:a n:b r:c", "tv n:a n:b n:c n:d n:e",
        "vw n:a n:b n:c n:d n:e", "rm n:a n:b n:c n:d e:e", "fn n:a n:c n:d n:e n:b", "ca n:b",
        "fa n:a n:e n:b n:c n:d", "iw n:a n:b s32:c n:d", "mn n:a", "qs n:a n:b n:c n:d n:f i:e",
        "hq n:a n:b i:c", "kb n:a j:b", "mv n:a n:b n:c", "oj n:a n:b n:c", "ui n:a n:b n:c t:d",
        "ai n:a n:b b:c", "of n:a n:b", "yr s100:a",
    };

    static Field field(Class<?> c, String name) throws Exception {
        for (Class<?> k = c; k != null; k = k.getSuperclass()) {
            try {
                Field f = k.getDeclaredField(name);
                f.setAccessible(true);
                return f;
            } catch (NoSuchFieldException e) { /* look in the parent */ }
        }
        throw new NoSuchFieldException(c + "." + name);
    }

    static String text(int max) {
        int n = rnd.nextInt(4) == 0 ? max : rnd.nextInt(max + 1);
        boolean wide = rnd.nextBoolean();
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < n; i++) {
            char c = (char) (wide ? rnd.nextInt(65536) : 32 + rnd.nextInt(95));
            sb.append(Character.isSurrogate(c) ? '?' : c);
        }
        return sb.toString();
    }

    static iz stack() { return new iz(1 + rnd.nextInt(32767), rnd.nextInt(), rnd.nextInt()); }

    static Object watched(int type) {
        switch (type) {
            case 0: return (byte) rnd.nextInt();
            case 1: return (short) rnd.nextInt();
            case 2: return rnd.nextInt();
            case 3: return rnd.nextFloat() * 1000;
            case 4: return text(64);
            // The writer looks the ID up in the item table.
            case 5: return new iz(256 + rnd.nextInt(90), rnd.nextInt(), rnd.nextInt(5000));
            default: return new br(rnd.nextInt(), rnd.nextInt(), rnd.nextInt());
        }
    }

    static Object number(Class<?> t) {
        int edge = rnd.nextInt(8);
        long v = edge == 0 ? 0 : edge == 1 ? -1 : edge == 2 ? rnd.nextInt(256) - 128 : rnd.nextLong();
        if (t == int.class) return (int) v;
        if (t == byte.class) return (byte) v;
        if (t == short.class) return (short) v;
        if (t == long.class) return v;
        if (t == boolean.class) return (v & 1) != 0;
        if (t == float.class) return (float) (rnd.nextGaussian() * 1000);
        return rnd.nextGaussian() * 1e5;
    }

    static ki random(String[] spec) throws Exception {
        Class<?> c = Class.forName(spec[0]);
        Constructor<?> make = c.getDeclaredConstructor();
        make.setAccessible(true);
        ki p = (ki) make.newInstance();
        for (int i = 1; i < spec.length; i++) {
            String kind = spec[i].substring(0, spec[i].indexOf(':'));
            Field f = field(c, spec[i].substring(kind.length() + 1));
            int n = rnd.nextInt(rnd.nextInt(6) == 0 ? 200 : 12);
            switch (kind.charAt(0)) {
                case 'n': f.set(p, number(f.getType())); break;
                case 's': f.set(p, text(Integer.parseInt(kind.substring(1)))); break;
                case 'i': f.set(p, rnd.nextInt(3) == 0 ? null : stack()); break;
                case 'j': {
                    iz[] all = new iz[n];
                    for (int k = 0; k < n; k++) all[k] = rnd.nextBoolean() ? null : stack();
                    f.set(p, all);
                    break;
                }
                case 'l': {
                    List<ma> all = new ArrayList<>();
                    for (int k = 0; k < n; k++) {
                        int type = rnd.nextInt(7);
                        all.add(new ma(type, rnd.nextInt(type == 3 ? 31 : 32), watched(type)));
                    }
                    f.set(p, all);
                    break;
                }
                case 'w': {
                    ud all = new ud();
                    for (int k = 0; k < Math.min(n, 31); k++) all.a(k, watched(rnd.nextInt(7)));
                    field(c, "h").set(p, all);
                    break;
                }
                case 'z': {
                    int[] size = new int[3];
                    for (int k = 0; k < 3; k++) {
                        size[k] = 1 + rnd.nextInt(16);
                        field(c, "def".substring(k, k + 1)).setInt(p, size[k]);
                    }
                    byte[] raw = new byte[size[0] * size[1] * size[2] * 5 / 2];
                    for (int k = 0; k < raw.length; k++) raw[k] = (byte) (k * rnd.nextInt(3));
                    Deflater d = new Deflater(rnd.nextInt(10));
                    d.setInput(raw);
                    d.finish();
                    byte[] small = new byte[raw.length + 100];
                    field(c, "h").setInt(p, d.deflate(small));
                    d.end();
                    f.set(p, small);
                    break;
                }
                case 'r': {
                    short[] at = new short[n];
                    byte[] ids = new byte[n], metas = new byte[n];
                    for (int k = 0; k < n; k++) at[k] = (short) rnd.nextInt();
                    rnd.nextBytes(ids);
                    rnd.nextBytes(metas);
                    f.set(p, at);
                    field(c, "d").set(p, ids);
                    field(c, "e").set(p, metas);
                    field(c, "f").setInt(p, n);
                    break;
                }
                case 'e': {
                    rm x = (rm) p;
                    Set<wf> all = new HashSet<>();
                    for (int k = 0; k < n; k++)
                        all.add(new wf((int) x.a + rnd.nextInt(256) - 128, (int) x.b + rnd.nextInt(256) - 128,
                            (int) x.c + rnd.nextInt(256) - 128));
                    f.set(p, all);
                    break;
                }
                case 't': f.set(p, new String[] {text(15), text(15), text(15), text(15)}); break;
                case 'b': {
                    byte[] all = new byte[rnd.nextInt(256)];
                    rnd.nextBytes(all);
                    f.set(p, all);
                    break;
                }
                default: throw new IllegalStateException(spec[i]);
            }
        }
        return p;
    }

    static String hex(byte[] b, int n) {
        StringBuilder sb = new StringBuilder(n * 2);
        for (int i = 0; i < n; i++) sb.append(Character.forDigit(b[i] >> 4 & 15, 16)).append(Character.forDigit(b[i] & 15, 16));
        return sb.toString();
    }

    static String units(String s) {
        StringBuilder sb = new StringBuilder("s");
        for (char c : s.toCharArray()) sb.append(String.format("%04x", (int) c));
        return sb.toString();
    }

    /** Canonical text of one value. The Rust probe prints the same. */
    static String show(Object v) throws Exception {
        if (v == null) return "null";
        if (v instanceof Boolean) return (Boolean) v ? "1" : "0";
        if (v instanceof Float) return "f" + Integer.toHexString(Float.floatToRawIntBits((Float) v));
        if (v instanceof Double) return "d" + Long.toHexString(Double.doubleToRawLongBits((Double) v));
        if (v instanceof Number) return v.toString();
        if (v instanceof String) return units((String) v);
        if (v instanceof iz) { iz s = (iz) v; return "(" + s.c + " " + s.a + " " + s.i() + ")"; }
        if (v instanceof br) { br b = (br) v; return "<" + b.a + " " + b.b + " " + b.c + ">"; }
        if (v instanceof ma) { ma m = (ma) v; return m.a() + ":" + m.c() + "=" + show(m.b()); }
        StringBuilder sb = new StringBuilder("[");
        Object[] all = v instanceof List ? ((List<?>) v).toArray() : (Object[]) v;
        for (Object o : all) sb.append(sb.length() > 1 ? "," : "").append(show(o));
        return sb.append("]").toString();
    }

    static String values(ki p) throws Exception {
        Class<?> c = p.getClass();
        String[] spec = null;
        for (String s : SPECS) if (s.split(" ")[0].equals(c.getName())) spec = s.split(" ");
        List<String> out = new ArrayList<>();
        for (int i = 1; i < spec.length; i++) {
            String kind = spec[i].substring(0, spec[i].indexOf(':'));
            Object v = field(c, spec[i].substring(kind.length() + 1)).get(p);
            switch (kind.charAt(0)) {
                case 'l': case 'w': out.add(v == null ? "[]" : show(v)); break;
                case 'z': out.add("z" + Arrays.hashCode((byte[]) v)); break;
                case 'b': out.add("x" + hex((byte[]) v, ((byte[]) v).length)); break;
                case 'r': {
                    short[] at = (short[]) v;
                    byte[] ids = (byte[]) field(c, "d").get(p), metas = (byte[]) field(c, "e").get(p);
                    StringBuilder sb = new StringBuilder("[");
                    for (int k = 0; k < at.length; k++)
                        sb.append(k > 0 ? "," : "").append(at[k] + " " + (ids[k] & 255) + " " + (metas[k] & 255));
                    out.add(sb.append("]").toString());
                    break;
                }
                case 'e': {
                    rm x = (rm) p;
                    List<String> all = new ArrayList<>();
                    for (Object o : x.e) {
                        wf w = (wf) o;
                        all.add((w.a - (int) x.a) + " " + (w.b - (int) x.b) + " " + (w.c - (int) x.c));
                    }
                    Collections.sort(all);
                    out.add(all.toString().replace(", ", ","));
                    break;
                }
                default: out.add(show(v));
            }
        }
        // The game keeps the size, and the wire carries the size minus one.
        if (c == ef.class) for (int k = 3; k < 6; k++) out.set(k, String.valueOf(Integer.parseInt(out.get(k)) - 1));
        StringBuilder sb = new StringBuilder("[");
        for (String s : out) sb.append(sb.length() > 1 ? "," : "").append('"').append(s).append('"');
        return sb.append("]").toString();
    }

    static void read(String kind, boolean server, byte[] data, int id) throws Exception {
        ByteArrayInputStream in = new ByteArrayInputStream(data);
        String result, extra = "";
        try {
            ki p = ki.a(new DataInputStream(in), server);
            result = p == null ? "eof" : "ok";
            // Type 7 leaves a hole in the list. The game crashes when it applies the list to the entity.
            List<?> watched = p instanceof jm ? ((jm) p).b() : p instanceof ux ? ((ux) p).b() : null;
            if (watched != null) new ud().a(watched);
            if (p != null) extra = ",\"used\":" + (data.length - in.available()) + ",\"size\":" + p.a() + ",\"v\":" + values(p);
        } catch (OutOfMemoryError e) {
            result = "bad";
        } catch (Exception e) {
            result = "bad";
        }
        OUT.println("{\"kind\":\"" + kind + "\",\"id\":" + id + ",\"to\":\"" + (server ? "server" : "client") + "\",\"hex\":\""
            + hex(data, data.length) + "\",\"r\":\"" + result + "\"" + extra + "}");
    }

    public static void main(String[] args) throws Exception {
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        // The item table must load after the block table.
        Class.forName("uu");
        Scanner in = new Scanner(System.in);
        rnd = new Random(in.nextLong());
        int cases = in.nextInt(), damaged = in.nextInt();

        Map<?, ?> ids = (Map<?, ?>) field(ki.class, "a").get(null);
        Set<?> client = (Set<?>) field(ki.class, "c").get(null), server = (Set<?>) field(ki.class, "d").get(null);
        StringBuilder all = new StringBuilder();
        for (Object id : new TreeSet<Object>(ids.keySet()))
            all.append(all.length() > 0 ? "," : "").append("[" + id + "," + client.contains(id) + "," + server.contains(id) + "]");
        OUT.println("{\"kind\":\"registry\",\"ids\":[" + all + "]}");
        if (SPECS.length != ids.size()) throw new IllegalStateException("packet without a field list");

        for (String s : SPECS) {
            String[] spec = s.split(" ");
            for (int i = 0; i < cases; i++) {
                ki p = random(spec);
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                ki.a(p, new DataOutputStream(bytes));
                byte[] data = bytes.toByteArray();
                boolean toServer = server.contains(p.c()) && (i % 2 == 0 || !client.contains(p.c()));
                read("packet", toServer, data, p.c());
                if (i >= damaged) continue;
                // Damage a few bytes and add noise, so that wrong lengths still find something to read.
                byte[] bad = Arrays.copyOf(data, data.length + 64);
                for (int k = data.length; k < bad.length; k++) bad[k] = (byte) rnd.nextInt();
                for (int k = rnd.nextInt(4); k >= 0; k--)
                    bad[rnd.nextInt(8) == 0 ? 0 : 1 + rnd.nextInt(Math.min(data.length + 4, 40))] = (byte) rnd.nextInt();
                read("raw", rnd.nextBoolean(), bad, p.c());
            }
        }
        OUT.flush();
        System.exit(0);
    }
}
