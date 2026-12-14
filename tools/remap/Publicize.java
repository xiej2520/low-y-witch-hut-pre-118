// Makes every class, and every package-private or protected member, public in a jar. The feather-named
// 1.13.2 jar keeps the obfuscated jar's package-private access across the packages deobfuscation created,
// so outside a mod loader it fails with IllegalAccessError; this is what Loom's runtime does for mods.
// usage: Publicize <in.jar> <out.jar>   (classpath: asm)
import java.io.*;
import java.util.zip.*;
import org.objectweb.asm.*;

public class Publicize {
    static int widen(int access) {
        if ((access & Opcodes.ACC_PRIVATE) != 0) return access;
        return (access & ~Opcodes.ACC_PROTECTED) | Opcodes.ACC_PUBLIC;
    }

    public static void main(String[] a) throws Exception {
        try (ZipInputStream in = new ZipInputStream(new FileInputStream(a[0]));
             ZipOutputStream out = new ZipOutputStream(new FileOutputStream(a[1]))) {
            for (ZipEntry e; (e = in.getNextEntry()) != null; ) {
                byte[] b = in.readAllBytes();
                if (e.getName().endsWith(".class")) {
                    ClassReader r = new ClassReader(b);
                    ClassWriter w = new ClassWriter(0);
                    r.accept(new ClassVisitor(Opcodes.ASM9, w) {
                        public void visit(int v, int acc, String n, String s, String sup, String[] i) { super.visit(v, widen(acc), n, s, sup, i); }
                        public void visitInnerClass(String n, String o, String in, int acc) { super.visitInnerClass(n, o, in, widen(acc)); }
                        public FieldVisitor visitField(int acc, String n, String d, String s, Object v) { return super.visitField(widen(acc), n, d, s, v); }
                        public MethodVisitor visitMethod(int acc, String n, String d, String s, String[] x) { return super.visitMethod(widen(acc), n, d, s, x); }
                    }, 0);
                    b = w.toByteArray();
                }
                out.putNextEntry(new ZipEntry(e.getName()));
                out.write(b);
            }
        }
    }
}
