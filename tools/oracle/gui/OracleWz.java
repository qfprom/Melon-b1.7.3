/** Stands in for the connection thread: records the address, and does the real thread's work when the case says so. */
public class OracleWz {
    static wz waiting;
    final String to;
    final wz real;
    public OracleWz(vx screen, net.minecraft.client.Minecraft mc, String host, int port) {
        to = GuiOracle.enc(host) + ":" + port;
        real = new wz(screen, mc, host, port);
    }
    public void start() { GuiOracle.log("connect:" + to); waiting = real; }
}
