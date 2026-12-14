
import java.util.Random;

public class SimplexNoiseGenerator extends NoiseGenerator {
	private final int[] permutations = new int[512];
	public double x;
	public double y;
	public double z;
	private static final double[] f_7466302 = new double[]{1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0};
	private static final double[] f_6194789 = new double[]{1.0, 1.0, -1.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0};
	private static final double[] f_8654180 = new double[]{0.0, 0.0, 0.0, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 0.0, 1.0, 0.0, -1.0};
	private static final double[] f_3749051 = new double[]{1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0};
	private static final double[] f_5656716 = new double[]{0.0, 0.0, 0.0, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 0.0, 1.0, 0.0, -1.0};

	public SimplexNoiseGenerator() {
		this(new Random());
	}

	public SimplexNoiseGenerator(Random random) {
		this.x = random.nextDouble() * 256.0;
		this.y = random.nextDouble() * 256.0;
		this.z = random.nextDouble() * 256.0;
		int i = 0;

		while (i < 256) {
			this.permutations[i] = i++;
		}

		for (int ix = 0; ix < 256; ix++) {
			int j = random.nextInt(256 - ix) + ix;
			int k = this.permutations[ix];
			this.permutations[ix] = this.permutations[j];
			this.permutations[j] = k;
			this.permutations[ix + 256] = this.permutations[ix];
		}
	}

	public final double lerp(double delta, double min, double max) {
		return min + delta * (max - min);
	}

	public final double gradient(int hash, double x, double z) {
		int i = hash & 15;
		return f_3749051[i] * x + f_5656716[i] * z;
	}

	public final double gradient(int hash, double x, double y, double z) {
		int i = hash & 15;
		return f_7466302[i] * x + f_6194789[i] * y + f_8654180[i] * z;
	}

	public void getNoise(
		double[] noise, double x, double y, double z, int sizeX, int sizeY, int sizeZ, double scaleX, double scaleY, double scaleZ, double scaleExponent
	) {
		if (sizeY == 1) {
			int i = 0;
			int j = 0;
			int k = 0;
			int l = 0;
			double d = 0.0;
			double e = 0.0;
			int m = 0;
			double f = 1.0 / scaleExponent;

			for (int n = 0; n < sizeX; n++) {
				double g = x + n * scaleX + this.x;
				int o = (int)g;
				if (g < o) {
					o--;
				}

				int p = o & 0xFF;
				g -= o;
				double h = g * g * g * (g * (g * 6.0 - 15.0) + 10.0);

				for (int q = 0; q < sizeZ; q++) {
					double r = z + q * scaleZ + this.z;
					int s = (int)r;
					if (r < s) {
						s--;
					}

					int t = s & 0xFF;
					r -= s;
					double u = r * r * r * (r * (r * 6.0 - 15.0) + 10.0);
					i = this.permutations[p] + 0;
					j = this.permutations[i] + t;
					k = this.permutations[p + 1] + 0;
					l = this.permutations[k] + t;
					d = this.lerp(h, this.gradient(this.permutations[j], g, r), this.gradient(this.permutations[l], g - 1.0, 0.0, r));
					e = this.lerp(h, this.gradient(this.permutations[j + 1], g, 0.0, r - 1.0), this.gradient(this.permutations[l + 1], g - 1.0, 0.0, r - 1.0));
					double v = this.lerp(u, d, e);
					noise[m++] += v * f;
				}
			}
		} else {
			int i = 0;
			double w = 1.0 / scaleExponent;
			int l = -1;
			int aa = 0;
			int ab = 0;
			int ac = 0;
			int ad = 0;
			int m = 0;
			int ae = 0;
			double af = 0.0;
			double g = 0.0;
			double ag = 0.0;
			double h = 0.0;

			for (int q = 0; q < sizeX; q++) {
				double r = x + q * scaleX + this.x;
				int s = (int)r;
				if (r < s) {
					s--;
				}

				int t = s & 0xFF;
				r -= s;
				double u = r * r * r * (r * (r * 6.0 - 15.0) + 10.0);

				for (int ah = 0; ah < sizeZ; ah++) {
					double ai = z + ah * scaleZ + this.z;
					int aj = (int)ai;
					if (ai < aj) {
						aj--;
					}

					int ak = aj & 0xFF;
					ai -= aj;
					double al = ai * ai * ai * (ai * (ai * 6.0 - 15.0) + 10.0);

					for (int am = 0; am < sizeY; am++) {
						double an = y + am * scaleY + this.y;
						int ao = (int)an;
						if (an < ao) {
							ao--;
						}

						int ap = ao & 0xFF;
						an -= ao;
						double aq = an * an * an * (an * (an * 6.0 - 15.0) + 10.0);
						if (am == 0 || ap != l) {
							l = ap;
							aa = this.permutations[t] + ap;
							ab = this.permutations[aa] + ak;
							ac = this.permutations[aa + 1] + ak;
							ad = this.permutations[t + 1] + ap;
							m = this.permutations[ad] + ak;
							ae = this.permutations[ad + 1] + ak;
							af = this.lerp(u, this.gradient(this.permutations[ab], r, an, ai), this.gradient(this.permutations[m], r - 1.0, an, ai));
							g = this.lerp(u, this.gradient(this.permutations[ac], r, an - 1.0, ai), this.gradient(this.permutations[ae], r - 1.0, an - 1.0, ai));
							ag = this.lerp(u, this.gradient(this.permutations[ab + 1], r, an, ai - 1.0), this.gradient(this.permutations[m + 1], r - 1.0, an, ai - 1.0));
							h = this.lerp(u, this.gradient(this.permutations[ac + 1], r, an - 1.0, ai - 1.0), this.gradient(this.permutations[ae + 1], r - 1.0, an - 1.0, ai - 1.0));
						}

						double ar = this.lerp(aq, af, g);
						double as = this.lerp(aq, ag, h);
						double at = this.lerp(al, ar, as);
						noise[i++] += at * w;
					}
				}
			}
		}
	}
}
