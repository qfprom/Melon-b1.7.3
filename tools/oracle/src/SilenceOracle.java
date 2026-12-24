import java.io.OutputStream;
import java.net.ServerSocket;
import java.net.Socket;

// Oracle: when and why Beta's connection ends while the other side says nothing.
// Each input line is a list of seconds at which a keep-alive arrives, "-" for never. "burstN" asks instead how many of
// N packets that are all there each tick handles.
public class SilenceOracle {
    static class Client extends ti {
        volatile String why;
        int packets;
        public boolean c() { return false; }
        public void c(ki packet) { packets++; }
        public void a(String key, Object[] args) { if (why == null) why = args != null && args.length > 0 ? "" + args[0] : key; }
    }

    static String follow(String times) throws Exception {
        ServerSocket listener = new ServerSocket(0);
        Socket server = new Socket("127.0.0.1", listener.getLocalPort());
        Client client = new Client();
        long start = System.nanoTime();
        pf connection = new pf(listener.accept(), "test", client);
        OutputStream out = server.getOutputStream();
        if (times.startsWith("burst")) {
            byte[] time = {4, 0, 0, 0, 0, 0, 0, 0, 0};
            for (int i = Integer.parseInt(times.substring(5)); i > 0; i--) out.write(time);
            out.flush();
            Thread.sleep(1000);
            StringBuilder ticks = new StringBuilder();
            for (int i = 0; i < 5; i++) { client.packets = 0; connection.b(); ticks.append(i > 0 ? "," : "").append(client.packets); }
            return "{\"ticks\":[" + ticks + "]}";
        }
        String[] at = times.equals("-") ? new String[0] : times.split(",");
        int next = 0;
        while (true) {
            double now = (System.nanoTime() - start) / 1e9;
            if (now > 90) return "{\"seconds\":null,\"why\":\"still open\"}";
            for (; next < at.length && Integer.parseInt(at[next]) <= now; next++) out.write(0);
            out.flush();
            connection.b();
            if (client.why != null) return "{\"seconds\":" + now + ",\"why\":\"" + client.why + "\"}";
            Thread.sleep(50);
        }
    }

    public static void main(String[] args) throws Exception {
        java.io.BufferedReader in = new java.io.BufferedReader(new java.io.InputStreamReader(System.in));
        java.util.List<Thread> runs = new java.util.ArrayList<>();
        java.util.List<String[]> results = new java.util.ArrayList<>();
        for (String l; (l = in.readLine()) != null && !l.isEmpty(); ) {
            String times = l;
            String[] result = {null};
            results.add(result);
            Thread t = new Thread(() -> { try { result[0] = follow(times); } catch (Exception e) { result[0] = "{\"why\":\"" + e + "\"}"; } });
            runs.add(t);
            t.start();
        }
        for (Thread t : runs) t.join();
        for (String[] r : results) System.out.println(r[0]);
        System.exit(0);
    }
}
