import java.io.BufferedReader;
import java.io.InputStreamReader;

/** Container stand-in, needed because a crafting grid reports its changes to one. */
class DummyDw extends dw {
    public boolean b(gs p) { return false; }
    public void a(lw l) { }
}

// Oracle: the jar's crafting matcher. Input lines: "w h cell..." with a cell "id:damage" or "-".
// Output per line: [id, count, damage], or [] when nothing matches.
public class RecipesOracle {
    public static void main(String[] args) throws Exception {
        Class.forName("uu");
        Class.forName("gm");
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        for (String line; (line = in.readLine()) != null; ) {
            String[] p = line.trim().split(" ");
            if (p.length < 3) continue;
            mq grid = new mq(new DummyDw(), Integer.parseInt(p[0]), Integer.parseInt(p[1]));
            for (int i = 2; i < p.length; i++) {
                if (p[i].equals("-")) continue;
                String[] c = p[i].split(":");
                grid.a(i - 2, new iz(Integer.parseInt(c[0]), 1, Integer.parseInt(c[1])));
            }
            iz out = hk.a().a(grid);
            System.out.println(out == null ? "[]" : "[" + out.c + "," + out.a + "," + out.i() + "]");
        }
    }
}
