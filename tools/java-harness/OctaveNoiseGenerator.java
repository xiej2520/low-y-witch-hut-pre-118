
import java.util.Random;

public class OctaveNoiseGenerator extends NoiseGenerator {
	private final SimplexNoiseGenerator[] samplers;
	private final int samplerCount;

	public OctaveNoiseGenerator(Random random, int samplerCount) {
		this.samplerCount = samplerCount;
		this.samplers = new SimplexNoiseGenerator[samplerCount];

		for (int i = 0; i < samplerCount; i++) {
			this.samplers[i] = new SimplexNoiseGenerator(random);
		}
	}

	public double[] getNoise(double[] noise, int x, int y, int z, int sizeX, int sizeY, int sizeZ, double scaleX, double scaleY, double scaleZ) {
		if (noise == null) {
			noise = new double[sizeX * sizeY * sizeZ];
		} else {
			for (int i = 0; i < noise.length; i++) {
				noise[i] = 0.0;
			}
		}

		double d = 1.0;

		for (int j = 0; j < this.samplerCount; j++) {
			double e = x * d * scaleX;
			double f = y * d * scaleY;
			double g = z * d * scaleZ;
			long l = Harness.lfloor(e);
			long m = Harness.lfloor(g);
			e -= l;
			g -= m;
			l %= 16777216L;
			m %= 16777216L;
			e += l;
			g += m;
			this.samplers[j].getNoise(noise, e, f, g, sizeX, sizeY, sizeZ, scaleX * d, scaleY * d, scaleZ * d, d);
			d /= 2.0;
		}

		return noise;
	}

	public double[] getNoise(double[] noise, int x, int y, int z, int sizeZ, double saleX, double scaleZ, double scaleExponent) {
		return this.getNoise(noise, x, 10, y, z, 1, sizeZ, saleX, 1.0, scaleZ);
	}
}
