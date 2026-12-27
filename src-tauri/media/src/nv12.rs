//! BGRA → NV12, BT.709 limited range (what players assume for HD video).
//! Doing this here instead of in a Windows converter means the file can be
//! tagged with the exact colours used, so nothing looks washed out.

/// `bgra`: top-down, `w`×`h`, no padding. `out` becomes `w*h*3/2` bytes.
/// `w` and `h` must be even.
pub fn bgra_to_nv12(bgra: &[u8], w: usize, h: usize, out: &mut Vec<u8>) {
    assert!(w.is_multiple_of(2) && h.is_multiple_of(2) && bgra.len() >= w * h * 4);
    out.resize(w * h * 3 / 2, 0);
    let (luma, chroma) = out.split_at_mut(w * h);

    for (dst, src) in luma.chunks_exact_mut(w).zip(bgra.chunks_exact(w * 4)) {
        for (y, px) in dst.iter_mut().zip(src.chunks_exact(4)) {
            let (b, g, r) = (px[0] as u32, px[1] as u32, px[2] as u32);
            // 16.16 fixed point: 219/255 × (0.2126, 0.7152, 0.0722)
            *y = ((r * 11966 + g * 40254 + b * 4064 + (16 << 16) + 32768) >> 16) as u8;
        }
    }

    for (dst, rows) in chroma.chunks_exact_mut(w).zip(bgra.chunks_exact(w * 8)) {
        let (top, bottom) = rows.split_at(w * 4);
        for ((uv, a), b) in dst.chunks_exact_mut(2).zip(top.chunks_exact(8)).zip(bottom.chunks_exact(8)) {
            // Average the 2×2 block (sum of four → 2 extra bits, shifted out below).
            let sum = |i: usize| a[i] as i32 + a[i + 4] as i32 + b[i] as i32 + b[i + 4] as i32;
            let (bl, gr, rd) = (sum(0), sum(1), sum(2));
            let u = -6596 * rd - 22189 * gr + 28785 * bl;
            let v = 28785 * rd - 26145 * gr - 2640 * bl;
            const HALF: i32 = (128 << 18) + (1 << 17);
            uv[0] = ((u + HALF) >> 18).clamp(0, 255) as u8;
            uv[1] = ((v + HALF) >> 18).clamp(0, 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(b: u8, g: u8, r: u8) -> (u8, u8, u8) {
        let px: Vec<u8> = std::iter::repeat_n([b, g, r, 255], 16).flatten().collect();
        let mut out = Vec::new();
        bgra_to_nv12(&px, 4, 4, &mut out);
        assert_eq!(out.len(), 24);
        assert!(out[..16].iter().all(|v| *v == out[0]));
        (out[0], out[16], out[17])
    }

    #[test]
    fn bt709_reference_colours() {
        assert_eq!(solid(0, 0, 0), (16, 128, 128));
        assert_eq!(solid(255, 255, 255), (235, 128, 128));
        assert_eq!(solid(0, 0, 255), (63, 102, 240)); // red
        assert_eq!(solid(255, 0, 0), (32, 240, 118)); // blue
        assert_eq!(solid(0, 255, 0), (173, 42, 26)); // green
    }
}
