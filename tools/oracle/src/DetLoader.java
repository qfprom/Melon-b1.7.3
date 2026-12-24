import java.io.*;
import java.lang.classfile.*;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.constant.*;
import java.nio.file.*;
import java.util.*;

/**
 * Runs an oracle with every unseeded random source in the game made repeatable.
 *
 * `new Random()` becomes `new Random(Det.seed())` and `Math.random()` becomes `Det.random()`, so a case
 * replays exactly. Nothing else in the game's bytecode changes.
 *
 * Usage: java -cp jar;out DetLoader MainClass [args]
 */
public class DetLoader extends ClassLoader {
    private static final ClassDesc RANDOM = ClassDesc.of("java.util.Random");
    private static final ClassDesc DET = ClassDesc.of("Det");

    /** Set with -Dstrict=true: also pin down Math.sin and Math.cos. */
    private static final boolean STRICT = Boolean.getBoolean("strict");

    DetLoader(ClassLoader parent) { super(parent); }

    @Override protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
        synchronized (getClassLoadingLock(name)) {
            Class<?> c = findLoadedClass(name);
            if (c != null) return c;
            // Game and oracle classes live in the default package or net.minecraft; the rest is untouched.
            if (name.contains(".") && !name.startsWith("net.minecraft")) return super.loadClass(name, resolve);
            try (InputStream in = getParent().getResourceAsStream(name.replace('.', '/') + ".class")) {
                if (in == null) throw new ClassNotFoundException(name);
                byte[] b = name.equals("Det") ? in.readAllBytes() : rewrite(in.readAllBytes());
                return defineClass(name, b, 0, b.length);
            } catch (IOException e) { throw new ClassNotFoundException(name, e); }
        }
    }

    /** The big tree, the caves and the drawing of items and paintings seed their generators before each use, so whether they draw a seed first cannot be seen. */
    private static final List<String> SEEDED_LATER = List.of("ih", "fv", "bb", "dy");

    private static byte[] rewrite(byte[] in) {
        ClassFile cf = ClassFile.of(ClassFile.StackMapsOption.STACK_MAPS_WHEN_REQUIRED);
        ClassModel cm = cf.parse(in);
        if (SEEDED_LATER.contains(cm.thisClass().asInternalName())) return in;
        return cf.transformClass(cm, ClassTransform.transformingMethodBodies((b, e) -> {
            if (e instanceof InvokeInstruction i) {
                String owner = i.owner().asInternalName(), name = i.name().stringValue(), type = i.type().stringValue();
                if (owner.equals("java/util/Random") && name.equals("<init>") && type.equals("()V")) {
                    b.invokestatic(DET, "seed", MethodTypeDesc.of(ConstantDescs.CD_long));
                    b.invokespecial(RANDOM, "<init>", MethodTypeDesc.of(ConstantDescs.CD_void, ConstantDescs.CD_long));
                    return;
                }
                // Math.sin may differ in the last bit from one JVM to the next; StrictMath.sin may not.
                if (STRICT && owner.equals("java/lang/Math") && (name.equals("sin") || name.equals("cos"))) {
                    b.invokestatic(ClassDesc.of("java.lang.StrictMath"), name, i.typeSymbol());
                    return;
                }
                if (owner.equals("java/lang/Math") && name.equals("random")) {
                    b.invokestatic(DET, "random", MethodTypeDesc.of(ConstantDescs.CD_double));
                    return;
                }
            }
            b.with(e);
        }));
    }

    public static void main(String[] args) throws Exception {
        DetLoader l = new DetLoader(DetLoader.class.getClassLoader());
        Thread.currentThread().setContextClassLoader(l);
        Class<?> c = l.loadClass(args[0], true);
        var m = c.getMethod("main", String[].class);
        m.invoke(null, (Object) Arrays.copyOfRange(args, 1, args.length));
    }
}
