import java.nio.*;
import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.*;
import static org.lwjgl.opengl.GL11.*;

/**
 * Asks the graphics driver how it lights a face, with the calls Beta uses. It draws into a floating point texture of
 * a pbuffer, so no window opens and no precision is lost. One line per answer: name, input, light.
 */
public class GlLighting {
    static FloatBuffer four(float a, float b, float c, float d) {
        FloatBuffer f = BufferUtils.createFloatBuffer(4);
        f.put(a).put(b).put(c).put(d).flip();
        return f;
    }

    static void lightFrom(float z) { glLight(GL_LIGHT0, GL_POSITION, four(0, 0, z, 0)); }

    /** A face over the whole picture, with its normal in the interleaved layout of Beta's tessellator. */
    static float arrays(int x, int y, int z, boolean inList, float scale) {
        float[][] corners = {{-1, -1}, {1, -1}, {1, 1}, {-1, 1}};
        ByteBuffer data = BufferUtils.createByteBuffer(4 * 32);
        for (int i = 0; i < 4; i++) {
            data.position(i * 32);
            data.putFloat(corners[i][0] / scale).putFloat(corners[i][1] / scale).putFloat(0).putFloat(0).putFloat(0).putInt(-1);
            data.put((byte) x).put((byte) y).put((byte) z).put((byte) 0);
        }
        int list = 0;
        if (inList) glNewList(list = glGenLists(1), GL_COMPILE);
        data.position(24);
        glNormalPointer(32, data);
        data.position(0);
        glVertexPointer(3, 32, data.asFloatBuffer());
        glEnableClientState(GL_NORMAL_ARRAY);
        glEnableClientState(GL_VERTEX_ARRAY);
        glDrawArrays(GL_QUADS, 0, 4);
        glDisableClientState(GL_VERTEX_ARRAY);
        glDisableClientState(GL_NORMAL_ARRAY);
        if (inList) { glEndList(); glCallList(list); glDeleteLists(list, 1); }
        return light();
    }

    static float light() {
        FloatBuffer pixel = BufferUtils.createFloatBuffer(4);
        glReadPixels(2, 2, 1, 1, GL_RGBA, GL_FLOAT, pixel);
        return pixel.get(0);
    }

    public static void main(String[] args) throws Exception {
        Pbuffer buffer = new Pbuffer(16, 16, new PixelFormat().withDepthBits(24), null, null);
        buffer.makeCurrent();
        System.out.println("driver " + glGetString(GL_RENDERER) + ", " + glGetString(GL_VERSION));
        int texture = glGenTextures();
        glBindTexture(GL_TEXTURE_2D, texture);
        glTexImage2D(GL_TEXTURE_2D, 0, GL30.GL_RGBA32F, 16, 16, 0, GL_RGBA, GL_FLOAT, (FloatBuffer) null);
        glBindTexture(GL_TEXTURE_2D, 0);
        GL30.glBindFramebuffer(GL30.GL_FRAMEBUFFER, GL30.glGenFramebuffers());
        GL30.glFramebufferTexture2D(GL30.GL_FRAMEBUFFER, GL30.GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, texture, 0);
        if (GL30.glCheckFramebufferStatus(GL30.GL_FRAMEBUFFER) != GL30.GL_FRAMEBUFFER_COMPLETE) throw new IllegalStateException("no float target");
        glViewport(0, 0, 16, 16);
        glEnable(GL_LIGHTING);
        glEnable(GL_LIGHT0);
        glEnable(GL_COLOR_MATERIAL);
        glColorMaterial(GL_FRONT_AND_BACK, GL_AMBIENT_AND_DIFFUSE);
        glShadeModel(GL_FLAT);
        glLight(GL_LIGHT0, GL_DIFFUSE, four(1, 1, 1, 1));
        glLight(GL_LIGHT0, GL_AMBIENT, four(0, 0, 0, 1));
        glLight(GL_LIGHT0, GL_SPECULAR, four(0, 0, 0, 1));
        glLightModel(GL_LIGHT_MODEL_AMBIENT, four(0, 0, 0, 1));
        for (int b = -128; b < 128; b++) {
            // Two lights in turn, because each shows only one sign.
            for (int side = -1; side <= 1; side += 2) {
                lightFrom(side);
                System.out.println("array " + b + " " + side + " " + arrays(0, 0, b, false, 1));
                System.out.println("list " + b + " " + side + " " + arrays(0, 0, b, true, 1));
            }
        }
        lightFrom(1);
        for (float scale : new float[]{0.75f, 1, 4}) for (int mode = 0; mode < 4; mode++) {
            glPushMatrix();
            glScalef(scale, scale, scale);
            if ((mode & 1) != 0) glEnable(GL12.GL_RESCALE_NORMAL);
            if ((mode & 2) != 0) glEnable(GL_NORMALIZE);
            System.out.println("scale " + scale + " " + mode + " " + arrays(80, 0, 60, false, scale));
            glDisable(GL12.GL_RESCALE_NORMAL);
            glDisable(GL_NORMALIZE);
            glPopMatrix();
        }
        if (glGetError() != 0) throw new IllegalStateException("GL error");
        buffer.destroy();
    }
}
