// Icono de Cristal dibujado por código: un calendario de cristal azul.
// Se usa en build.rs (icono del .exe) y en main.rs (icono de la ventana).

fn rrect(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let hw = (x1 - x0) / 2.0 - r;
    let hh = (y1 - y0) / 2.0 - r;
    let dx = ((px - cx).abs() - hw).max(0.0);
    let dy = ((py - cy).abs() - hh).max(0.0);
    let inside = ((px - cx).abs() - hw).max((py - cy).abs() - hh).min(0.0);
    (dx * dx + dy * dy).sqrt() + inside - r
}

fn cov(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

fn over(dst: &mut [f32; 4], c: [f32; 3], a: f32) {
    let out_a = a + dst[3] * (1.0 - a);
    if out_a <= 0.0 {
        return;
    }
    for i in 0..3 {
        dst[i] = (c[i] * a + dst[i] * dst[3] * (1.0 - a)) / out_a;
    }
    dst[3] = out_a;
}

/// RGBA de `s`×`s` píxeles, sin premultiplicar.
pub fn icon_rgba(s: u32) -> Vec<u8> {
    let n = s as f32;
    let mut out = Vec::with_capacity((s * s * 4) as usize);
    for y in 0..s {
        for x in 0..s {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let u = py / n;
            let mut p = [0.0f32; 4];
            // fondo: squircle con degradado azul
            let bg = cov(rrect(px, py, n * 0.06, n * 0.06, n * 0.94, n * 0.94, n * 0.22));
            let top = [0.56, 0.64, 1.0];
            let bot = [0.20, 0.33, 0.90];
            let g = [
                top[0] + (bot[0] - top[0]) * u,
                top[1] + (bot[1] - top[1]) * u,
                top[2] + (bot[2] - top[2]) * u,
            ];
            over(&mut p, g, bg);
            // brillo superior
            let sh = cov(rrect(px, py, n * 0.06, n * 0.06, n * 0.94, n * 0.50, n * 0.22)) * bg;
            over(&mut p, [1.0, 1.0, 1.0], sh * 0.10);
            // hoja del calendario
            let page = cov(rrect(px, py, n * 0.22, n * 0.27, n * 0.78, n * 0.80, n * 0.08));
            over(&mut p, [1.0, 1.0, 1.0], page * 0.96);
            // cabecera de la hoja
            let head = cov(rrect(px, py, n * 0.22, n * 0.27, n * 0.78, n * 0.40, n * 0.08))
                * cov(py - n * 0.40);
            over(&mut p, [1.0, 0.42, 0.49], head);
            // anillas
            for cx in [0.36f32, 0.64] {
                let ring = cov(rrect(px, py, n * (cx - 0.035), n * 0.19, n * (cx + 0.035), n * 0.33, n * 0.035));
                over(&mut p, [0.95, 0.97, 1.0], ring);
            }
            // cuadrícula de días
            for row in 0..3 {
                for col in 0..3 {
                    let cx = 0.34 + col as f32 * 0.16;
                    let cy = 0.50 + row as f32 * 0.10;
                    let d = ((px - n * cx).powi(2) + (py - n * cy).powi(2)).sqrt() - n * 0.035;
                    let c = if row == 1 && col == 1 { [1.0, 0.42, 0.49] } else { [0.33, 0.45, 0.95] };
                    over(&mut p, c, cov(d));
                }
            }
            out.extend_from_slice(&[
                (p[0] * 255.0).round() as u8,
                (p[1] * 255.0).round() as u8,
                (p[2] * 255.0).round() as u8,
                (p[3] * 255.0).round() as u8,
            ]);
        }
    }
    out
}

/// Archivo .ico con varios tamaños (entradas BMP de 32 bits).
#[allow(dead_code)]
pub fn icon_ico() -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut images: Vec<Vec<u8>> = Vec::new();
    for &s in &sizes {
        let rgba = icon_rgba(s);
        let mut b = Vec::new();
        let mask_row = ((s + 31) / 32 * 4) as usize;
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(s as i32).to_le_bytes());
        b.extend_from_slice(&((s * 2) as i32).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&((s * s * 4) as u32 + (mask_row * s as usize) as u32).to_le_bytes());
        b.extend_from_slice(&[0u8; 16]);
        for y in (0..s).rev() {
            for x in 0..s {
                let i = ((y * s + x) * 4) as usize;
                b.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        b.extend(std::iter::repeat(0u8).take(mask_row * s as usize));
        images.push(b);
    }
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (i, &s) in sizes.iter().enumerate() {
        let dim = if s >= 256 { 0u8 } else { s as u8 };
        ico.extend_from_slice(&[dim, dim, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(images[i].len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += images[i].len() as u32;
    }
    for img in images {
        ico.extend_from_slice(&img);
    }
    ico
}
