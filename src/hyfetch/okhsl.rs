// Copyright (c) 2021 Björn Ottosson
// SPDX-License-Identifier: MIT
// Adapted from https://bottosson.github.io/misc/ok_color.h
//
// OKHSL conversion follows Björn Ottosson's MIT-licensed algorithm.

//! OKHSL ↔ sRGB, numerically following `okhsl.go`.

use std::f64::consts::PI;

pub(crate) fn srgb_to_okhsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (l_lab, a, bb) = linear_srgb_to_oklab(
        srgb_to_linear(f64::from(r) / 255.0),
        srgb_to_linear(f64::from(g) / 255.0),
        srgb_to_linear(f64::from(b) / 255.0),
    );
    let c = a.hypot(bb);
    let l = toe(l_lab);
    if c < 1e-8 || l_lab <= 0.0 || l_lab >= 1.0 {
        return (0.0, 0.0, clamp01(l));
    }
    let a_unit = a / c;
    let b_unit = bb / c;
    let h = 0.5 + 0.5 * (-bb).atan2(-a) / PI;
    let (c0, c_mid, c_max) = get_cs(l_lab, a_unit, b_unit);
    let s = if c < c_mid {
        let k0 = 0.0;
        let k1 = 0.8 * c0;
        let k2 = 1.0 - k1 / c_mid;
        let t = (c - k0) / (k1 + k2 * (c - k0));
        t * 0.8
    } else {
        let k0 = c_mid;
        let k1 = 0.2 * c_mid * c_mid * 1.25 * 1.25 / c0;
        let k2 = 1.0 - k1 / (c_max - c_mid);
        let t = (c - k0) / (k1 + k2 * (c - k0));
        0.8 + 0.2 * t
    };
    let s = if s.is_nan() || s < 0.0 {
        0.0
    } else if s > 1.0 {
        1.0
    } else {
        s
    };
    (h, s, clamp01(l))
}

pub(crate) fn okhsl_to_srgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    if l >= 1.0 {
        return (255, 255, 255);
    }
    if l <= 0.0 {
        return (0, 0, 0);
    }
    let a = (2.0 * PI * h).cos();
    let bb = (2.0 * PI * h).sin();
    let lab_l = toe_inv(l);
    let (c0, c_mid, c_max) = get_cs(lab_l, a, bb);
    let (t, k0, k1, k2) = if s < 0.8 {
        let t = 1.25 * s;
        let k0 = 0.0;
        let k1 = 0.8 * c0;
        let k2 = 1.0 - k1 / c_mid;
        (t, k0, k1, k2)
    } else {
        let t = 5.0 * (s - 0.8);
        let k0 = c_mid;
        let k1 = 0.2 * c_mid * c_mid * 1.25 * 1.25 / c0;
        let k2 = 1.0 - k1 / (c_max - c_mid);
        (t, k0, k1, k2)
    };
    let chroma = k0 + t * k1 / (1.0 - k2 * t);
    let (lr, lg, lb) = ok_lab_to_linear_srgb(lab_l, chroma * a, chroma * bb);
    (
        clamp_byte(255.0 * linear_to_srgb(lr)),
        clamp_byte(255.0 * linear_to_srgb(lg)),
        clamp_byte(255.0 * linear_to_srgb(lb)),
    )
}

pub(crate) fn clamp01(v: f64) -> f64 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn linear_srgb_to_oklab(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;
    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();
    let lab_l = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
    let a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
    let bb = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;
    (lab_l, a, bb)
}

fn ok_lab_to_linear_srgb(lab_l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let l_ = lab_l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = lab_l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = lab_l - 0.0894841775 * a - 1.2914855480 * b;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
    let g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
    let bl = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s;
    (r, g, bl)
}

fn toe(x: f64) -> f64 {
    const K1: f64 = 0.206;
    const K2: f64 = 0.03;
    let k3 = (1.0 + K1) / (1.0 + K2);
    0.5 * (k3 * x - K1 + ((k3 * x - K1) * (k3 * x - K1) + 4.0 * K2 * k3 * x).sqrt())
}

