import java.util.*;
public class Harness {
    static float[] D = new float[256], S = new float[256];
    static {
        Arrays.fill(D, 0.1F); Arrays.fill(S, 0.2F);
        D[0] = -1.0F; S[0] = 0.1F;
        D[1] = 0.125F; S[1] = 0.05F;
        D[2] = 0.125F; S[2] = 0.05F;
        D[3] = 1.0F; S[3] = 0.5F;
        D[4] = 0.1F; S[4] = 0.2F;
        D[5] = 0.2F; S[5] = 0.2F;
        D[6] = -0.2F; S[6] = 0.1F;
        D[7] = -0.5F; S[7] = 0.0F;
        D[8] = 0.1F; S[8] = 0.2F;
        D[9] = 0.1F; S[9] = 0.2F;
        D[10] = -1.0F; S[10] = 0.1F;
        D[11] = -0.5F; S[11] = 0.0F;
        D[12] = 0.125F; S[12] = 0.05F;
        D[13] = 0.45F; S[13] = 0.3F;
        D[14] = 0.2F; S[14] = 0.3F;
        D[15] = 0.0F; S[15] = 0.025F;
        D[16] = 0.0F; S[16] = 0.025F;
        D[17] = 0.45F; S[17] = 0.3F;
        D[18] = 0.45F; S[18] = 0.3F;
        D[19] = 0.45F; S[19] = 0.3F;
        D[20] = 0.8F; S[20] = 0.3F;
        D[21] = 0.1F; S[21] = 0.2F;
        D[22] = 0.45F; S[22] = 0.3F;
        D[23] = 0.1F; S[23] = 0.2F;
        D[24] = -1.8F; S[24] = 0.1F;
        D[25] = 0.1F; S[25] = 0.8F;
        D[26] = 0.0F; S[26] = 0.025F;
        D[27] = 0.1F; S[27] = 0.2F;
        D[28] = 0.45F; S[28] = 0.3F;
        D[29] = 0.1F; S[29] = 0.2F;
        D[30] = 0.2F; S[30] = 0.2F;
        D[31] = 0.45F; S[31] = 0.3F;
        D[32] = 0.2F; S[32] = 0.2F;
        D[33] = 0.45F; S[33] = 0.3F;
        D[34] = 1.0F; S[34] = 0.5F;
        D[35] = 0.125F; S[35] = 0.05F;
        D[36] = 1.5F; S[36] = 0.025F;
        D[37] = 0.1F; S[37] = 0.2F;
        D[38] = 1.5F; S[38] = 0.025F;
        D[39] = 1.5F; S[39] = 0.025F;
        D[127] = 0.1F; S[127] = 0.2F;
        D[129] = 0.125F; S[129] = 0.05F;
        D[130] = 0.225F; S[130] = 0.25F;
        D[131] = 1.0F; S[131] = 0.5F;
        D[132] = 0.1F; S[132] = 0.4F;
        D[133] = 0.3F; S[133] = 0.4F;
        D[134] = -0.1F; S[134] = 0.3F;
        D[140] = 0.425F; S[140] = 0.45000002F;
        D[149] = 0.2F; S[149] = 0.4F;
        D[151] = 0.2F; S[151] = 0.4F;
        D[155] = 0.2F; S[155] = 0.4F;
        D[156] = 0.55F; S[156] = 0.5F;
        D[157] = 0.2F; S[157] = 0.4F;
        D[158] = 0.3F; S[158] = 0.4F;
        D[160] = 0.2F; S[160] = 0.2F;
        D[161] = 0.2F; S[161] = 0.2F;
        D[162] = 1.0F; S[162] = 0.5F;
        D[163] = 0.3625F; S[163] = 1.225F;
        D[164] = 1.05F; S[164] = 1.2125001F;
        D[165] = 0.1F; S[165] = 0.2F;
        D[166] = 0.45F; S[166] = 0.3F;
        D[167] = 0.45F; S[167] = 0.3F;
    }
    static final float O_coordinateScale = 684.412F, O_heightScale = 684.412F, O_upperLimitScale = 512.0F, O_lowerLimitScale = 512.0F,
        O_depthNoiseScaleX = 200.0F, O_depthNoiseScaleZ = 200.0F, O_depthNoiseScaleExponent = 0.5F, O_mainNoiseScaleX = 80.0F,
        O_mainNoiseScaleY = 160.0F, O_mainNoiseScaleZ = 80.0F, O_baseSize = 8.5F, O_stretchY = 12.0F, O_biomeDepthWeight = 1.0F,
        O_biomeDepthOffset = 0.0F, O_biomeScaleWeight = 1.0F, O_biomeScaleOffset = 0.0F;
    public static long lfloor(double x) { long l = (long)x; return x < l ? l - 1L : l; }
    static double clampedLerp(double min, double max, double delta) { return delta < 0.0 ? min : delta > 1.0 ? max : min + (max - min) * delta; }
    static float sqrt(float f) { return (float)Math.sqrt(f); }
    OctaveNoiseGenerator minLimitPerlinNoise, maxLimitPerlinNoise, mainPerlinNoise, depthNoise;
    double[] heightMap = new double[825];
    float[] biomeWeights = new float[25];
    int[] biomes;
    double[] mainNoiseBuffer, minLimitNoiseBuffer, maxLimitNoiseBuffer, depthNoiseBuffer;
    Harness(long seed, int[] biomes) {
        Random random = new Random(seed);
        minLimitPerlinNoise = new OctaveNoiseGenerator(random, 16);
        maxLimitPerlinNoise = new OctaveNoiseGenerator(random, 16);
        mainPerlinNoise = new OctaveNoiseGenerator(random, 8);
        new OctaveNoiseGenerator(random, 4); // stands in for PerlinNoiseGenerator(random, 4): same RNG use
        new OctaveNoiseGenerator(random, 10);
        depthNoise = new OctaveNoiseGenerator(random, 16);
        for (int i = -2; i <= 2; i++) for (int j = -2; j <= 2; j++) biomeWeights[i + 2 + (j + 2) * 5] = 10.0F / sqrt(i * i + j * j + 0.2F);
        this.biomes = biomes;
    }
	private void populateHeightMap(int x, int y, int z) {
		this.depthNoiseBuffer = this.depthNoise
			.getNoise(this.depthNoiseBuffer, x, z, 5, 5, O_depthNoiseScaleX, O_depthNoiseScaleZ, O_depthNoiseScaleExponent);
		float f = O_coordinateScale;
		float g = O_heightScale;
		this.mainNoiseBuffer = this.mainPerlinNoise
			.getNoise(this.mainNoiseBuffer, x, y, z, 5, 33, 5, f / O_mainNoiseScaleX, g / O_mainNoiseScaleY, f / O_mainNoiseScaleZ);
		this.minLimitNoiseBuffer = this.minLimitPerlinNoise.getNoise(this.minLimitNoiseBuffer, x, y, z, 5, 33, 5, f, g, f);
		this.maxLimitNoiseBuffer = this.maxLimitPerlinNoise.getNoise(this.maxLimitNoiseBuffer, x, y, z, 5, 33, 5, f, g, f);
		int i = 0;
		int j = 0;

		for (int k = 0; k < 5; k++) {
			for (int l = 0; l < 5; l++) {
				float h = 0.0F;
				float m = 0.0F;
				float n = 0.0F;
				int o = 2;
				int biome = this.biomes[k + 2 + (l + 2) * 10];

				for (int p = -2; p <= 2; p++) {
					for (int q = -2; q <= 2; q++) {
						int biome2 = this.biomes[k + p + 2 + (l + q + 2) * 10];
						float r = O_biomeDepthOffset + D[biome2] * O_biomeDepthWeight;
						float s = O_biomeScaleOffset + S[biome2] * O_biomeScaleWeight;
						if (false && r > 0.0F) {
							r = 1.0F + r * 2.0F;
							s = 1.0F + s * 4.0F;
						}

						float t = this.biomeWeights[p + 2 + (q + 2) * 5] / (r + 2.0F);
						if (D[biome2] > D[biome]) {
							t /= 2.0F;
						}

						h += s * t;
						m += r * t;
						n += t;
					}
				}

				h /= n;
				m /= n;
				h = h * 0.9F + 0.1F;
				m = (m * 4.0F - 1.0F) / 8.0F;
				double d = this.depthNoiseBuffer[j] / 8000.0;
				if (d < 0.0) {
					d = -d * 0.3;
				}

				d = d * 3.0 - 2.0;
				if (d < 0.0) {
					d /= 2.0;
					if (d < -1.0) {
						d = -1.0;
					}

					d /= 1.4;
					d /= 2.0;
				} else {
					if (d > 1.0) {
						d = 1.0;
					}

					d /= 8.0;
				}

				j++;
				double e = m;
				double u = h;
				e += d * 0.2;
				e = e * O_baseSize / 8.0;
				double v = O_baseSize + e * 4.0;

				for (int w = 0; w < 33; w++) {
					double aa = (w - v) * O_stretchY * 128.0 / 256.0 / u;
					if (aa < 0.0) {
						aa *= 4.0;
					}

					double ab = this.minLimitNoiseBuffer[i] / O_lowerLimitScale;
					double ac = this.maxLimitNoiseBuffer[i] / O_upperLimitScale;
					double ad = (this.mainNoiseBuffer[i] / 10.0 + 1.0) / 2.0;
					double ae = clampedLerp(ab, ac, ad) - aa;
					if (w > 29) {
						double af = (w - 29) / 3.0F;
						ae = ae * (1.0 - af) + -10.0 * af;
					}

					this.heightMap[i] = ae;
					i++;
				}
			}
		}
	}


    public static void main(String[] a) {
        Scanner sc = new Scanner(System.in);
        long seed = Long.parseLong(a[0]); int cx = Integer.parseInt(a[1]), cz = Integer.parseInt(a[2]);
        int[] b = new int[100]; for (int i = 0; i < 100; i++) b[i] = sc.nextInt();
        Harness h = new Harness(seed, b);
        h.populateHeightMap(cx * 4, 0, cz * 4);
        for (double v : h.heightMap) System.out.println(v);
    }
}
