import java.io.*;
import java.net.ServerSocket;
import java.util.*;

/**
 * Plays the script of test_remote_parity.py with the game's own client handler, world, controller and player on a
 * server. Reads the script from standard input: P is a packet that comes in this tick, A something the player does, T
 * the end of a tick. The first tick holds the login and the land, the second the player's place. Both show nothing.
 * Output per tick: O for each packet that the client sends, apart from its steps, then S for what it has in the world.
 */
public class RemoteOracle {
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
    }

    static class Game extends SessionOracle.Game {
        /** The screen that waits for the terrain, while it is open. */
        gg waiting;
        @Override public void a(da screen) {
            if (screen == null || screen instanceof gg) waiting = (gg) screen;
        }
    }

    static String bits(double... values) {
        StringBuilder sb = new StringBuilder();
        for (double v : values) sb.append(sb.length() > 0 ? "," : "").append(Long.toHexString(Double.doubleToLongBits(v)));
        return sb.toString();
    }

    static String show(iz s) { return s == null ? "-" : s.c + "x" + s.a + ":" + s.i(); }

    static String state(SessionOracle.Game g) throws Exception {
        dc h = g.h;
        StringBuilder sb = new StringBuilder("window=");
        TreeSet<Integer> maps = new TreeSet<>();
        for (int i = 0; i < h.e.e.size(); i++) {
            iz s = h.e.b(i).a();
            sb.append(i > 0 ? "," : "").append(show(s));
            if (s != null && s.c == 358) maps.add(s.i());
        }
        sb.append(" cursor=" + show(h.c.i()) + " me=" + bits(h.aM, h.aN, h.aO, h.aJ, h.aK, h.aL, h.bl, h.bm, h.bn));
        if (h.c.i() != null && h.c.i().c == 358) maps.add(h.c.i().i());
        for (int id : maps) {
            iu map = (iu) g.f.a(iu.class, "map_" + id);
            sb.append(" map" + id + "=" + (map == null ? "-" : map.b + "," + map.c + "," + map.d + "," + map.e));
        }
        TreeMap<Integer, sn> seen = new TreeMap<>();
        for (Object o : g.f.b) if (o != h && !((sn) o).be) seen.put(((sn) o).aD, (sn) o);
        for (sn e : seen.values()) {
            sb.append(" e" + e.aD + "=" + (e instanceof xz ? "Player" : jc.b(e)) + ","
                + bits(e.aM, e.aN, e.aO, e.aJ, e.aK, e.aL, e.bl, e.bm, e.bn) + ","
                + Integer.toHexString(Float.floatToIntBits(e.aS)) + "," + Integer.toHexString(Float.floatToIntBits(e.aT)));
        }
        for (int i = 0; i < 16 * 16; i++)
            for (int y = 60; y < 80; y++) {
                int id = g.f.a(i >> 4, y, i & 15);
                if (id != 0) sb.append(" b" + (i >> 4) + "," + y + "," + (i & 15) + "=" + id + ":" + g.f.e(i >> 4, y, i & 15));
            }
        return sb.toString();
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
        List<String[]> acts = new ArrayList<>();
        for (String line = in.readLine(); line != null; line = in.readLine()) {
            String[] w = line.split(" ");
            if (w[0].equals("P")) {
                net.script.add(ki.a(new DataInputStream(new ByteArrayInputStream(ClientOracle.unhex(w[1]))), false));
            } else if (w[0].equals("A")) {
                acts.add(w);
            } else {
                // The order of Minecraft.k: the hands, what the player does, and then the world, even if it came just now.
                if (g.f != null) g.c.c();
                for (String[] a : acts) act(g, a);
                acts.clear();
                gg waiting = ((Game) g).waiting;
                if (g.f == null) net.a();
                else if (waiting != null) waiting.a();
                if (g.f != null) {
                    g.f.q = 3;
                    g.f.g();
                    g.f.l();
                }
                if (tick > 1) {
                    for (ki p : net.sent) {
                        if (p instanceof lz || p instanceof ig) continue;
                        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                        ki.a(p, new DataOutputStream(bytes));
                        StringBuilder sb = new StringBuilder("O ");
                        for (byte b : bytes.toByteArray()) sb.append(String.format("%02x", b));
                        OUT.println(sb);
                    }
                    OUT.println("S " + state(g));
                }
                net.sent.clear();
                tick++;
                OUT.println("T");
            }
        }
    }

    static void act(SessionOracle.Game g, String[] w) {
        switch (w[1]) {
            case "slot": g.hold(Integer.parseInt(w[2])); break;
            case "click": g.click(Integer.parseInt(w[2]), Integer.parseInt(w[3]), Boolean.parseBoolean(w[4])); break;
            case "swing": g.h.J(); break;
            default: throw new IllegalStateException(w[1]);
        }
    }
}