fn toe_inv(x: f64) -> f64 {
    const K1: f64 = 0.206;
    const K2: f64 = 0.03;
    let k3 = (1.0 + K1) / (1.0 + K2);
    (x * x + K1 * x) / (k3 * (x + K2))
}

fn compute_max_saturation(a: f64, b: f64) -> f64 {
    let (k0, k1, k2, k3, k4, wl, wm, ws) = if -1.88170328 * a - 0.80936493 * b > 1.0 {
        (
            1.19086277,
            1.76576728,
            0.59662641,
            0.75515197,
            0.56771245,
            4.0767416621,
            -3.3077115913,
            0.2309699292,
        )
    } else if 1.81444104 * a - 1.19445276 * b > 1.0 {
        (
            0.73956515,
            -0.45954404,
            0.08285427,
            0.12541070,
            0.14503204,
            -1.2684380046,
            2.6097574011,
            -0.3413193965,
        )
    } else {
        (
            1.35733652,
            -0.00915799,
            -1.15130210,
            -0.50559606,
            0.00692167,
            -0.0041960863,
            -0.7034186147,
            1.7076147010,
        )
    };
    let sat = k0 + k1 * a + k2 * b + k3 * a * a + k4 * a * b;
    let kl = 0.3963377774 * a + 0.2158037573 * b;
    let km = -0.1055613458 * a - 0.0638541728 * b;
    let ks = -0.0894841775 * a - 1.2914855480 * b;
    let l_ = 1.0 + sat * kl;
    let m_ = 1.0 + sat * km;
    let s_ = 1.0 + sat * ks;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let ld_s = 3.0 * kl * l_ * l_;
    let md_s = 3.0 * km * m_ * m_;
    let sd_s = 3.0 * ks * s_ * s_;
    let ld_s2 = 6.0 * kl * kl * l_;
    let md_s2 = 6.0 * km * km * m_;
    let sd_s2 = 6.0 * ks * ks * s_;
    let f = wl * l + wm * m + ws * s;
    let f1 = wl * ld_s + wm * md_s + ws * sd_s;
    let f2 = wl * ld_s2 + wm * md_s2 + ws * sd_s2;
    sat - f * f1 / (f1 * f1 - 0.5 * f * f2)
}

fn find_cusp(a: f64, b: f64) -> (f64, f64) {
    let sat = compute_max_saturation(a, b);
    let (r, g, bl) = ok_lab_to_linear_srgb(1.0, sat * a, sat * b);
    let max_c = go_max(r, go_max(g, bl));
    let l = (1.0 / max_c).cbrt();
    (l, l * sat)
}

