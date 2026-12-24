/** Name lookup without a network. */
public class OracleInet {
    public static java.net.InetAddress getByName(String host) throws java.net.UnknownHostException {
        if (GuiOracle.str("net", "ok").equals("unknown")) throw new java.net.UnknownHostException(host);
        return java.net.InetAddress.getLoopbackAddress();
    }
}
