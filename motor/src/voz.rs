//! Anonimización de voz (procesado propio, sin dependencias).
//!
//! Una voz se reconoce sobre todo por su TONO (lo grave o agudo) y su TIMBRE
//! (los formantes, que dependen de la forma de la garganta y la boca). Aquí
//! se cambian los dos por separado:
//!
//! 1. Tono: el audio se estira con WSOLA (sin cambiar el tono) y se remuestrea
//!    para devolverle su duración -> tono x p, formantes x p.
//! 2. Timbre: en cada trozo del espectro se calcula la envolvente (cepstro) y
//!    se deforma por un factor q que además varía lentamente en el tiempo.
//!
//! Como tono y formantes se mueven con factores distintos, y el de formantes
//! cambia con el tiempo, no basta con "deshacer" un cambio de tono para
//! recuperar la voz. La duración no cambia (sigue sincronizada con el vídeo).
//!
//! Esto cambia CÓMO suena la voz, no LO QUE se dice.

use crate::tipos::PresetVoz;
use std::f64::consts::PI;

/// Frecuencia a la que se procesa la voz (sobra para el habla).
pub const FRECUENCIA_VOZ: usize = 24_000;

#[derive(Clone, Copy, Debug)]
pub struct ParamVoz {
    pub tono: f64,
    pub formantes: f64,
    pub variacion: f64,
    pub robot: f64,
}

pub fn parametros(p: PresetVoz) -> Option<ParamVoz> {
    Some(match p {
        PresetVoz::Neutra => ParamVoz { tono: 0.84, formantes: 1.27, variacion: 0.06, robot: 0.0 },
        PresetVoz::Grave => ParamVoz { tono: 0.76, formantes: 1.08, variacion: 0.04, robot: 0.0 },
        PresetVoz::Aguda => ParamVoz { tono: 1.32, formantes: 0.90, variacion: 0.04, robot: 0.0 },
        PresetVoz::Robot => ParamVoz { tono: 0.90, formantes: 1.12, variacion: 0.03, robot: 0.75 },
        PresetVoz::Ninguna => return None,
    })
}

/// Anonimiza `x` (mono, frecuencia `sr`). Devuelve un audio de la misma duración.
pub fn anonimizar(x: &[f32], sr: usize, preset: PresetVoz, semilla: f64, avance: &mut dyn FnMut(f32)) -> Vec<f32> {
    let Some(p) = parametros(preset) else { return x.to_vec() };
    if x.is_empty() {
        return Vec::new();
    }
    let rms_in = rms(x);
    avance(0.0);
    let estirado = wsola(x, p.tono, sr, &mut |f| avance(f * 0.35));
    let mut y = remuestrear(&estirado, p.tono, x.len(), &mut |f| avance(0.35 + f * 0.15));
    y = deformar_formantes(&y, sr, p.formantes, p.variacion, semilla, &mut |f| avance(0.5 + f * 0.48));

    if p.robot > 0.0 {
        let w = 2.0 * PI * 70.0 / sr as f64;
        for (i, v) in y.iter_mut().enumerate() {
            *v *= (1.0 - p.robot + p.robot * (w * i as f64).sin()) as f32;
        }
    }

    // mismo volumen que el original y sin saturar
    let k = if rms_in > 1e-6 { rms_in / rms(&y).max(1e-6) } else { 1.0 };
    for v in y.iter_mut() {
        let a = *v * k;
        *v = if a.abs() < 0.9 { a } else { a.signum() * (0.9 + 0.1 * ((a.abs() - 0.9) / 0.1).tanh()) };
    }
    avance(1.0);
    y
}

fn rms(x: &[f32]) -> f32 {
    let s: f64 = x.iter().map(|v| (*v as f64) * (*v as f64)).sum();
    (s / x.len().max(1) as f64).sqrt() as f32
}

fn hann(n: usize) -> Vec<f64> {
    (0..n).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos()).collect()
}

