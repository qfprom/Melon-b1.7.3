import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;

// Oracle: the statistics registry, achievements and number formats.
// Input lines: "key <stat id> <translation key>" asks whether the stat's text is that key's text;
// "fmt <stat id> <value>" formats a value the way that stat shows it.
public class StatsOracle {
    static String ids(List<?> stats) {
        StringBuilder b = new StringBuilder();
        for (Object s : stats) b.append(b.length() == 0 ? "" : ",").append(((vr) s).e);
        return b.toString();
    }
    static String table(vr[] stats) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < stats.length; i++) if (stats[i] != null) b.append(b.length() == 0 ? "" : ",").append("[" + i + "," + stats[i].e + "]");
        return b.toString();
    }
    static void line(String name, String values) { System.out.println("{\"" + name + "\":[" + values + "]}"); }

    public static void main(String[] args) throws Exception {
        Class.forName("uu");
        Class.forName("gm");
        jl.a();
        line("general", ids(jl.c));
        line("items", ids(jl.d));
        line("blocks", ids(jl.e));
        line("mined", table(jl.C));
        line("crafted", table(jl.D));
        line("used", table(jl.E));
        line("broken", table(jl.F));
        line("bounds", ep.a + "," + ep.b + "," + ep.c + "," + ep.d);
        for (Object o : ep.e) {
            ny a = (ny) o;
            line("achievement", a.e + "," + a.a + "," + a.b + "," + a.d.c + "," + (a.c == null ? -1 : a.c.e) + "," + a.f() + "," + a.g);
        }
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String l; (l = in.readLine()) != null; ) {
            String[] p = l.trim().split(" ");
            if (p[0].equals("records")) { records(p); continue; }
            if (p.length != 3) continue;
            vr stat = jl.a(Integer.parseInt(p[1]));
            if (p[0].equals("key")) line("key", p[1] + "," + (stat != null && !p[2].equals(stat.f) && stat.f.equals(do_text(p[2]))));
            else line("fmt", p[1] + "," + p[2] + ",\"" + stat.a(Integer.parseInt(p[2])) + "\"");
        }
    }
    static Map<Object, Object> stats(String list) {
        Map<Object, Object> m = new HashMap<>();
        if (!list.equals("-")) for (String e : list.split(",")) m.put(jl.a(Integer.parseInt(e.split(":")[0])), Integer.parseInt(e.split(":")[1]));
        return m;
    }
    static Field field(Class<?> c, String name) throws Exception { Field f = c.getDeclaredField(name); f.setAccessible(true); return f; }

    // records <folder> <list in the unsent file> <list in the synced file> <list to add> <files to damage>
    static void records(String[] p) throws Exception {
        File dir = new File(p[1], "jar");
        String[] names = {"_unsent.dat", ".dat"};
        new File(dir, "stats").mkdirs();
        for (int i = 0; i < 2; i++) {
            if (p[2 + i].equals("-")) continue;
            String text = xi.a("TestUser", "local", stats(p[2 + i]));
            if (p[5].contains("" + i)) text = text.replace("\"checksum\":\"", "\"checksum\":\"0");
            Files.write(new File(dir, "stats/stats_testuser" + names[i]).toPath(), text.getBytes("UTF-8"));
        }
        PrintStream out = System.out;
        System.setOut(System.err);
        xi x = new xi(new gr("TestUser", ""), dir);
        // The other file is read on a thread and taken over in the next tick.
        Object sync = field(xi.class, "d").get(x);
        for (int i = 0; field(cj.class, "a").getBoolean(sync); i++) { if (i > 5000) throw new IllegalStateException("still reading"); Thread.sleep(1); }
        x.d();
        for (Map.Entry<Object, Object> e : stats(p[4]).entrySet()) x.a((vr) e.getKey(), (Integer) e.getValue());
        x.c();
        System.setOut(out);
        TreeSet<String> ask = new TreeSet<>();
        for (int i = 2; i < 5; i++) for (Object s : stats(p[i]).keySet()) ask.add(((vr) s).e + "");
        for (Object a : ep.e) ask.add(((vr) a).e + "");
        StringBuilder b = new StringBuilder();
        for (String s : ask) {
            vr stat = jl.a(Integer.parseInt(s));
            b.append("\"" + s + " " + x.a(stat) + (stat instanceof ny ? " " + x.a((ny) stat) + " " + x.b((ny) stat) : "") + "\",");
        }
        TreeSet<String> saved = new TreeSet<>();
        String text = new String(Files.readAllBytes(new File(dir, "stats/stats_testuser_unsent.dat").toPath()), "UTF-8").replaceAll("[\r\n]", "");
        for (Object e : xi.a(text).entrySet()) saved.add(((vr) ((Map.Entry) e).getKey()).e + "=" + ((Map.Entry) e).getValue());
        line("records", b + "\"" + String.join(" ", saved) + "\"");
    }

    // The translator's class is called "do", which Java source cannot name.
    static String do_text(String key) throws Exception {
        return (String) Class.forName("do").getMethod("a", String.class).invoke(null, key);
    }
}
