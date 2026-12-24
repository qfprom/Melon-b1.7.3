import java.io.*;
import java.lang.reflect.*;
import java.util.*;

/** Oracle for window clicks: the game's containers under the commands that crates/core/examples/window_probe.rs lists. */
public class WindowOracle {
    static List<iz> dropped = new ArrayList<>();

    static class Player extends gs {
        Player() { super(null); }
        @Override public void a(iz s) { if (s != null) dropped.add(s.k()); }
        @Override public void v() { }
        @Override public void a(vr stat, int n) { }
    }

    static class Chest implements lw {
        final iz[] all;
        Chest(int n) { all = new iz[n]; }
        public int a() { return all.length; }
        public iz f_(int i) { return all[i]; }
        public iz a(int i, int n) {
            if (all[i] == null) return null;
            if (all[i].a <= n) { iz s = all[i]; all[i] = null; return s; }
            return all[i].a(n);
        }
        public void a(int i, iz s) { all[i] = s; }
        public String c() { return "Chest"; }
        public int d() { return 64; }
        public void y_() { }
        public boolean a_(gs p) { return true; }
    }

    static String show(iz s) { return s == null ? "\"-\"" : "\"" + s.c + " " + s.a + " " + s.i() + "\""; }

    static String all(List<iz> l) {
        StringBuilder sb = new StringBuilder("[");
        for (iz s : l) sb.append(sb.length() > 1 ? "," : "").append(show(s));
        return sb.append("]").toString();
    }

    public static void main(String[] args) throws Exception {
        PrintStream out = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        Class.forName("uu");
        Field f = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        f.setAccessible(true);
        sun.misc.Unsafe unsafe = (sun.misc.Unsafe) f.get(null);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        Player player = null;
        dw w = null;
        for (String line; (line = in.readLine()) != null; ) {
            String[] word = line.trim().split(" ");
            int[] n = new int[word.length - 1];
            for (int i = 0; i < n.length; i++) n[i] = Integer.parseInt(word[i + 1]);
            if (word[0].equals("open")) {
                player = (Player) unsafe.allocateInstance(Player.class);
                player.c = new ix(player);
                if (n[0] == 0) w = new aa(player.c);
                else if (n[0] == 1) w = new it(player.c, null, 0, 0, 0);
                else if (n[0] == 2) w = new cd(player.c, new Chest(n[1] * 9));
                else if (n[0] == 3) w = new bm(player.c, new sk());
                else w = new sh(player.c, new az());
            } else if (word[0].equals("put")) {
                w.a(n[0], new iz(n[1], n[2], n[3]));
            } else {
                dropped.clear();
                iz back = w.a(n[0], n[1], n[2] != 0, player);
                List<iz> slots = new ArrayList<>();
                for (Object s : w.e) slots.add(((gp) s).a());
                out.println("{\"back\":" + show(back) + ",\"cursor\":" + show(player.c.i()) + ",\"dropped\":" + all(dropped)
                    + ",\"slots\":" + all(slots) + "}");
            }
        }
        out.flush();
        System.exit(0);
    }
}