fn find_gamut_intersection(
    a: f64,
    b: f64,
    l1: f64,
    c1: f64,
    l0: f64,
    cusp_l: f64,
    cusp_c: f64,
) -> f64 {
    if ((l1 - l0) * cusp_c - (cusp_l - l0) * c1) <= 0.0 {
        return cusp_c * l0 / (c1 * cusp_l + cusp_c * (l0 - l1));
    }
    let t = cusp_c * (l0 - 1.0) / (c1 * (cusp_l - 1.0) + cusp_c * (l0 - l1));
    let d_l = l1 - l0;
    let d_c = c1;
    let kl = 0.3963377774 * a + 0.2158037573 * b;
    let km = -0.1055613458 * a - 0.0638541728 * b;
    let ks = -0.0894841775 * a - 1.2914855480 * b;
    let ldt = d_l + d_c * kl;
    let mdt = d_l + d_c * km;
    let sdt = d_l + d_c * ks;
    let l = l0 * (1.0 - t) + t * l1;
    let c = t * c1;
    let l_ = l + c * kl;
    let m_ = l + c * km;
    let s_ = l + c * ks;
    let ll = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let ldt1 = 3.0 * ldt * l_ * l_;
    let mdt1 = 3.0 * mdt * m_ * m_;
    let sdt1 = 3.0 * sdt * s_ * s_;
    let ldt2 = 6.0 * ldt * ldt * l_;
    let mdt2 = 6.0 * mdt * mdt * m_;
    let sdt2 = 6.0 * sdt * sdt * s_;
    let rr = 4.0767416621 * ll - 3.3077115913 * m + 0.2309699292 * s - 1.0;
    let r1 = 4.0767416621 * ldt1 - 3.3077115913 * mdt1 + 0.2309699292 * sdt1;
    let r2 = 4.0767416621 * ldt2 - 3.3077115913 * mdt2 + 0.2309699292 * sdt2;
    let gg = -1.2684380046 * ll + 2.6097574011 * m - 0.3413193965 * s - 1.0;
    let g1 = -1.2684380046 * ldt1 + 2.6097574011 * mdt1 - 0.3413193965 * sdt1;
    let g2 = -1.2684380046 * ldt2 + 2.6097574011 * mdt2 - 0.3413193965 * sdt2;
    let bb = -0.0041960863 * ll - 0.7034186147 * m + 1.7076147010 * s - 1.0;
    let b1 = -0.0041960863 * ldt1 - 0.7034186147 * mdt1 + 1.7076147010 * sdt1;
    let b2 = -0.0041960863 * ldt2 - 0.7034186147 * mdt2 + 1.7076147010 * sdt2;
    let ur = r1 / (r1 * r1 - 0.5 * rr * r2);
    let ug = g1 / (g1 * g1 - 0.5 * gg * g2);
    let ub = b1 / (b1 * b1 - 0.5 * bb * b2);
    let mut tr = -rr * ur;
    let mut tg = -gg * ug;
    let mut tb = -bb * ub;
    if ur < 0.0 {
        tr = 1e6;
    }
    if ug < 0.0 {
        tg = 1e6;
    }
    if ub < 0.0 {
        tb = 1e6;
    }
    t + go_min(tr, go_min(tg, tb))
}

fn get_cs(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let (cusp_l, cusp_c) = find_cusp(a, b);
    let c_max = find_gamut_intersection(a, b, l, 1.0, l, cusp_l, cusp_c);
    let st_max_s = cusp_c / cusp_l;
    let st_max_t = cusp_c / (1.0 - cusp_l);
    let smid = 0.11516993
        + 1.0
            / (7.44778970
                + 4.15901240 * b
                + a * (-2.19557347
                    + 1.75198401 * b
                    + a * (-2.13704948 - 10.02301043 * b
                        + a * (-4.24894561 + 5.38770819 * b + 4.69891013 * a))));
    let tmid = 0.11239642
        + 1.0
            / (1.61320320 - 0.68124379 * b
                + a * (0.40370612
                    + 0.90148123 * b
                    + a * (-0.27087943
                        + 0.61223990 * b
                        + a * (0.00299215 - 0.45399568 * b - 0.14661872 * a))));
    let k = c_max / go_min(l * st_max_s, (1.0 - l) * st_max_t);
    let mut ca = l * smid;
    let mut cb = (1.0 - l) * tmid;
    let c_mid = 0.9
        * k
        * (1.0 / (1.0 / (ca * ca * ca * ca) + 1.0 / (cb * cb * cb * cb)))
            .sqrt()
            .sqrt();
    ca = l * 0.4;
    cb = (1.0 - l) * 0.8;
    let c0 = (1.0 / (1.0 / (ca * ca) + 1.0 / (cb * cb))).sqrt();
    (c0, c_mid, c_max)
}

fn clamp_byte(v: f64) -> u8 {
    if v.is_nan() || v < 0.0 {
        0
    } else if v > 255.0 {
        255
    } else {
        v.round() as u8
    }
}

/// Go's `math.Max`: a NaN argument produces NaN.
fn go_max(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        f64::NAN
    } else if x > y {
        x
    } else {
        y
    }
}

/// Go's `math.Min`: a NaN argument produces NaN.
fn go_min(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        f64::NAN
    } else if x < y {
        x
    } else {
        y
    }
}