// ---------------------------------------------------------------------------
// 1. WSOLA: cambia la duración (x alfa) sin cambiar el tono
// ---------------------------------------------------------------------------
pub fn wsola(x: &[f32], alfa: f64, sr: usize, avance: &mut dyn FnMut(f32)) -> Vec<f32> {
    let n = 2 * (0.02 * sr as f64).round() as usize; // 40 ms
    let hs = n / 2;
    let ha = hs as f64 / alfa;
    let tol = (0.01 * sr as f64).round() as usize;
    let win = hann(n);
    let len = x.len();
    let mut xin = vec![0f32; len + 2 * n + tol + 1];
    xin[..len].copy_from_slice(x);
    let largo = (len as f64 * alfa).round() as usize;
    let mut out = vec![0f32; largo + 2 * n];
    let ultimo = len + n;

    let mut prev = 0usize;
    let mut m = 0usize;
    loop {
        let p_out = m * hs;
        if p_out >= largo {
            break;
        }
        let nominal = (m as f64 * ha).round() as usize;
        let mut pos = nominal.min(ultimo);
        if m > 0 {
            let nat = prev + hs; // continuación natural del trozo anterior
            let ini = nominal.saturating_sub(tol);
            let fin = (nominal + tol).min(ultimo);
            let correlacion = |q: usize, paso: usize| -> f64 {
                let mut c = 0f64;
                let mut j = 0;
                while j < n {
                    c += xin[q + j] as f64 * xin[nat + j] as f64;
                    j += paso;
                }
                c
            };
            // búsqueda gruesa y luego fina
            let mut mejor = pos;
            let mut mejor_c = f64::NEG_INFINITY;
            let mut q = ini;
            while q <= fin {
                let c = correlacion(q, 4);
                if c > mejor_c {
                    mejor_c = c;
                    mejor = q;
                }
                q += 3;
            }
            mejor_c = f64::NEG_INFINITY;
            for q in mejor.saturating_sub(3).max(ini)..=(mejor + 3).min(fin) {
                let c = correlacion(q, 2);
                if c > mejor_c {
                    mejor_c = c;
                    pos = q;
                }
            }
        }
        for j in 0..n {
            out[p_out + j] += xin[pos + j] * win[j] as f32;
        }
        prev = pos;
        if m % 2000 == 0 {
            avance(p_out as f32 / largo as f32);
        }
        m += 1;
    }
    out.truncate(largo);
    out
}

// ---------------------------------------------------------------------------
// Remuestreo con sinc enventanado: y[n] = x(n * razon)
// (si razon > 1 filtra antes para evitar aliasing)
// ---------------------------------------------------------------------------
pub fn remuestrear(x: &[f32], razon: f64, largo: usize, avance: &mut dyn FnMut(f32)) -> Vec<f32> {
    let mut y = vec![0f32; largo];
    let fc = (1.0 / razon).min(1.0);
    const Z: f64 = 10.0;
    let ancho = (Z / fc).ceil() as i64;
    for (n, salida) in y.iter_mut().enumerate() {
        let t = n as f64 * razon;
        let c = t.floor() as i64;
        let (mut s, mut wsum) = (0f64, 0f64);
        for k in (c - ancho + 1)..=(c + ancho) {
            if k < 0 || k as usize >= x.len() {
                continue;
            }
            let d = (t - k as f64) * fc;
            let v = d / Z;
            if v <= -1.0 || v >= 1.0 {
                continue;
            }
            let sinc = if d == 0.0 { 1.0 } else { (PI * d).sin() / (PI * d) };
            let h = sinc * (0.5 + 0.5 * (PI * v).cos());
            s += x[k as usize] as f64 * h;
            wsum += h;
        }
        *salida = if wsum != 0.0 { (s / wsum) as f32 } else { 0.0 };
        if n % 200_000 == 0 {
            avance(n as f32 / largo as f32);
        }
    }
    y
}

