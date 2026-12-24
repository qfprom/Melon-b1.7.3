/** Date stand-in: "now" is the harness clock. */
public class OracleDate extends java.util.Date {
    public OracleDate() { super(OracleSys.millis); }
    public OracleDate(long t) { super(t); }
}
