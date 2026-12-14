// Oracle for the 1.13.2 port: calls the real game classes (feather names, from the Ornithe Loom jar).
// usage: Harness113 chunks <seed> <noise|surface|carved|colbiomes|quart>  (reads `cx cz` lines on stdin)
//   -> per chunk `cx cz ` + 65536 classes (A air, X solid, W water, L lava), index (y*16+z)*16+x, after the
//      real OverworldChunkGenerator.generate (noise; surface and bedrock) and the AIR carvers; no
//      structures, no features. Same format as terrain-dump-113 chunks.
// The world is a proxy: seed, world data and sea level, and block/fluid access to the chunk being carved.
// The carver loop is AbstractChunkGenerator.carve copied as is, because the game's version needs a real
// WorldGenRegion; it calls the real carvers.
import java.io.*;
import java.lang.reflect.Field;
import java.lang.reflect.Proxy;
import java.util.BitSet;
import java.util.List;
import java.util.ListIterator;
import net.minecraft.Bootstrap;
import net.minecraft.block.Blocks;
import net.minecraft.block.state.BlockState;
import net.minecraft.util.math.BlockPos;
import net.minecraft.util.math.ChunkPos;
import net.minecraft.util.registry.Registry;
import net.minecraft.world.WorldAccess;
import net.minecraft.world.WorldData;
import net.minecraft.world.biome.Biome;
import net.minecraft.world.biome.source.OverworldBiomeSource;
import net.minecraft.world.biome.source.settings.LayeredBiomeSourceSettings;
import net.minecraft.world.chunk.ProtoChunk;
import net.minecraft.world.chunk.UpgradeData;
import net.minecraft.world.gen.Configuration;
import net.minecraft.world.gen.GenerationStep;
import net.minecraft.world.gen.WorldGenRandom;
import net.minecraft.world.gen.WorldGeneratorType;
import net.minecraft.world.gen.carver.ConfiguredWorldCarver;
import net.minecraft.world.gen.chunk.OverworldChunkGenerator;
import net.minecraft.world.gen.chunk.settings.OverworldGeneratorSettings;
import sun.misc.Unsafe;

public class Harness113 {
    static ProtoChunk current;

    public static void main(String[] a) throws Exception {
        Bootstrap.init();
        Field uf = Unsafe.class.getDeclaredField("theUnsafe");
        uf.setAccessible(true);
        Unsafe unsafe = (Unsafe) uf.get(null);
        long seed = Long.parseLong(a[1]);
        String stage = a[2];

        WorldData data = (WorldData) unsafe.allocateInstance(WorldData.class);
        set(data, "seed", seed);
        set(data, "generatorType", WorldGeneratorType.DEFAULT);
        OverworldGeneratorSettings settings = new OverworldGeneratorSettings();
        OverworldBiomeSource source = new OverworldBiomeSource(new LayeredBiomeSourceSettings().setWorldData(data).setGeneratorOptions(settings));
        WorldAccess world = (WorldAccess) Proxy.newProxyInstance(Harness113.class.getClassLoader(), new Class<?>[] {WorldAccess.class},
            (proxy, m, args) -> {
                switch (m.getName()) {
                    case "getSeed": return seed;
                    case "getData": return data;
                    case "getSeaLevel": return 63;
                    case "getBlockState": return current.getBlockState((BlockPos) args[0]);
                    case "getFluidState": return current.getFluidState((BlockPos) args[0]);
                    case "setBlockState": current.setBlockState((BlockPos) args[0], (BlockState) args[1], false); return true;
                    case "getBiome": return source.getBiome((BlockPos) args[0], null);
                    default: throw new UnsupportedOperationException(m.toString());
                }
            });
        OverworldChunkGenerator gen = new OverworldChunkGenerator(world, source, settings);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        PrintStream out = new PrintStream(new FileOutputStream(FileDescriptor.out), false);
        StringBuilder sb = new StringBuilder(65600);
        for (String line; (line = in.readLine()) != null; ) {
            String[] v = line.trim().split("\\s+");
            int cx = Integer.parseInt(v[0]), cz = Integer.parseInt(v[1]);
            if (stage.equals("quart")) {
                Biome[] q = source.getNoiseBiomes(cx * 4 - 2, cz * 4 - 2, 9, 9);
                for (int i = 0; i < 81; i++)
                    out.println((cx * 4 - 2 + i % 9) + " " + (cz * 4 - 2 + i / 9) + " " + Registry.BIOME.getId(q[i]));
                continue;
            }
            if (stage.equals("colbiomes")) {
                for (int z = 0; z < 16; z++)
                    for (int x = 0; x < 16; x++) {
                        int bx = cx * 16 + x, bz = cz * 16 + z;
                        out.println(bx + " " + bz + " " + Registry.BIOME.getId(source.getBiome(new BlockPos(bx, 64, bz), null)) + " "
                            + (Biome.FOLIAGE_NOISE.getValue(bx * 0.25, bz * 0.25) > 0 ? 1 : 0));
                    }
                continue;
            }
            ProtoChunk c = new ProtoChunk(new ChunkPos(cx, cz), UpgradeData.EMPTY);
            current = c;
            if (stage.equals("noise")) gen.buildTerrain(cx, cz, c);
            else gen.generate(c);
            if (stage.equals("carved")) carve(gen, source, world, seed, c);
            sb.setLength(0);
            sb.append(cx).append(' ').append(cz).append(' ');
            BlockPos.Mutable p = new BlockPos.Mutable();
            for (int y = 0; y < 256; y++)
                for (int z = 0; z < 16; z++)
                    for (int x = 0; x < 16; x++) {
                        BlockState s = c.getBlockState(p.set(x, y, z));
                        sb.append(s.isAir() ? 'A' : s.getBlock() == Blocks.WATER ? 'W' : s.getBlock() == Blocks.LAVA ? 'L' : 'X');
                    }
            out.println(sb);
            out.flush();
        }
    }

    // AbstractChunkGenerator.carve(region, AIR) for the chunk alone.
    static void carve(OverworldChunkGenerator gen, OverworldBiomeSource source, WorldAccess world, long seed, ProtoChunk c) {
        WorldGenRandom random = new WorldGenRandom(seed);
        int j = c.getPos().x, k = c.getPos().z;
        BitSet bitSet = c.getCarvingMask(GenerationStep.Carving.AIR);
        for (int l = j - 8; l <= j + 8; l++) {
            for (int m = k - 8; m <= k + 8; m++) {
                List<ConfiguredWorldCarver<?>> list = source.getBiome(new BlockPos(l * 16, 0, m * 16), null).getCarvers(GenerationStep.Carving.AIR);
                ListIterator<ConfiguredWorldCarver<?>> it = list.listIterator();
                while (it.hasNext()) {
                    int n = it.nextIndex();
                    ConfiguredWorldCarver<?> carver = it.next();
                    random.setLargeFeatureSeed(seed + n, l, m);
                    if (carver.isStartChunk(world, random, l, m, Configuration.NONE)) {
                        carver.carve(world, random, l, m, j, k, bitSet, Configuration.NONE);
                    }
                }
            }
        }
    }

    static void set(Object o, String field, Object value) throws Exception {
        Field f = o.getClass().getDeclaredField(field);
        f.setAccessible(true);
        f.set(o, value);
    }
}
