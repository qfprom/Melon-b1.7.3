import java.io.*;
import java.lang.classfile.*;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.constant.*;
import java.lang.reflect.InvocationTargetException;
import java.util.*;

/**
 * Loads the real client with its window, keyboard, mouse, clock and randomness replaced (Hidden*.java, CaptureRt).
 * The threads that go online never start. All other bytecode is the jar's own.
 *
 * Usage: java -cp out;jar;lwjgl.jar CaptureLoader MainClass [args]
 */
public class CaptureLoader extends ClassLoader {
    private static final Map<String, String> STAND_INS = Map.of(
        "org/lwjgl/opengl/Display", "HiddenDisplay",
        "org/lwjgl/input/Keyboard", "HiddenKeyboard",
        "org/lwjgl/input/Mouse", "HiddenMouse",
        "org/lwjgl/input/Cursor", "HiddenCursor",
        "org/lwjgl/input/Controllers", "HiddenControllers");
    /** Resource download, session check, and skin download. */
    private static final Set<String> ONLINE = Set.of("cz", "kp", "tj");
    private static final ClassDesc RT = ClassDesc.of("CaptureRt"), RANDOM = ClassDesc.of("java.util.Random"), DATE = ClassDesc.of("java.util.Date");
    private static final MethodTypeDesc TO_LONG = MethodTypeDesc.of(ConstantDescs.CD_long), TO_DOUBLE = MethodTypeDesc.of(ConstantDescs.CD_double);
    private static final MethodTypeDesc TAKES_LONG = MethodTypeDesc.of(ConstantDescs.CD_void, ConstantDescs.CD_long);

    CaptureLoader(ClassLoader parent) { super(parent); }

    @Override protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
        synchronized (getClassLoadingLock(name)) {
            Class<?> c = findLoadedClass(name);
            if (c != null) return c;
            if (name.contains(".") && !name.startsWith("net.minecraft")) return super.loadClass(name, resolve);
            byte[] b = bytes(name);
            if (b == null) throw new ClassNotFoundException(name);
            boolean ours = name.startsWith("Hidden") || name.startsWith("Capture");
            if (!ours) b = rewrite(name, b);
            return defineClass(name, b, 0, b.length);
        }
    }

    private byte[] bytes(String name) throws ClassNotFoundException {
        try (InputStream in = getParent().getResourceAsStream(name.replace('.', '/') + ".class")) {
            return in == null ? null : in.readAllBytes();
        } catch (IOException e) { throw new ClassNotFoundException(name, e); }
    }

    /** Whether a class of the jar descends from `ancestor`, without loading anything. */
    private boolean descends(String name, String ancestor) {
        try {
            while (name != null && !name.contains("/")) {
                if (name.equals(ancestor)) return true;
                byte[] b = bytes(name);
                if (b == null) return false;
                name = ClassFile.of().parse(b).superclass().map(s -> s.asInternalName()).orElse(null);
            }
            return false;
        } catch (ClassNotFoundException e) { return false; }
    }

    /** Renames classes in the constant pool. */
    private static byte[] rename(byte[] in) {
        try {
            DataInputStream d = new DataInputStream(new ByteArrayInputStream(in));
            ByteArrayOutputStream bytes = new ByteArrayOutputStream(in.length);
            DataOutputStream o = new DataOutputStream(bytes);
            o.writeLong(d.readLong());
            int count = d.readUnsignedShort();
            o.writeShort(count);
            for (int n = 1; n < count; n++) {
                int tag = d.readUnsignedByte();
                o.writeByte(tag);
                switch (tag) {
                    case 1 -> {
                        String s = d.readUTF();
                        for (var e : STAND_INS.entrySet())
                            s = s.equals(e.getKey()) ? e.getValue() : s.replace("L" + e.getKey() + ";", "L" + e.getValue() + ";");
                        o.writeUTF(s);
                    }
                    case 5, 6 -> { o.writeLong(d.readLong()); n++; }
                    case 7, 8, 16, 19, 20 -> o.writeShort(d.readUnsignedShort());
                    case 15 -> { o.writeByte(d.readUnsignedByte()); o.writeShort(d.readUnsignedShort()); }
                    default -> o.writeInt(d.readInt());
                }
            }
            d.transferTo(o);
            return bytes.toByteArray();
        } catch (IOException e) { throw new UncheckedIOException(e); }
    }

    private byte[] rewrite(String className, byte[] in) {
        ClassFile cf = ClassFile.of(ClassFile.StackMapsOption.STACK_MAPS_WHEN_REQUIRED);
        ClassModel cm = cf.parse(rename(in));
        boolean particle = className.equals("dn") || descends(className, "xw"), texture = descends(className, "aw");
        return cf.transformClass(cm, ClassTransform.transformingMethodBodies((b, e) -> {
            if (!(e instanceof InvokeInstruction i)) { b.with(e); return; }
            String owner = i.owner().asInternalName(), name = i.name().stringValue(), type = i.type().stringValue();
            switch (owner + "." + name + type) {
                case "java/util/Random.<init>()V" -> {
                    if (className.equals("sn")) b.aload(0).invokestatic(RT, "entitySeed", MethodTypeDesc.of(ConstantDescs.CD_long, ConstantDescs.CD_Object));
                    else b.invokestatic(RT, particle ? "particleSeed" : "seed", TO_LONG);
                    b.invokespecial(RANDOM, "<init>", TAKES_LONG);
                }
                case "java/lang/Math.random()D" -> b.invokestatic(RT, particle ? "particleRandom" : texture ? "textureRandom" : "random", TO_DOUBLE);
                case "java/lang/System.currentTimeMillis()J" -> b.invokestatic(RT, "millis", TO_LONG);
                case "java/lang/System.nanoTime()J" -> b.invokestatic(RT, "nanos", TO_LONG);
                case "java/util/Date.<init>()V" -> b.invokestatic(RT, "millis", TO_LONG).invokespecial(DATE, "<init>", TAKES_LONG);
                // Java 8, which the game runs on, writes "7/15/26 8:00 AM". Newer versions add a comma and a special space.
                case "java/text/SimpleDateFormat.<init>()V" -> b.ldc("M/d/yy h:mm a").invokespecial(ClassDesc.of("java.text.SimpleDateFormat"), "<init>", MethodTypeDesc.of(ConstantDescs.CD_void, ConstantDescs.CD_String));
                case "java/lang/Runtime.maxMemory()J" -> b.pop().invokestatic(RT, "maxMemory", TO_LONG);
                case "java/lang/Runtime.totalMemory()J", "java/lang/Runtime.freeMemory()J" -> b.pop().invokestatic(RT, "noMemory", TO_LONG);
                default -> {
                    if (ONLINE.contains(owner) && name.equals("start") && type.equals("()V")) b.pop();
                    else b.with(e);
                }
            }
        }));
    }

    public static void main(String[] args) throws Throwable {
        CaptureLoader l = new CaptureLoader(CaptureLoader.class.getClassLoader());
        Thread.currentThread().setContextClassLoader(l);
        try {
            l.loadClass(args[0], true).getMethod("main", String[].class).invoke(null, (Object) Arrays.copyOfRange(args, 1, args.length));
        } catch (InvocationTargetException e) { throw e.getCause(); }
    }
}
