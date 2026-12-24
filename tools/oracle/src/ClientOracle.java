import java.io.*;
import java.net.ServerSocket;
import java.util.*;

/**
 * Runs the script of the client_probe example through the game's own client handler, world, player and windows.
 * Reads the script from standard input. Output per tick: O for each packet that the client sends, then S for the state.
 */
public class ClientOracle {
    static final PrintStream OUT = System.out;

    static class Driver extends SessionOracle.Handler {
        final List<ki> script = new ArrayList<>();
        final List<ki> sent = new ArrayList<>();
        Driver(SessionOracle.Game g) throws Exception { super(g); }
        @Override public void a() {
            for (ki p : script) p.a(this);
            script.clear();
        }
        @Override public void b(ki p) { if (sent != null) sent.add(p); }
        @Override public void a(ig p) {
            // The base class answers through the connection. The reply is the packet itself, changed in place.
            super.a(p);
            sent.add(p);
            // He goes on from there. What the script said about this tick is outdated.
            ((Puppet) game.h).at = null;
        }
        @Override public void a(mn p) {
            // The screen of a container disappears with it.
            dw open = game.h.e;
            super.a(p);
            if (open instanceof it) open.a(game.h);
        }
    }

    /** A player whose body follows the script instead of the physics. */
    static class Puppet extends SessionOracle.Body {
        double[] at;
        float[] look;
        boolean ground, sneak;
        Puppet(SessionOracle.Game g, fd w, nb n) { super(g, w, n); }
        @Override public void w_() {
            if (at != null) {
                aM = at[0]; aN = at[2]; aO = at[3];
                aW.b = at[1];
                aP = at[4]; aR = at[5];
                aS = look[0]; aT = look[1];
                aX = ground;
                at = null;
            }
            a.e = sneak;
            // As in tk.w_. The chunks of a server's world are never missing, so he reports from the login on.
            if (aI.i(in.b(aM), 64, in.b(aO))) am();
        }
    }

    static class Hands extends xk {
        final SessionOracle.Game game;
        final nb net;
        Hands(SessionOracle.Game g, nb n) { super(g, n); game = g; net = n; }
        @Override public gs b(fd w) { return new Puppet(game, w, net); }
    }

    static class Game extends SessionOracle.Game {
        /** The screen that waits for the terrain, while it is open. */
        gg waiting;
        @Override public void a(da screen) {
            if (screen == null || screen instanceof gg) waiting = (gg) screen;
        }
        @Override public void a(fd w) {
            if (w != null && !(c instanceof Hands)) c = new Hands(this, net);
            if (w != null) {
                f = w;
                if (h == null) {
                    h = (dc) c.b(w);
                    h.t_();
                } else {
                    h.t_();
                    w.b(h);
                }
                w.a(h);
                i = h;
            }
        }
    }

    static String show(iz s) { return s == null ? "-" : s.c + "x" + s.a + ":" + s.i(); }

    static String state(SessionOracle.Game g, boolean blocks) throws Exception {
        StringBuilder sb = new StringBuilder();
        dc h = g.h;
        br spawn = g.f.u();
        boolean known = SessionOracle.field(tk.class, "bP").getBoolean(h);
        sb.append("time=" + g.f.t() + " spawn=(" + spawn.a + "," + spawn.b + "," + spawn.c + ") rain=" + g.f.x().o()
            + " health=" + (known ? h.Y : "-") + " own=" + h.aD + " dim=" + h.m
            + " vehicle=" + (h.aH == null || h.aH.be ? -1 : h.aH.aD) + " held=" + h.c.c + " window=");
        for (int i = 0; i < h.e.e.size(); i++) sb.append(i > 0 ? "," : "").append(show(h.e.b(i).a()));
        sb.append(" cursor=" + show(h.c.i()));
        TreeMap<Integer, sn> seen = new TreeMap<>();
        for (Object o : g.f.b)
            if (o instanceof xz && !((sn) o).be) seen.put(((sn) o).aD, (sn) o);
        for (sn o : seen.values()) {
            xz e = (xz) o;
            sb.append(" e" + e.aD + "=[" + e.bJ + "," + e.bK + "," + e.bL + "]," + Long.toHexString(Double.doubleToLongBits(e.aM)) + ","
                + Long.toHexString(Double.doubleToLongBits(e.aN)) + "," + Long.toHexString(Double.doubleToLongBits(e.aO)) + ","
                + Integer.toHexString(Float.floatToIntBits(e.aS)) + "," + Integer.toHexString(Float.floatToIntBits(e.aT)) + ","
                + ((e.ad().a(0) & 2) != 0) + "," + show(e.c.b()));
            for (int i = 0; i < 4; i++) sb.append("/" + show(e.c.b[i]));
        }
        if (blocks) {
            List<lm> chunks = new ArrayList<>();
            for (Object o : ((Map<?, ?>) SessionOracle.field(uv.class, "b").get(g.f.w())).values()) chunks.add((lm) o);
            chunks.sort((a, b) -> a.j != b.j ? a.j - b.j : a.k - b.k);
            for (lm c : chunks) sb.append(" c" + c.j + "," + c.k + "=" + Arrays.hashCode(c.b) + "/" + Arrays.hashCode(c.e.a));
        }
        return sb.toString();
    }

