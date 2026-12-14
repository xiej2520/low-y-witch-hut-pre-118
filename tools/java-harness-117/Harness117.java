// Oracle for the 1.17.1 port: calls the real game classes (Mojang names).
// usage: Harness117 biomes
//        Harness117 columns <seed> <x0> <z0> <w> <d>   -> per column: x z topNonAirY isWater
//        Harness117 chunks <seed> <noise|surface|carved|liquid>  (reads `cx cz` lines on stdin)
//          -> per chunk `cx cz ` + 65536 classes (A air, X solid, W water, L lava), index (y*16+z)*16+x,
//             after the real fillFromNoise / buildSurfaceAndBedrock / applyCarvers(AIR); no structures
//             (no beardifier), no features. Same format as terrain-dump-117 chunks.
import net.minecraft.SharedConstants;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.data.BuiltinRegistries;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.NoiseColumn;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.OverworldBiomeSource;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.NoiseBasedChunkGenerator;
import net.minecraft.world.level.levelgen.NoiseGeneratorSettings;
import net.minecraft.world.level.levelgen.surfacebuilders.SurfaceBuilderConfiguration;
import net.minecraft.core.BlockPos;
import net.minecraft.core.SectionPos;
import net.minecraft.server.level.WorldGenRegion;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.StructureFeatureManager;
import net.minecraft.world.level.biome.BiomeManager;
import net.minecraft.world.level.biome.FuzzyOffsetConstantColumnBiomeZoomer;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.UpgradeData;
import net.minecraft.world.level.levelgen.GenerationStep;
import net.minecraft.world.level.levelgen.feature.StructureFeature;
import net.minecraft.world.level.levelgen.structure.StructureStart;
import java.io.*;
import java.lang.reflect.Field;
import java.util.stream.Stream;
import sun.misc.Unsafe;

public class Harness117 {
    public static void main(String[] a) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        RegistryAccess.RegistryHolder access = RegistryAccess.builtin();
        Registry<Biome> biomes = access.registryOrThrow(Registry.BIOME_REGISTRY);
        if (a[0].equals("biomes")) {
            for (Biome b : biomes) {
                SurfaceBuilderConfiguration c = b.getGenerationSettings().getSurfaceBuilderConfig();
                System.out.println(biomes.getId(b) + " " + biomes.getKey(b).getPath() + " " + b.getDepth() + " " + b.getScale() + " "
                    + b.getBiomeCategory().getName() + " "
                    + Registry.SURFACE_BUILDER.getKey(b.getGenerationSettings().getSurfaceBuilder().get().surfaceBuilder).getPath() + " "
                    + name(c.getTopMaterial()) + " " + name(c.getUnderMaterial()) + " " + name(c.getUnderwaterMaterial()) + " "
                    + b.getBaseTemperature());
            }
            return;
        }
        if (a[0].equals("chunks")) {
            chunks(access, biomes, Long.parseLong(a[1]), a[2]);
            return;
        }
        long seed = Long.parseLong(a[1]);
        int x0 = Integer.parseInt(a[2]), z0 = Integer.parseInt(a[3]), w = Integer.parseInt(a[4]), d = Integer.parseInt(a[5]);
        OverworldBiomeSource source = new OverworldBiomeSource(seed, false, false, biomes);
        NoiseGeneratorSettings settings = access.registryOrThrow(Registry.NOISE_GENERATOR_SETTINGS_REGISTRY).get(NoiseGeneratorSettings.OVERWORLD);
        NoiseBasedChunkGenerator gen = new NoiseBasedChunkGenerator(source, seed, () -> settings);
        LevelHeightAccessor h = new LevelHeightAccessor() {
            public int getHeight() { return 256; }
            public int getMinBuildHeight() { return 0; }
        };
        for (int z = z0; z < z0 + d; z++) {
            for (int x = x0; x < x0 + w; x++) {
                NoiseColumn col = gen.getBaseColumn(x, z, h);
                int top = -1; boolean water = false;
                for (int y = 255; y >= 0; y--) {
                    BlockState s = col.getBlockState(new BlockPos(x, y, z));
                    if (!s.isAir()) { top = y; water = s.is(Blocks.WATER); break; }
                }
                System.out.println(x + " " + z + " " + top + " " + (water ? 1 : 0));
            }
        }
    }

    static void chunks(RegistryAccess access, Registry<Biome> biomes, long seed, String stage) throws Exception {
        OverworldBiomeSource source = new OverworldBiomeSource(seed, false, false, biomes);
        NoiseGeneratorSettings settings = access.registryOrThrow(Registry.NOISE_GENERATOR_SETTINGS_REGISTRY).get(NoiseGeneratorSettings.OVERWORLD);
        NoiseBasedChunkGenerator gen = new NoiseBasedChunkGenerator(source, seed, () -> settings);
        LevelHeightAccessor h = new LevelHeightAccessor() {
            public int getHeight() { return 256; }
            public int getMinBuildHeight() { return 0; }
        };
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
            ProtoChunk c = new ProtoChunk(new ChunkPos(cx, cz), UpgradeData.EMPTY, h);
            gen.createBiomes(biomes, c);
            gen.fillFromNoise(Runnable::run, noStructures, c).join();
            if (!stage.equals("noise")) gen.buildSurfaceAndBedrock(region, c);
            if (stage.equals("carved") || stage.equals("liquid")) gen.applyCarvers(seed, biomeManager, c, GenerationStep.Carving.AIR);
            if (stage.equals("liquid")) gen.applyCarvers(seed, biomeManager, c, GenerationStep.Carving.LIQUID);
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

    static String name(BlockState s) { return Registry.BLOCK.getKey(s.getBlock()).getPath(); }
}
