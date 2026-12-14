// Remaps an obfuscated Minecraft server jar to Mojang's names, for the Java harnesses of versions that
// have no Mojang-named jar in a Loom cache (1.14.4).
// usage: RemapMojmap <server.jar> <server_mappings.txt (ProGuard, from the version json)> <out.jar>
// classpath: mapping-io, tiny-remapper, asm, asm-commons, asm-tree, asm-analysis, asm-util
import java.nio.file.*;
import net.fabricmc.mappingio.MappingReader;
import net.fabricmc.mappingio.adapter.MappingSourceNsSwitch;
import net.fabricmc.mappingio.tree.MappingTree;
import net.fabricmc.mappingio.tree.MemoryMappingTree;
import net.fabricmc.tinyremapper.IMappingProvider;
import net.fabricmc.tinyremapper.OutputConsumerPath;
import net.fabricmc.tinyremapper.TinyRemapper;

public class RemapMojmap {
    public static void main(String[] a) throws Exception {
        Path in = Paths.get(a[0]), mappings = Paths.get(a[1]), out = Paths.get(a[2]);
        // ProGuard files map named -> obfuscated; flip them so the source namespace is the obfuscated one.
        MemoryMappingTree named = new MemoryMappingTree();
        MappingReader.read(mappings, named);
        MemoryMappingTree tree = new MemoryMappingTree();
        named.accept(new MappingSourceNsSwitch(tree, named.getDstNamespaces().get(0)));
        IMappingProvider provider = acceptor -> {
            for (MappingTree.ClassMapping c : tree.getClasses()) {
                String owner = c.getSrcName();
                acceptor.acceptClass(owner, c.getDstName(0));
                for (MappingTree.FieldMapping f : c.getFields())
                    acceptor.acceptField(new IMappingProvider.Member(owner, f.getSrcName(), f.getSrcDesc()), f.getDstName(0));
                for (MappingTree.MethodMapping m : c.getMethods())
                    acceptor.acceptMethod(new IMappingProvider.Member(owner, m.getSrcName(), m.getSrcDesc()), m.getDstName(0));
            }
        };
        TinyRemapper remapper = TinyRemapper.newRemapper().withMappings(provider).rebuildSourceFilenames(true).build();
        Files.deleteIfExists(out);
        try (OutputConsumerPath consumer = new OutputConsumerPath.Builder(out).build()) {
            consumer.addNonClassFiles(in);
            remapper.readInputs(in);
            remapper.apply(consumer);
        } finally {
            remapper.finish();
        }
    }
}
