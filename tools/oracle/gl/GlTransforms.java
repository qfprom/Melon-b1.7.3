import java.nio.*;
import java.util.Random;
import org.lwjgl.BufferUtils;
import org.lwjgl.opengl.*;
import org.lwjgl.util.glu.GLU;
import static org.lwjgl.opengl.GL11.*;

/**
 * What the graphics driver makes of Beta's matrix calls, bit by bit, and where the fixed-function pipeline puts a
 * point: transform feedback writes that down. Needs a card of NVIDIA, no window.
 *
 * Output: "perspective fov aspect far, matrix", "translate|scale|rotate a b c d, matrix before, matrix after" and
 * "point x y z, projection, model view, clip position", all floats as hexadecimal bits.
 */
public class GlTransforms {
    static final int FEEDBACK = NVTransformFeedback.GL_TRANSFORM_FEEDBACK_BUFFER_NV;
    static final Random random = new Random(173);

    static String bits(float... values) {
        StringBuilder s = new StringBuilder();
        for (float v : values) s.append(' ').append(Integer.toHexString(Float.floatToRawIntBits(v)));
        return s.toString();
    }

    static float[] matrix(int which) {
        FloatBuffer f = BufferUtils.createFloatBuffer(16);
        glGetFloat(which, f);
        float[] out = new float[16];
        f.get(out);
        return out;
    }

    static float between(float a, float b) { return a + random.nextFloat() * (b - a); }

    /** One random call on the model view matrix, of the kinds that Beta makes. */
    static String call() {
        float x = between(-30, 30), y = between(-30, 30), z = between(-30, 30), angle = between(-400, 400);
        switch (random.nextInt(6)) {
            case 0, 1 -> { glTranslatef(x, y, z); return "translate" + bits(x, y, z, 0); }
            case 2 -> { x /= 20; y /= 20; z /= 20; glScalef(x, y, z); return "scale" + bits(x, y, z, 0); }
            default -> {
                int axis = random.nextInt(3);
                float a = axis == 0 ? 1 : 0, b = axis == 1 ? 1 : 0, c = axis == 2 ? 1 : 0;
                glRotatef(angle, a, b, c);
                return "rotate" + bits(angle, a, b, c);
            }
        }
    }

    static void point(int feedback) {
        float x = between(-16, 16), y = between(-16, 16), z = between(-16, 16);
        FloatBuffer vertex = BufferUtils.createFloatBuffer(3);
        vertex.put(x).put(y).put(z).flip();
        glVertexPointer(3, 12, vertex);
        glEnableClientState(GL_VERTEX_ARRAY);
        NVTransformFeedback.glBeginTransformFeedbackNV(GL_POINTS);
        glDrawArrays(GL_POINTS, 0, 1);
        NVTransformFeedback.glEndTransformFeedbackNV();
        glDisableClientState(GL_VERTEX_ARRAY);
        ByteBuffer out = BufferUtils.createByteBuffer(16);
        GL15.glGetBufferSubData(FEEDBACK, 0L, out);
        FloatBuffer clip = out.asFloatBuffer();
        System.out.println("point" + bits(x, y, z) + bits(matrix(GL_PROJECTION_MATRIX)) + bits(matrix(GL_MODELVIEW_MATRIX))
            + bits(clip.get(0), clip.get(1), clip.get(2), clip.get(3)));
    }

    public static void main(String[] args) throws Exception {
        Pbuffer buffer = new Pbuffer(16, 16, new PixelFormat().withDepthBits(24), null, null);
        buffer.makeCurrent();
        System.out.println("driver " + glGetString(GL_RENDERER) + ", " + glGetString(GL_VERSION));
        int feedback = GL15.glGenBuffers();
        GL15.glBindBuffer(FEEDBACK, feedback);
        GL15.glBufferData(FEEDBACK, 64L, GL15.GL_STREAM_READ);
        IntBuffer what = BufferUtils.createIntBuffer(3);
        what.put(GL_POSITION).put(4).put(0).flip();
        NVTransformFeedback.glBindBufferBaseNV(FEEDBACK, 0, feedback);
        NVTransformFeedback.glTransformFeedbackAttribsNV(what, NVTransformFeedback.GL_INTERLEAVED_ATTRIBS_NV);
        for (int round = 0; round < 400; round++) {
            float fov = between(5, 110), aspect = between(0.5f, 3), far = 64 << random.nextInt(4);
            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            GLU.gluPerspective(fov, aspect, 0.05f, far);
            System.out.println("perspective" + bits(fov, aspect, far) + bits(matrix(GL_PROJECTION_MATRIX)));
            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();
            for (int step = 0; step < 8; step++) {
                float[] before = matrix(GL_MODELVIEW_MATRIX);
                String call = call();
                System.out.println(call + bits(before) + bits(matrix(GL_MODELVIEW_MATRIX)));
            }
            for (int n = 0; n < 4; n++) point(feedback);
        }
        if (glGetError() != 0) throw new IllegalStateException("GL error");
        buffer.destroy();
    }
}
