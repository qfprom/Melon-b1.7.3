package trace;

import java.io.*;
import java.lang.classfile.*;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.constant.*;
import java.lang.instrument.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.ProtectionDomain;
import java.util.*;
import java.util.concurrent.ConcurrentHashMap;
import java.util.jar.JarFile;

/**
 * Finds every place in the game that starts a sound, a record or a numbered effect.
 *
 * `java trace.SoundTrace JAR` prints one place per line. As a Java agent (`-javaagent:trace.jar=JAR|FOLDER`) it
 * notes which of those places a run reaches and with which sound names, one file per process in FOLDER.
 *
 * It sits in a package because DetLoader would load a second copy of it otherwise.
 *
 * A place is `class.method(descriptor)#n`: the n-th such call inside that method.
 */
public class SoundTrace {
    /** Descriptor of a call that makes a sound, and how to describe it: which argument is the name or number. */
    private static String kind(String owner, String name, String type) {
        boolean world = owner.equals("fd") || owner.equals("mm");
        return switch (type) {
            case "(Lsn;Ljava/lang/String;FF)V" -> world ? "at entity" : null;
            case "(DDDLjava/lang/String;FF)V" -> world ? "at place" : null;
            case "(Ljava/lang/String;III)V" -> world ? "record" : null;
            case "(Lgs;IIIII)V" -> world ? "effect" : null;
            case "(IIIII)V" -> world && name.equals("e") ? "effect" : null;
            case "(Ljava/lang/String;FF)V" -> owner.equals("yo") ? "interface" : null;
            case "(Ljava/lang/String;FFFFF)V" -> owner.equals("yo") ? "sound system" : null;
            default -> null;
        };
    }

    private static final ClassDesc STRING = ConstantDescs.CD_String, SELF = ClassDesc.of("trace.SoundTrace");
    private static final Set<String> seen = ConcurrentHashMap.newKeySet();
    private static OutputStream out;

    public static void main(String[] args) throws Exception {
        try (JarFile jar = new JarFile(args[0])) {
            for (var entry : Collections.list(jar.entries())) {
                String file = entry.getName();
                if (!file.endsWith(".class") || !ours(file.substring(0, file.length() - 6))) continue;
                ClassModel c = ClassFile.of().parse(jar.getInputStream(entry).readAllBytes());
                for (MethodModel m : c.methods()) {
                    int n = 0;
                    for (CodeElement e : m.code().map(CodeModel::elementList).orElse(List.of())) {
                        if (!(e instanceof InvokeInstruction i)) continue;
                        String kind = kind(i.owner().asInternalName(), i.name().stringValue(), i.type().stringValue());
                        if (kind != null) System.out.println(place(c, m, n++) + "\t" + kind);
                    }
                }
            }
        }
    }

    private static boolean ours(String internalName) {
        return !internalName.contains("/") || internalName.startsWith("net/minecraft");
    }

    private static String place(ClassModel c, MethodModel m, int n) {
        String owner = c.thisClass().asInternalName();
        return owner.substring(owner.lastIndexOf('/') + 1) + "." + m.methodName().stringValue() + m.methodType().stringValue() + "#" + n;
    }

    public static void premain(String args, Instrumentation instrumentation) throws Exception {
        String[] a = args.split("\\|");
        Set<String> game = new HashSet<>();
        try (JarFile jar = new JarFile(a[0])) {
            jar.stream().map(e -> e.getName()).filter(n -> n.endsWith(".class")).forEach(n -> game.add(n.substring(0, n.length() - 6)));
        }
        Files.createDirectories(Path.of(a[1]));
        out = new FileOutputStream(Path.of(a[1], "trace-" + ProcessHandle.current().pid() + "-" + System.nanoTime() + ".tsv").toFile());
        instrumentation.addTransformer(new ClassFileTransformer() {
            @Override public byte[] transform(ClassLoader loader, String name, Class<?> old, ProtectionDomain domain, byte[] code) {
                if (name == null || !ours(name) || !game.contains(name)) return null;
                try {
                    return instrument(code);
                } catch (Throwable t) {
                    // An exception here would vanish and look like a place that is never reached.
                    t.printStackTrace();
                    hit("BROKEN " + name, String.valueOf(t));
                    return null;
                }
            }
        });
    }

    private static byte[] instrument(byte[] code) {
        ClassFile cf = ClassFile.of(ClassFile.StackMapsOption.STACK_MAPS_WHEN_REQUIRED);
        ClassModel c = cf.parse(code);
        boolean[] changed = {false};
        byte[] result = cf.transformClass(c, (cb, ce) -> {
            if (!(ce instanceof MethodModel m) || m.code().isEmpty()) { cb.with(ce); return; }
            int[] n = {0};
            cb.transformMethod(m, MethodTransform.transformingCode((b, e) -> {
                if (e instanceof InvokeInstruction i) {
                    String type = i.type().stringValue();
                    if (kind(i.owner().asInternalName(), i.name().stringValue(), type) != null) {
                        changed[0] = true;
                        List<ClassDesc> params = i.typeSymbol().parameterList();
                        int[] slots = new int[params.size()];
                        for (int p = params.size() - 1; p >= 0; p--) {
                            TypeKind k = TypeKind.from(params.get(p));
                            b.storeLocal(k, slots[p] = b.allocateLocal(k));
                        }
                        b.loadConstant(place(c, m, n[0]++));
                        int told = type.contains("String") ? params.indexOf(STRING) : type.startsWith("(L") ? 1 : 0;
                        if (type.contains("String")) b.aload(slots[told]);
                        else b.iload(slots[told]).invokestatic(STRING, "valueOf", MethodTypeDesc.of(STRING, ConstantDescs.CD_int));
                        b.invokestatic(SELF, "hit", MethodTypeDesc.of(ConstantDescs.CD_void, STRING, STRING));
                        for (int p = 0; p < slots.length; p++) b.loadLocal(TypeKind.from(params.get(p)), slots[p]);
                    }
                }
                b.with(e);
            }));
        });
        return changed[0] ? result : null;
    }

    public static void hit(String place, String name) {
        String line = place + "\t" + name + "\n";
        if (!seen.add(line)) return;
        try {
            synchronized (out) { out.write(line.getBytes(StandardCharsets.UTF_8)); }
        } catch (IOException e) { throw new UncheckedIOException(e); }
    }
}
