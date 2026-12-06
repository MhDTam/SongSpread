/// Lightweight real-time stereo linear resampler (zero heap allocations on hot path).
pub struct StereoResampler {
    frac_pos: f64,
    prev_l: f32,
    prev_r: f32,
}

impl StereoResampler {
    pub fn new() -> Self {
        Self {
            frac_pos: 0.0,
            prev_l: 0.0,
            prev_r: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.frac_pos = 0.0;
        self.prev_l = 0.0;
        self.prev_r = 0.0;
    }

    /// Resample `src_interleaved` (at `src_rate`) into `dst_interleaved` (at `dst_rate`).
    pub fn resample_into(
        &mut self,
        src_interleaved: &[f32],
        src_rate: u32,
        dst_rate: u32,
        dst_interleaved: &mut Vec<f32>,
    ) {
        dst_interleaved.clear();
        let src_frames = src_interleaved.len() / 2;
        if src_frames == 0 || src_rate == 0 || dst_rate == 0 {
            return;
        }
        if src_rate == dst_rate {
            dst_interleaved.extend_from_slice(src_interleaved);
            self.prev_l = src_interleaved[(src_frames - 1) * 2];
            self.prev_r = src_interleaved[(src_frames - 1) * 2 + 1];
            return;
        }

        let ratio = src_rate as f64 / dst_rate as f64;
        let expected_out = ((src_frames as f64) / ratio).ceil() as usize + 2;
        dst_interleaved.reserve(expected_out * 2);

        let mut pos = self.frac_pos;
        while pos < src_frames as f64 {
            let idx = pos.floor() as isize;
            let frac = (pos - idx as f64) as f32;

            let (l0, r0) = if idx < 0 {
                (self.prev_l, self.prev_r)
            } else {
                let u = (idx as usize).min(src_frames - 1);
                (src_interleaved[u * 2], src_interleaved[u * 2 + 1])
            };
            let u1 = ((idx + 1).max(0) as usize).min(src_frames - 1);
            let (l1, r1) = (src_interleaved[u1 * 2], src_interleaved[u1 * 2 + 1]);

            dst_interleaved.push(l0 + (l1 - l0) * frac);
            dst_interleaved.push(r0 + (r1 - r0) * frac);
            pos += ratio;
        }

        self.frac_pos = pos - src_frames as f64;
        self.prev_l = src_interleaved[(src_frames - 1) * 2];
        self.prev_r = src_interleaved[(src_frames - 1) * 2 + 1];
    }
}
