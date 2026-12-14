// Oracle for the 1.17.1 port: calls the real game classes (Mojang names).
// usage: Harness117 biomes
//        Harness117 columns <seed> <x0> <z0> <w> <d>   -> per column: x z topNonAirY isWater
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

public class Harness117 {
    public static void main(String[] a) {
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

    static String name(BlockState s) { return Registry.BLOCK.getKey(s.getBlock()).getPath(); }
}
