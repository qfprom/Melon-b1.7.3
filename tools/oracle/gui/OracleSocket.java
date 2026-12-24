import java.io.*;
import java.net.*;

/** A socket whose other end is the case file. No connection is made. */
public class OracleSocket extends Socket {
    static OracleSocket last;
    private byte[] data = new byte[0];
    private int at;
    private boolean ended, closed, waiting;

    public OracleSocket(InetAddress host, int port) throws IOException {
        // The texts Java 8 gives on Windows.
        switch (GuiOracle.str("net", "ok")) {
            case "refused": throw new ConnectException("Connection refused: connect");
            case "timeout": throw new ConnectException("Connection timed out: connect");
            default: last = this;
        }
    }

    synchronized void send(byte[] more, boolean end) {
        byte[] all = new byte[data.length - at + more.length];
        System.arraycopy(data, at, all, 0, data.length - at);
        System.arraycopy(more, 0, all, data.length - at, more.length);
        data = all;
        at = 0;
        ended |= end;
        waiting = false;
        notifyAll();
        // Until the game's reader has taken everything in, or given up.
        long limit = System.currentTimeMillis() + 5000;
        while (!closed && !(waiting && at == data.length)) {
            if (System.currentTimeMillis() > limit) throw new IllegalStateException("reader stuck");
            try { wait(20); } catch (InterruptedException e) { }
        }
    }

    @Override public InputStream getInputStream() {
        return new InputStream() {
            @Override public int read() throws IOException {
                synchronized (OracleSocket.this) {
                    while (at == data.length) {
                        if (closed) throw new SocketException("Socket closed");
                        if (ended) return -1;
                        waiting = true;
                        OracleSocket.this.notifyAll();
                        try { OracleSocket.this.wait(); } catch (InterruptedException e) { }
                    }
                    waiting = false;
                    return data[at++] & 255;
                }
            }
            @Override public int read(byte[] b, int from, int n) throws IOException {
                if (n == 0) return 0;
                int c = read();
                if (c < 0) return -1;
                b[from] = (byte) c;
                return 1;
            }
            @Override public void close() { shut(); }
        };
    }
    @Override public OutputStream getOutputStream() { return OutputStream.nullOutputStream(); }
    @Override public SocketAddress getRemoteSocketAddress() { return null; }
    @Override public void setSoTimeout(int ms) { }
    @Override public void setTrafficClass(int c) { }
    @Override public void close() { shut(); }
    synchronized void shut() { closed = true; notifyAll(); }
}
