import java.awt.datatransfer.*;

/** A clipboard of the harness's own; the computer's clipboard is never read. */
public class OracleToolkit {
    static final Clipboard board = new Clipboard("harness");
    public static OracleToolkit getDefaultToolkit() { return new OracleToolkit(); }
    public Clipboard getSystemClipboard() { return board; }
    static void put(String text) {
        board.setContents(text != null ? new StringSelection(text) : new Transferable() {
            public DataFlavor[] getTransferDataFlavors() { return new DataFlavor[0]; }
            public boolean isDataFlavorSupported(DataFlavor f) { return false; }
            public Object getTransferData(DataFlavor f) { return null; }
        }, null);
    }
}
