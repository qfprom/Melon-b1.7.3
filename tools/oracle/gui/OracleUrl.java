import java.io.*;

/** The login service. Its answer comes from the case; nothing is fetched. */
public class OracleUrl {
    public OracleUrl(String address) { }
    public InputStream openStream() throws IOException {
        String s = GuiOracle.str("auth", "");
        if (s.isEmpty()) throw new FileNotFoundException("http://www.minecraft.net/game/joinserver.jsp");
        return new ByteArrayInputStream(s.getBytes("UTF-8"));
    }
}
