import java.nio.ByteBuffer;
import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.*;

/**
 * Takes the place of LWJGL's `Display` in the game's own classes (see CaptureLoader). It draws to a pbuffer.
 *
 * LWJGL creates a pbuffer from two helper windows with style 0x06CA0000, which lacks WS_VISIBLE, and only ever
 * calls ShowWindow with SW_HIDE on them. No call on this path moves the focus, the pointer or the display mode.
 * Never call the real `Display.create`: that one does show a window.
 */
public class HiddenDisplay {
    public static int width = 854, height = 480;
    private static Pbuffer buffer;

    public static void create() throws org.lwjgl.LWJGLException {
        if ((Pbuffer.getCapabilities() & Pbuffer.PBUFFER_SUPPORTED) == 0) throw new org.lwjgl.LWJGLException("no pbuffer support");
        // The game asks for `new PixelFormat()`: at least 8 bits of depth, which every driver answers with 24.
        buffer = new Pbuffer(width, height, new PixelFormat().withDepthBits(24), null, null);
        buffer.makeCurrent();
    }

    /** The picture, top row first, 0xRRGGBB. */
    public static int[] pixels() {
        ByteBuffer b = BufferUtils.createByteBuffer(width * height * 4);
        GL11.glPixelStorei(GL11.GL_PACK_ALIGNMENT, 1);
        GL11.glReadPixels(0, 0, width, height, GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, b);
        int[] out = new int[width * height];
        for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++) {
                int i = ((height - 1 - y) * width + x) * 4;
                out[y * width + x] = (b.get(i) & 255) << 16 | (b.get(i + 1) & 255) << 8 | b.get(i + 2) & 255;
            }
        return out;
    }

    public static void destroy() { if (buffer != null) buffer.destroy(); buffer = null; }
    public static boolean isActive() { return true; }
    public static boolean isCloseRequested() { return false; }
    /** Nothing looks at the picture between frames, and the back buffer has to survive until it is read. */
    public static void update() { }
    /** Only the logo at the start comes through here. With -Dcapture.logo=FILE it is kept. */
    public static void swapBuffers() {
        String to = System.getProperty("capture.logo");
        if (to == null) return;
        try { Capture.save(new java.io.File(to)); }
        catch (java.io.IOException e) { throw new java.io.UncheckedIOException(e); }
    }
    public static void setTitle(String title) { }
    public static void setParent(java.awt.Canvas parent) { }
    public static void setFullscreen(boolean on) { }
    public static void setDisplayMode(DisplayMode mode) { }
    public static DisplayMode getDisplayMode() { return new DisplayMode(width, height); }
    public static DisplayMode getDesktopDisplayMode() { return getDisplayMode(); }
}
