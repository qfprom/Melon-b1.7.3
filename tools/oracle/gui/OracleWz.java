/** Stands in for the connection thread: records the address instead of dialling it. */
public class OracleWz {
    final String to;
    public OracleWz(vx screen, net.minecraft.client.Minecraft mc, String host, int port) { to = GuiOracle.enc(host) + ":" + port; }
    public void start() { GuiOracle.log("connect:" + to); }
}
