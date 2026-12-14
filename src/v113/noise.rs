//! 1.17.1 noise: `ImprovedNoise`, `PerlinNoise`, `BlendedNoise`, `SimplexNoise`, `PerlinSimplexNoise`.

use crate::jrand::JRand;

/// `Mth.floor(double)`.
#[inline]
pub fn floor(v: f64) -> i32 {
    let i = v as i32;
    if v < i as f64 { i - 1 } else { i }
}

fn lfloor(v: f64) -> i64 {
    let l = v as i64;
    if v < l as f64 { l - 1 } else { l }
}

#[inline]
pub fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

#[inline]
fn lerp2(d: f64, e: f64, f: f64, g: f64, h: f64, i: f64) -> f64 {
    lerp(e, lerp(d, f, g), lerp(d, h, i))
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn lerp3(d: f64, e: f64, f: f64, g: f64, h: f64, i: f64, j: f64, k: f64, l: f64, m: f64, n: f64) -> f64 {
    lerp(f, lerp2(d, e, g, h, i, j), lerp2(d, e, k, l, m, n))
}

#[inline]
fn smoothstep(d: f64) -> f64 {
    d * d * d * (d * (d * 6.0 - 15.0) + 10.0)
}

pub fn clamped_lerp(a: f64, b: f64, t: f64) -> f64 {
    if t < 0.0 {
        a
    } else if t > 1.0 {
        b
    } else {
        lerp(t, a, b)
    }
}

/// `SimplexNoise.GRADIENT`.
const GRADIENT: [[i32; 3]; 16] = [
    [1, 1, 0],
    [-1, 1, 0],
    [1, -1, 0],
    [-1, -1, 0],
    [1, 0, 1],
    [-1, 0, 1],
    [1, 0, -1],
    [-1, 0, -1],
    [0, 1, 1],
    [0, -1, 1],
    [0, 1, -1],
    [0, -1, -1],
    [1, 1, 0],
    [0, -1, 1],
    [-1, 1, 0],
    [0, -1, -1],
];

#[inline]
fn dot(g: &[i32; 3], x: f64, y: f64, z: f64) -> f64 {
    g[0] as f64 * x + g[1] as f64 * y + g[2] as f64 * z
}

pub struct ImprovedNoise {
    p: [u8; 256],
    pub xo: f64,
    pub yo: f64,
    pub zo: f64,
    /// Added before flooring in the y quantisation: `1.0E-7F` since 1.17, none before.
    y_epsilon: f64,
}

impl ImprovedNoise {
    pub fn new(r: &mut JRand) -> Self {
        let xo = r.next_double() * 256.0;
        let yo = r.next_double() * 256.0;
        let zo = r.next_double() * 256.0;
        let mut p = [0u8; 256];
        for (i, v) in p.iter_mut().enumerate() {
            *v = i as u8;
        }
        for i in 0..256 {
            let j = r.next_int_bound(256 - i as i32) as usize;
            p.swap(i, i + j);
        }
        ImprovedNoise {
            p,
            xo,
            yo,
            zo,
            y_epsilon: 1.0e-7f32 as f64,
        }
    }

    #[inline]
    fn p(&self, i: i32) -> i32 {
        self.p[(i & 0xFF) as usize] as i32
    }

    pub fn noise(&self, d: f64, e: f64, f: f64, g: f64, h: f64) -> f64 {
        let i = d + self.xo;
        let j = e + self.yo;
        let k = f + self.zo;
        let l = floor(i);
        let m = floor(j);
        let n = floor(k);
        let o = i - l as f64;
        let p = j - m as f64;
        let q = k - n as f64;
        let s = if g != 0.0 {
            let r = if h >= 0.0 && h < p { h } else { p };
            floor(r / g + self.y_epsilon) as f64 * g
        } else {
            0.0
        };
        self.sample_and_lerp(l, m, n, o, p - s, q, p)
    }

    #[allow(clippy::too_many_arguments)]
    fn sample_and_lerp(&self, i: i32, j: i32, k: i32, d: f64, e: f64, f: f64, g: f64) -> f64 {
        let l = self.p(i);
        let m = self.p(i + 1);
        let n = self.p(l + j);
        let o = self.p(l + j + 1);
        let p = self.p(m + j);
        let q = self.p(m + j + 1);
        let gd = |hash: i32, x: f64, y: f64, z: f64| dot(&GRADIENT[(hash & 15) as usize], x, y, z);
        let h = gd(self.p(n + k), d, e, f);
        let r = gd(self.p(p + k), d - 1.0, e, f);
        let s = gd(self.p(o + k), d, e - 1.0, f);
        let t = gd(self.p(q + k), d - 1.0, e - 1.0, f);
        let u = gd(self.p(n + k + 1), d, e, f - 1.0);
        let v = gd(self.p(p + k + 1), d - 1.0, e, f - 1.0);
        let w = gd(self.p(o + k + 1), d, e - 1.0, f - 1.0);
        let x = gd(self.p(q + k + 1), d - 1.0, e - 1.0, f - 1.0);
        lerp3(smoothstep(d), smoothstep(g), smoothstep(f), h, r, s, t, u, v, w, x)
    }
}

pub fn wrap(d: f64) -> f64 {
    d - lfloor(d / 3.3554432e7 + 0.5) as f64 * 3.3554432e7
}

/// `PerlinNoise` built from a contiguous octave range `first..=0` (all the overworld uses).
pub struct PerlinNoise {
    /// Index 0 is the lowest frequency, as in the game.
    levels: Vec<ImprovedNoise>,
    lowest_freq_input: f64,
    lowest_freq_value: f64,
}

impl PerlinNoise {
    pub fn new(r: &mut JRand, first_octave: i32) -> Self {
        let n = (-first_octave + 1) as usize;
        // The game creates the octave-0 noise first, then octaves -1, -2, ... from the same RNG.
        let mut by_creation = Vec::with_capacity(n);
        for _ in 0..n {
            by_creation.push(ImprovedNoise::new(r));
        }
        by_creation.reverse();
        PerlinNoise {
            levels: by_creation,
            lowest_freq_input: 2f64.powi(first_octave),
            lowest_freq_value: 2f64.powi(n as i32 - 1) / (2f64.powi(n as i32) - 1.0),
        }
    }

    /// 1.15 `getValue`: the same octaves summed from the highest frequency, each scaled by `k`, which starts
    /// at `1 / (2^n - 1)` and doubles.
    #[allow(clippy::too_many_arguments)]
    pub fn get_value_115(&self, d: f64, e: f64, f: f64, g: f64, h: f64, fixed_y: bool) -> f64 {
        let mut sum = 0.0;
        let mut j = 1.0;
        let mut k = 1.0 / (2f64.powi(self.levels.len() as i32) - 1.0);
        for noise in self.levels.iter().rev() {
            let y = if fixed_y { -noise.yo } else { wrap(e * j) };
            sum += noise.noise(wrap(d * j), y, wrap(f * j), g * j, h * j) * k;
            j /= 2.0;
            k *= 2.0;
        }
        sum
    }

    /// 1.14 and earlier `getValue`: summed from the highest frequency, each octave divided by its input
    /// scale (no normalisation).
    #[allow(clippy::too_many_arguments)]
    pub fn get_value_114(&self, d: f64, e: f64, f: f64, g: f64, h: f64, fixed_y: bool) -> f64 {
        let mut sum = 0.0;
        let mut j = 1.0;
        for noise in self.levels.iter().rev() {
            let y = if fixed_y { -noise.yo } else { wrap(e * j) };
            sum += noise.noise(wrap(d * j), y, wrap(f * j), g * j, h * j) / j;
            j /= 2.0;
        }
        sum
    }

    /// Drops 1.17's `1.0E-7F` from the y quantisation: before 1.17, `floor(min(h, p) / g) * g`, which is the
    /// same for the h >= 0 the terrain passes.
    pub fn without_y_epsilon(mut self) -> Self {
        for l in &mut self.levels {
            l.y_epsilon = 0.0;
        }
        self
    }

    /// `getOctaveNoise(i)`: octave i counted from the highest frequency.
    pub fn octave(&self, i: usize) -> &ImprovedNoise {
        &self.levels[self.levels.len() - 1 - i]
    }

    pub fn get_value(&self, d: f64, e: f64, f: f64, g: f64, h: f64, fixed_y: bool) -> f64 {
        let mut sum = 0.0;
        let mut j = self.lowest_freq_input;
        let mut k = self.lowest_freq_value;
        for noise in &self.levels {
            let y = if fixed_y { -noise.yo } else { wrap(e * j) };
            let m = noise.noise(wrap(d * j), y, wrap(f * j), g * j, h * j);
            sum += 1.0 * m * k;
            j *= 2.0;
            k /= 2.0;
        }
        sum
    }
}

pub struct BlendedNoise {
    min_limit: PerlinNoise,
    max_limit: PerlinNoise,
    main: PerlinNoise,
}

impl BlendedNoise {
    /// `legacy`: before 1.17 (no y epsilon, see `PerlinNoise::without_y_epsilon`).
    pub fn new(r: &mut JRand, legacy: bool) -> Self {
        let fix = |n: PerlinNoise| if legacy { n.without_y_epsilon() } else { n };
        let min_limit = fix(PerlinNoise::new(r, -15));
        let max_limit = fix(PerlinNoise::new(r, -15));
        let main = fix(PerlinNoise::new(r, -7));
        BlendedNoise {
            min_limit,
            max_limit,
            main,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sample_and_clamp(&self, i: i32, j: i32, k: i32, d: f64, e: f64, f: f64, g: f64) -> f64 {
        let (i, j, k) = (i as f64, j as f64, k as f64);
        let (mut h, mut l, mut m) = (0.0, 0.0, 0.0);
        let mut n = 1.0;
        for o in 0..8 {
            let noise = self.main.octave(o);
            m += noise.noise(wrap(i * f * n), wrap(j * g * n), wrap(k * f * n), g * n, j * g * n) / n;
            n /= 2.0;
        }
        let p = (m / 10.0 + 1.0) / 2.0;
        let above = p >= 1.0;
        let below = p <= 0.0;
        n = 1.0;
        for q in 0..16 {
            let r = wrap(i * d * n);
            let s = wrap(j * e * n);
            let t = wrap(k * d * n);
            let u = e * n;
            if !above {
                h += self.min_limit.octave(q).noise(r, s, t, u, j * u) / n;
            }
            if !below {
                l += self.max_limit.octave(q).noise(r, s, t, u, j * u) / n;
            }
            n /= 2.0;
        }
        clamped_lerp(h / 512.0, l / 512.0, p)
    }
}

pub struct SimplexNoise {
    p: [i32; 512],
    pub xo: f64,
    pub yo: f64,
    pub zo: f64,
}

const SQRT_3: f64 = 1.7320508075688772;

impl SimplexNoise {
    pub fn new(r: &mut JRand) -> Self {
        let xo = r.next_double() * 256.0;
        let yo = r.next_double() * 256.0;
        let zo = r.next_double() * 256.0;
        let mut p = [0i32; 512];
        for (i, v) in p.iter_mut().enumerate().take(256) {
            *v = i as i32;
        }
        for i in 0..256 {
            let j = r.next_int_bound(256 - i as i32) as usize;
            p.swap(i, j + i);
        }
        SimplexNoise { p, xo, yo, zo }
    }

    #[inline]
    fn p(&self, i: i32) -> i32 {
        self.p[(i & 0xFF) as usize]
    }

    fn corner(i: i32, d: f64, e: f64, f: f64, g: f64) -> f64 {
        let mut h = g - d * d - e * e - f * f;
        if h < 0.0 {
            0.0
        } else {
            h *= h;
            h * h * dot(&GRADIENT[i as usize], d, e, f)
        }
    }

    pub fn get_value_2d(&self, d: f64, e: f64) -> f64 {
        let f2 = 0.5 * (SQRT_3 - 1.0);
        let g2 = (3.0 - SQRT_3) / 6.0;
        let f = (d + e) * f2;
        let i = floor(d + f);
        let j = floor(e + f);
        let g = (i + j) as f64 * g2;
        let h = i as f64 - g;
        let k = j as f64 - g;
        let l = d - h;
        let m = e - k;
        let (n, o) = if l > m { (1, 0) } else { (0, 1) };
        let p = l - n as f64 + g2;
        let q = m - o as f64 + g2;
        let r = l - 1.0 + 2.0 * g2;
        let s = m - 1.0 + 2.0 * g2;
        let t = i & 0xFF;
        let u = j & 0xFF;
        let v = self.p(t + self.p(u)) % 12;
        let w = self.p(t + n + self.p(u + o)) % 12;
        let x = self.p(t + 1 + self.p(u + 1)) % 12;
        let y = Self::corner(v, l, m, 0.0, 0.5);
        let z = Self::corner(w, p, q, 0.0, 0.5);
        let aa = Self::corner(x, r, s, 0.0, 0.5);
        70.0 * (y + z + aa)
    }
}

/// `PerlinSimplexNoise` for octave sets `first..=0` (j = 0, so no second RNG).
pub struct PerlinSimplexNoise {
    levels: Vec<SimplexNoise>,
    highest_freq_value: f64,
}

impl PerlinSimplexNoise {
    pub fn new(r: &mut JRand, first_octave: i32) -> Self {
        let k = (-first_octave + 1) as usize;
        let levels = (0..k).map(|_| SimplexNoise::new(r)).collect();
        PerlinSimplexNoise {
            levels,
            highest_freq_value: 1.0 / (2f64.powi(k as i32) - 1.0),
        }
    }

    pub fn get_value(&self, d: f64, e: f64, offset: bool) -> f64 {
        let mut f = 0.0;
        let mut g = 1.0;
        let mut h = self.highest_freq_value;
        for n in &self.levels {
            f += n.get_value_2d(d * g + if offset { n.xo } else { 0.0 }, e * g + if offset { n.yo } else { 0.0 }) * h;
            g /= 2.0;
            h *= 2.0;
        }
        f
    }

    /// `getSurfaceNoiseValue`.
    pub fn surface_value(&self, d: f64, e: f64) -> f64 {
        self.get_value(d, e, true) * 0.55
    }

    /// 1.13 surface noise at block (x, z): `PerlinNoiseGenerator.getRegion(chunk x, chunk z, 16, 16, 0.0625,
    /// 0.0625, 1.0)`, which adds each octave's `addNoise` term `value * (0.55 / l)` at input scale `0.0625 * l`.
    pub fn region_value_113(&self, x: f64, z: f64) -> f64 {
        let mut sum = 0.0;
        let mut l = 1.0;
        for n in &self.levels {
            let scale = 0.0625 * 1.0 * l;
            sum += n.get_value_2d(x * scale + n.xo, z * scale + n.yo) * (0.55 / l);
            l *= 0.5;
        }
        sum
    }

    /// 1.14 and earlier `getValue`: each octave divided by its input scale (no normalisation).
    pub fn get_value_114(&self, d: f64, e: f64, offset: bool) -> f64 {
        let mut f = 0.0;
        let mut g = 1.0;
        for n in &self.levels {
            f += n.get_value_2d(d * g + if offset { n.xo } else { 0.0 }, e * g + if offset { n.yo } else { 0.0 }) / g;
            g /= 2.0;
        }
        f
    }
}
