import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.List;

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
            if (p.length != 3) continue;
            vr stat = jl.a(Integer.parseInt(p[1]));
            if (p[0].equals("key")) line("key", p[1] + "," + (stat != null && !p[2].equals(stat.f) && stat.f.equals(do_text(p[2]))));
            else line("fmt", p[1] + "," + p[2] + ",\"" + stat.a(Integer.parseInt(p[2])) + "\"");
        }
    }
    // The translator's class is called "do", which Java source cannot name.
    static String do_text(String key) throws Exception {
        return (String) Class.forName("do").getMethod("a", String.class).invoke(null, key);
    }
}
