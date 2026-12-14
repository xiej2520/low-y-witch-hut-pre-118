// Oracle for the 1.15.2 port: calls the real game classes (Mojang names).
// usage: Harness115 chunks <seed> <noise|surface|carved|colbiomes|quart>  (reads `cx cz` lines on stdin)
//   -> per chunk `cx cz ` + 65536 classes (A air, X solid, W water, L lava), index (y*16+z)*16+x, after the
//      real fillFromNoise / buildSurfaceAndBedrock / applyCarvers(AIR); no structures (no beardifier), no
//      features. Same format as terrain-dump-113 chunks. `colbiomes`/`quart` print biome ids for debugging.
// The level is a proxy that only answers getSeed, getLevelData (default world type) and getChunk (an
// empty chunk, so no structure adapts the terrain).
import java.io.*;
import java.lang.reflect.Field;
import java.lang.reflect.Proxy;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Registry;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.level.WorldGenRegion;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelAccessor;
import net.minecraft.world.level.LevelType;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeManager;
import net.minecraft.world.level.biome.FuzzyOffsetConstantColumnBiomeZoomer;
import net.minecraft.world.level.biome.OverworldBiomeSource;
import net.minecraft.world.level.biome.OverworldBiomeSourceSettings;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.UpgradeData;
import net.minecraft.world.level.levelgen.GenerationStep;
import net.minecraft.world.level.levelgen.OverworldGeneratorSettings;
import net.minecraft.world.level.levelgen.OverworldLevelSource;
import net.minecraft.world.level.storage.LevelData;
import sun.misc.Unsafe;

public class Harness115 {
    static Unsafe unsafe;

    public static void main(String[] a) throws Exception {
        Bootstrap.bootStrap();
        Field uf = Unsafe.class.getDeclaredField("theUnsafe");
        uf.setAccessible(true);
        unsafe = (Unsafe) uf.get(null);
        long seed = Long.parseLong(a[1]);
        String stage = a[2];

        LevelData levelData = (LevelData) unsafe.allocateInstance(LevelData.class);
        set(levelData, "seed", seed);
        set(levelData, "generator", LevelType.NORMAL);
        LevelAccessor level = (LevelAccessor) Proxy.newProxyInstance(Harness115.class.getClassLoader(), new Class<?>[] {LevelAccessor.class},
            (proxy, m, args) -> {
                switch (m.getName()) {
                    case "getSeed": return seed;
                    case "getLevelData": return levelData;
                    case "getChunk":
                        if (args != null && args.length == 2) return new ProtoChunk(new ChunkPos((int) args[0], (int) args[1]), UpgradeData.EMPTY);
                    default: throw new UnsupportedOperationException(m.toString());
                }
            });
        OverworldGeneratorSettings settings = new OverworldGeneratorSettings();
        OverworldBiomeSource source = new OverworldBiomeSource(new OverworldBiomeSourceSettings(levelData).setGeneratorSettings(settings));
        OverworldLevelSource gen = new OverworldLevelSource(level, source, settings);
        BiomeManager biomeManager = new BiomeManager(source, LevelData.obfuscateSeed(seed), FuzzyOffsetConstantColumnBiomeZoomer.INSTANCE);
        // buildSurfaceAndBedrock only asks the region for getBiome (its BiomeManager) and getSeed.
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
                for (int qz = cz * 4 - 2; qz < cz * 4 + 7; qz++)
                    for (int qx = cx * 4 - 2; qx < cx * 4 + 7; qx++)
                        out.println(qx + " " + qz + " " + Registry.BIOME.getId(source.getNoiseBiome(qx, 0, qz)));
                continue;
            }
            if (stage.equals("colbiomes")) {
                for (int z = 0; z < 16; z++)
                    for (int x = 0; x < 16; x++) {
                        int bx = cx * 16 + x, bz = cz * 16 + z;
                        out.println(bx + " " + bz + " " + Registry.BIOME.getId(biomeManager.getBiome(new BlockPos(bx, 64, bz))) + " "
                            + (Biome.BIOME_INFO_NOISE.getValue(bx * 0.25, bz * 0.25, false) > 0 ? 1 : 0));
                    }
                continue;
            }
            ProtoChunk c = new ProtoChunk(new ChunkPos(cx, cz), UpgradeData.EMPTY);
            gen.createBiomes(c);
            gen.fillFromNoise(level, c);
            if (!stage.equals("noise")) gen.buildSurfaceAndBedrock(region, c);
            if (stage.equals("carved")) gen.applyCarvers(biomeManager, c, GenerationStep.Carving.AIR);
            sb.setLength(0);
            sb.append(cx).append(' ').append(cz).append(' ');
            BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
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

    static void set(Object o, String field, Object value) throws Exception {
        Field f = o.getClass().getDeclaredField(field);
        f.setAccessible(true);
        f.set(o, value);
    }
}