// ---------------------------------------------------------------------------
// 2. Deformar la envolvente espectral (formantes) por un factor q(t)
// ---------------------------------------------------------------------------
pub fn deformar_formantes(
    x: &[f32],
    sr: usize,
    q0: f64,
    variacion: f64,
    semilla: f64,
    avance: &mut dyn FnMut(f32),
) -> Vec<f32> {
    let n = if sr >= 32_000 { 2048 } else { 1024 };
    let h = n / 4;
    let mitad = n / 2;
    let lifter = ((sr as f64 / 24_000.0) * 40.0).round().max(12.0) as usize;
    let win = hann(n);
    let mut out = vec![0f64; x.len() + n];
    let mut norm = vec![0f64; x.len() + n];
    let mut re = vec![0f64; n];
    let mut im = vec![0f64; n];
    let mut cre = vec![0f64; n];
    let mut cim = vec![0f64; n];
    let mut env = vec![0f64; mitad + 1];
    let tramas = (x.len() + n).div_ceil(h);
    let fft = Fft::new(n);

    // variación lenta y suave (suma de senos con fases distintas en cada audio)
    let fases: Vec<f64> = (0..3).map(|i| (semilla * (i as f64 + 1.7) * 2.39996) % (2.0 * PI)).collect();
    let q_en = |t: f64| {
        q0 * (1.0
            + variacion
                * (0.5 * (2.0 * PI * 0.23 * t + fases[0]).sin()
                    + 0.3 * (2.0 * PI * 0.41 * t + fases[1]).sin()
                    + 0.2 * (2.0 * PI * 0.67 * t + fases[2]).sin()))
    };

    for f in 0..tramas {
        let ini = (f * h) as i64 - mitad as i64;
        for j in 0..n {
            let i = ini + j as i64;
            re[j] = if i >= 0 && (i as usize) < x.len() { x[i as usize] as f64 * win[j] } else { 0.0 };
            im[j] = 0.0;
        }
        fft.calcular(&mut re, &mut im, false);

        // envolvente = cepstro suavizado del log-espectro
        for k in 0..n {
            cre[k] = (re[k].hypot(im[k]) + 1e-9).ln();
            cim[k] = 0.0;
        }
        fft.calcular(&mut cre, &mut cim, true);
        for k in lifter..=(n - lifter) {
            cre[k] = 0.0;
            cim[k] = 0.0;
        }
        fft.calcular(&mut cre, &mut cim, false);
        env.copy_from_slice(&cre[..=mitad]);

        let q = q_en((ini + mitad as i64) as f64 / sr as f64);
        for k in 0..=mitad {
            let fuente = k as f64 / q;
            let e = if fuente >= mitad as f64 {
                env[mitad]
            } else {
                let k0 = fuente.floor() as usize;
                let a = fuente - k0 as f64;
                env[k0] * (1.0 - a) + env[k0 + 1] * a
            };
            let g = (e - env[k]).clamp(-4.0, 3.0).exp();
            re[k] *= g;
            im[k] *= g;
            if k > 0 && k < mitad {
                re[n - k] *= g;
                im[n - k] *= g;
            }
        }
        fft.calcular(&mut re, &mut im, true);
        for j in 0..n {
            // desplazado `mitad` para no usar índices negativos
            let i = ini + j as i64 + mitad as i64;
            if i < 0 || i as usize >= out.len() {
                continue;
            }
            out[i as usize] += re[j] * win[j];
            norm[i as usize] += win[j] * win[j];
        }
        if f % 500 == 0 {
            avance(f as f32 / tramas as f32);
        }
    }
    (0..x.len())
        .map(|i| {
            let nn = norm[i + mitad];
            if nn > 1e-6 {
                (out[i + mitad] / nn) as f32
            } else {
                0.0
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// FFT compleja radix-2 con tabla de giros precalculada
// ---------------------------------------------------------------------------
pub struct Fft {
    n: usize,
    cos: Vec<f64>,
    sin: Vec<f64>,
}

impl Fft {
    pub fn new(n: usize) -> Self {
        assert!(n.is_power_of_two());
        let cos = (0..n / 2).map(|k| (2.0 * PI * k as f64 / n as f64).cos()).collect();
        let sin = (0..n / 2).map(|k| (2.0 * PI * k as f64 / n as f64).sin()).collect();
        Self { n, cos, sin }
    }

    /// En el sitio. La inversa se normaliza por 1/n.
    pub fn calcular(&self, re: &mut [f64], im: &mut [f64], inversa: bool) {
        let n = self.n;
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let signo = if inversa { 1.0 } else { -1.0 };
        let mut len = 2;
        while len <= n {
            let paso = n / len;
            for i in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let wr = self.cos[k * paso];
                    let wi = signo * self.sin[k * paso];
                    let a = i + k;
                    let b = a + len / 2;
                    let tr = re[b] * wr - im[b] * wi;
                    let ti = re[b] * wi + im[b] * wr;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            len <<= 1;
        }
        if inversa {
            let k = 1.0 / n as f64;
            re.iter_mut().for_each(|v| *v *= k);
            im.iter_mut().for_each(|v| *v *= k);
        }
    }
}
