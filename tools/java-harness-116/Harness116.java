// Oracle for the 1.16.5 port: calls the real game classes (Mojang names).
// usage: Harness116 chunks <seed> <noise|surface|carved|colbiomes|quart>  (reads `cx cz` lines on stdin)
//   -> per chunk `cx cz ` + 65536 classes (A air, X solid, W water, L lava), index (y*16+z)*16+x, after the
//      real fillFromNoise / buildSurfaceAndBedrock / applyCarvers(AIR); no structures (no beardifier), no
//      features. Same format as terrain-dump-117 chunks. `colbiomes`/`quart` print biome ids for debugging.
import java.io.*;
import java.lang.reflect.Field;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.SectionPos;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.level.WorldGenRegion;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.StructureFeatureManager;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeManager;
import net.minecraft.world.level.biome.FuzzyOffsetConstantColumnBiomeZoomer;
import net.minecraft.world.level.biome.OverworldBiomeSource;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.UpgradeData;
import net.minecraft.world.level.levelgen.GenerationStep;
import net.minecraft.world.level.levelgen.NoiseBasedChunkGenerator;
import net.minecraft.world.level.levelgen.NoiseGeneratorSettings;
import net.minecraft.world.level.levelgen.feature.StructureFeature;
import net.minecraft.world.level.levelgen.structure.StructureStart;
import sun.misc.Unsafe;

public class Harness116 {
    public static void main(String[] a) throws Exception {
        Bootstrap.bootStrap();
        RegistryAccess.RegistryHolder access = RegistryAccess.builtin();
        Registry<Biome> biomes = access.registryOrThrow(Registry.BIOME_REGISTRY);
        long seed = Long.parseLong(a[1]);
        String stage = a[2];
        OverworldBiomeSource source = new OverworldBiomeSource(seed, false, false, biomes);
        NoiseGeneratorSettings settings = access.registryOrThrow(Registry.NOISE_GENERATOR_SETTINGS_REGISTRY).get(NoiseGeneratorSettings.OVERWORLD);
        NoiseBasedChunkGenerator gen = new NoiseBasedChunkGenerator(source, seed, () -> settings);
        StructureFeatureManager noStructures = new StructureFeatureManager(null, null) {
            @Override
            public Stream<? extends StructureStart<?>> startsForFeature(SectionPos p, StructureFeature<?> f) { return Stream.empty(); }
        };
        BiomeManager biomeManager = new BiomeManager(source, BiomeManager.obfuscateSeed(seed), FuzzyOffsetConstantColumnBiomeZoomer.INSTANCE);
        // buildSurfaceAndBedrock only asks the region for getBiome (its BiomeManager) and getSeed.
        Field uf = Unsafe.class.getDeclaredField("theUnsafe");
        uf.setAccessible(true);
        Unsafe unsafe = (Unsafe) uf.get(null);
        WorldGenRegion region = (WorldGenRegion) unsafe.allocateInstance(WorldGenRegion.class);
        set(region, "biomeManager", biomeManager);
        set(region, "seed", seed);
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        PrintStream out = new PrintStream(new FileOutputStream(FileDescriptor.out), false);
        StringBuilder sb = new StringBuilder(65600);
        for (String line; (line = in.readLine()) != null; ) {
            String[] v = line.trim().split("\\s+");
            int cx = Integer.parseInt(v[0]), cz = Integer.parseInt(v[1]);
            if (stage.equals("quart")) {
                for (int qz = cz * 4 - 2; qz < cz * 4 + 6; qz++)
                    for (int qx = cx * 4 - 2; qx < cx * 4 + 6; qx++)
                        out.println(qx + " " + qz + " " + biomes.getId(source.getNoiseBiome(qx, 0, qz)));
                continue;
            }
            if (stage.equals("colbiomes")) {
                for (int z = 0; z < 16; z++)
                    for (int x = 0; x < 16; x++) {
                        int bx = cx * 16 + x, bz = cz * 16 + z;
                        out.println(bx + " " + bz + " " + biomes.getId(biomeManager.getBiome(new BlockPos(bx, 64, bz))) + " "
                            + (Biome.BIOME_INFO_NOISE.getValue(bx * 0.25, bz * 0.25, false) > 0 ? 1 : 0));
                    }
                continue;
            }
            ProtoChunk c = new ProtoChunk(new ChunkPos(cx, cz), UpgradeData.EMPTY);
            gen.createBiomes(biomes, c);
            gen.fillFromNoise(null, noStructures, c);
            if (!stage.equals("noise")) gen.buildSurfaceAndBedrock(region, c);
            if (stage.equals("carved")) gen.applyCarvers(seed, biomeManager, c, GenerationStep.Carving.AIR);
            sb.setLength(0);
            sb.append(cx).append(' ').append(cz).append(' ');
            BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
            for (int y = 0; y < 256; y++)
                for (int z = 0; z < 16; z++)
                    for (int x = 0; x < 16; x++) {
                        BlockState s = c.getBlockState(p.set(x, y, z));
                        sb.append(s.isAir() ? 'A' : s.is(Blocks.WATER) ? 'W' : s.is(Blocks.LAVA) ? 'L' : 'X');
                    }
            out.println(sb);
            out.flush();
        }
    }

    static void set(Object o, String field, Object value) throws Exception {
        Field f = o.getClass().getDeclaredField(field);
        f.setAccessible(true);
        f.set(o, value);
    }
}