    static byte[] unhex(String s) {
        byte[] b = new byte[s.length() / 2];
        for (int i = 0; i < b.length; i++) b[i] = (byte) Integer.parseInt(s.substring(i * 2, i * 2 + 2), 16);
        return b;
    }

    public static void main(String[] args) throws Exception {
        System.setOut(System.err);
        Class.forName("uu");
        jl.a();
        try (ServerSocket silent = new ServerSocket(0, 5, java.net.InetAddress.getByName("127.0.0.1"))) {
            SessionOracle.port = silent.getLocalPort();
            SessionOracle.Game g = SessionOracle.Game.fill((SessionOracle.Game) SessionOracle.UNSAFE.allocateInstance(Game.class), "alice");
            Driver net = new Driver(g);
            g.net = net;
            net.b(new mp("alice"));
            run(g, net, new BufferedReader(new InputStreamReader(System.in)));
        } catch (Throwable t) {
            t.printStackTrace();
            OUT.println("X " + t);
        }
        OUT.flush();
        System.exit(0);
    }

    static void run(SessionOracle.Game g, Driver net, BufferedReader in) throws Exception {
        int tick = 0;
        for (String line = in.readLine(); line != null; line = in.readLine()) {
            String[] w = line.split(" ");
            switch (w[0]) {
                case "B": {
                    Puppet p = (Puppet) g.h;
                    p.at = new double[]{Double.parseDouble(w[1]), Double.parseDouble(w[2]), Double.parseDouble(w[3]),
                        Double.parseDouble(w[4]), Double.parseDouble(w[9]), Double.parseDouble(w[10])};
                    p.look = new float[]{Float.parseFloat(w[5]), Float.parseFloat(w[6])};
                    p.ground = Boolean.parseBoolean(w[7]);
                    p.sneak = Boolean.parseBoolean(w[8]);
                    p.aX = p.ground;
                    break;
                }
                case "A": act(g, w); break;
                case "P": net.script.add(ki.a(new DataInputStream(new ByteArrayInputStream(unhex(w[1]))), false)); break;
                case "N": g.c.a(); break;
                case "T": {
                    // The order of Minecraft.k: the hands, the screen, and then the world, even if it came just now.
                    if (g.f != null) g.c.c();
                    gg waiting = ((Game) g).waiting;
                    if (g.f == null) net.a();
                    else if (waiting != null) waiting.a();
                    if (g.f != null) {
                        g.f.q = 3;
                        g.f.g();
                        g.f.l();
                    }
                    for (ki p : net.sent) {
                        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                        ki.a(p, new DataOutputStream(bytes));
                        StringBuilder sb = new StringBuilder("O ");
                        for (byte b : bytes.toByteArray()) sb.append(String.format("%02x", b));
                        OUT.println(sb);
                    }
                    net.sent.clear();
                    if (tick > 0) OUT.println("S " + state(g, tick % 10 == 0));
                    tick++;
                    OUT.println("T");
                    break;
                }
                default: throw new IllegalStateException(line);
            }
        }
    }

    static void act(SessionOracle.Game g, String[] w) {
        switch (w[1]) {
            case "click": g.click(Integer.parseInt(w[2]), Integer.parseInt(w[3]), Boolean.parseBoolean(w[4])); break;
            case "close": {
                dw open = g.h.e;
                g.body().r();
                if (open instanceof it) open.a(g.h);
                break;
            }
            case "slot": g.hold(Integer.parseInt(w[2])); break;
            case "chat": g.say(w[2]); break;
            case "swing": g.h.J(); break;
            case "drop": g.h.D(); break;
            case "attack": g.c.b(g.h, ((mm) g.f).b(Integer.parseInt(w[2]))); break;
            case "use": g.use(Integer.parseInt(w[2]), Integer.parseInt(w[3]), Integer.parseInt(w[4]), 1); break;
            case "start": g.c.a(Integer.parseInt(w[2]), Integer.parseInt(w[3]), Integer.parseInt(w[4]), 1); break;
            case "dig": g.c.c(Integer.parseInt(w[2]), Integer.parseInt(w[3]), Integer.parseInt(w[4]), 1); break;
            case "nodig": g.c.a(); break;
            default: throw new IllegalStateException(w[1]);
        }
    }
}
