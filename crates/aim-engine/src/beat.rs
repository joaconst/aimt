//! Offline beat analysis and deterministic rhythm-level generation.
//!
//! The frontend decodes the user's audio file to a mono PCM buffer and hands
//! it to [`analyze_track`]. This module runs entirely in Rust (also compiled to
//! wasm): STFT spectral-flux onsets, autocorrelation tempo estimation, a comb
//! phase search for the beat grid and a per-beat strength used to drive the
//! generated aim pattern.

use glam::Vec3;
use serde::Serialize;

use crate::modes::XorShift64;

/// Analysis sample rate. 22.05 kHz is plenty for onsets and keeps the FFTs
/// cheap enough to run synchronously on the wasm main thread.
pub const ANALYSIS_SR: f32 = 22050.0;
const FFT_SIZE: usize = 1024;
const HOP: usize = 256;

/// Rhythm mode: targets appear this long before their beat so the click can
/// land on the beat itself.
pub const BEAT_LEAD: f32 = 0.28;
/// How long after its beat a target stays hittable (late-window grace).
pub const BEAT_LATE_WINDOW: f32 = 0.22;
pub const BEAT_PERFECT_MS: f32 = 55.0;
pub const BEAT_GOOD_MS: f32 = 120.0;
pub const BEAT_OK_MS: f32 = 200.0;

/// Same 4×3 plane Gridshot uses: large enough to flick, always in view.
pub const BEAT_COLS: usize = 4;
pub const BEAT_ROWS: usize = 3;
pub const BEAT_SLOTS: usize = BEAT_COLS * BEAT_ROWS;
const BEAT_SPAN_X: f32 = 4.8;
const BEAT_SPAN_Y: f32 = 2.4;
const BEAT_Z: f32 = -12.0;
const BEAT_CENTER_Y: f32 = 1.85;

const BEAT_MIN_GAP: f32 = 0.22;
const BEAT_MIN_STRENGTH: f32 = 0.06;
const BEAT_RADIUS_BIG: f32 = 0.50;
const BEAT_RADIUS_MID: f32 = 0.42;
const BEAT_RADIUS_SMALL: f32 = 0.34;

/// One grid beat detected in the song.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct BeatPoint {
    /// Seconds from the start of the audio.
    pub time: f32,
    /// 0..1: how strong the beat is relative to the loudest beats.
    pub strength: f32,
}

/// Result of analyzing a track, suitable for sending to the frontend.
#[derive(Debug, Clone, Serialize)]
pub struct BeatAnalysis {
    pub bpm: f32,
    pub offset_ms: f32,
    pub duration: f32,
    pub beats: Vec<BeatPoint>,
}

/// A generated note of the rhythm level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatNote {
    /// Song time at which the shot should land.
    pub time: f32,
    /// Song time at which the target appears ([`BEAT_LEAD`] before `time`).
    pub spawn_at: f32,
    /// Grid slot 0..12 (4×3).
    pub slot: u8,
    pub radius: f32,
}

/// World-space position of a rhythm grid slot (same plane as Gridshot).
pub fn beat_slot_pos(slot: u8) -> Vec3 {
    let slot = slot as usize % BEAT_SLOTS;
    let col = slot % BEAT_COLS;
    let row = slot / BEAT_COLS;
    let nx = (col as f32 / (BEAT_COLS - 1) as f32) - 0.5;
    let ny = (row as f32 / (BEAT_ROWS - 1) as f32) - 0.5;
    Vec3::new(nx * BEAT_SPAN_X, BEAT_CENTER_Y + ny * BEAT_SPAN_Y, BEAT_Z)
}

/// Analyzes mono PCM samples and returns the detected tempo, phase and beat
/// strengths. Returns `bpm = 0` and no beats when the audio is too short,
/// silent or has no usable onsets.
pub fn analyze_track(samples: &[f32], sample_rate: u32) -> BeatAnalysis {
    let duration = if sample_rate > 0 {
        samples.len() as f32 / sample_rate as f32
    } else {
        0.0
    };
    let empty = BeatAnalysis {
        bpm: 0.0,
        offset_ms: 0.0,
        duration,
        beats: Vec::new(),
    };
    if sample_rate == 0 || samples.len() < (sample_rate as usize / 2) {
        return empty;
    }

    let overall_rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    if !overall_rms.is_finite() || overall_rms < 1e-4 {
        return empty;
    }

    let pcm = resample_to(samples, sample_rate, ANALYSIS_SR);
    let n = pcm.len();
    let half = FFT_SIZE / 2;
    if n < FFT_SIZE * 4 {
        return empty;
    }
    let n_frames = n / HOP + 1;

    let window: Vec<f32> = (0..FFT_SIZE)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (FFT_SIZE as f32 - 1.0)).cos())
        .collect();

    let mut flux = vec![0.0f32; n_frames];
    let mut rms = vec![0.0f32; n_frames];
    let mut prev_mag = vec![0.0f32; half + 1];
    let mut re = vec![0.0f32; FFT_SIZE];
    let mut im = vec![0.0f32; FFT_SIZE];

    for fi in 0..n_frames {
        let center = fi * HOP;
        let base = center as isize - half as isize;
        let mut sum_sq = 0.0f32;
        for j in 0..FFT_SIZE {
            let idx = base + j as isize;
            let s = if idx >= 0 && (idx as usize) < n {
                pcm[idx as usize]
            } else {
                0.0
            };
            re[j] = s * window[j];
            im[j] = 0.0;
            sum_sq += s * s;
        }
        rms[fi] = (sum_sq / FFT_SIZE as f32).sqrt();

        fft(&mut re, &mut im);
        let mut f = 0.0f32;
        for k in 1..=half {
            let mag = (re[k] * re[k] + im[k] * im[k]).sqrt();
            let lm = (1.0 + 10.0 * mag).ln();
            if fi > 0 {
                let d = lm - prev_mag[k];
                if d > 0.0 {
                    f += d;
                }
            }
            prev_mag[k] = lm;
        }
        flux[fi] = f;
    }

    // Local-mean thresholding: keeps sustained loud sections from flooding the
    // envelope while preserving sharp attacks.
    let radius = ((0.15 * ANALYSIS_SR / HOP as f32).round() as usize).max(2);
    let mut env = vec![0.0f32; n_frames];
    for i in 0..n_frames {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(n_frames);
        let mean = flux[lo..hi].iter().sum::<f32>() / (hi - lo) as f32;
        env[i] = (flux[i] - mean).max(0.0);
    }
    let env_peak = env.iter().copied().fold(0.0f32, f32::max);
    if env_peak < 1e-4 {
        return empty;
    }

    let fps = ANALYSIS_SR / HOP as f32;
    let lag_min = (60.0 / 200.0 * fps).floor() as usize;
    let lag_max = (60.0 / 60.0 * fps).ceil() as usize;
    let max_lag = lag_max + 2;
    if n_frames <= max_lag * 2 {
        return empty;
    }

    let mut ac = vec![0.0f32; max_lag + 1];
    for lag in 1..=max_lag {
        let mut sum = 0.0f32;
        for i in lag..n_frames {
            sum += env[i] * env[i - lag];
        }
        ac[lag] = sum / (n_frames - lag) as f32;
    }

    let mut best_score = 0.0f32;
    let mut best_lag = lag_min;
    for lag in lag_min..=lag_max {
        let bpm = 60.0 * fps / lag as f32;
        if !(60.0..=200.0).contains(&bpm) {
            continue;
        }
        let mut score = ac[lag];
        // Reward candidates whose double period also repeats (real beats keep
        // aligning at 2× the beat period; random spikes do not).
        if lag * 2 <= max_lag {
            score += 0.5 * ac[lag * 2];
        }
        let prior = (-0.5 * ((bpm / 120.0).log2() / 0.85).powi(2)).exp();
        let score = score * (0.55 + 0.45 * prior);
        if score > best_score {
            best_score = score;
            best_lag = lag;
        }
    }
    if best_score <= 1e-9 {
        return empty;
    }

    let a = ac[best_lag.saturating_sub(1)];
    let b = ac[best_lag];
    let c = ac[best_lag + 1];
    let denom = a - 2.0 * b + c;
    let delta = if denom.abs() > 1e-12 {
        (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let refined_lag = best_lag as f32 + delta;
    let bpm = (60.0 * fps / refined_lag).clamp(60.0, 200.0);

    // Phase search: shift a comb of the estimated period across one beat and
    // keep the phase that lands on the most onset energy.
    let period = 60.0 * fps / bpm;
    let steps = (period * 8.0).ceil().max(4.0) as usize;
    let mut best_phase = 0.0f32;
    let mut best_phase_score = -1.0f32;
    for si in 0..steps {
        let phase = period * si as f32 / steps as f32;
        let mut score = 0.0f32;
        let mut pos = phase;
        while pos < (n_frames - 1) as f32 {
            score += sample_linear(&env, pos);
            pos += period;
        }
        if score > best_phase_score {
            best_phase_score = score;
            best_phase = phase;
        }
    }

    let mut grid: Vec<(f32, f32)> = Vec::new();
    let mut pos = best_phase;
    while pos < (n_frames - 1) as f32 {
        let t = pos * HOP as f32 / ANALYSIS_SR;
        if t >= 0.0 && t <= duration - 0.02 {
            grid.push((t, pos));
        }
        pos += period;
    }
    if grid.len() < 2 {
        return empty;
    }

    let mut onsets = Vec::with_capacity(grid.len());
    let mut energies = Vec::with_capacity(grid.len());
    for &(_, pf) in &grid {
        let mut max_env = 0.0f32;
        for dj in [-2i32, -1, 0, 1, 2] {
            let q = pf + dj as f32;
            if q >= 0.0 && q < (n_frames - 1) as f32 {
                max_env = max_env.max(sample_linear(&env, q));
            }
        }
        onsets.push(max_env);
        energies.push(sample_linear(&rms, pf));
    }
    let onset_ref = percentile(&onsets, 0.95).max(1e-6);
    let energy_ref = percentile(&energies, 0.95).max(1e-6);

    let beats: Vec<BeatPoint> = grid
        .iter()
        .zip(onsets.iter().zip(energies.iter()))
        .map(|(&(t, _), (&on, &en))| BeatPoint {
            time: t,
            strength: (0.6 * (on / onset_ref).min(1.0) + 0.4 * (en / energy_ref).min(1.0))
                .clamp(0.0, 1.0),
        })
        .collect();

    let first_strong = beats
        .iter()
        .find(|b| b.strength >= 0.3)
        .map(|b| b.time)
        .unwrap_or(beats[0].time);

    BeatAnalysis {
        bpm,
        offset_ms: first_strong * 1000.0,
        duration,
        beats,
    }
}

/// Deterministic rhythm-level generator. Same times/strengths produce the same
/// sequence on every run, so a song retry plays the identical drill.
pub fn build_beat_notes(times: &[f32], strengths: &[f32], duration: f32) -> Vec<BeatNote> {
    let count = times.len().min(strengths.len());
    if count == 0 || duration <= 0.0 {
        return Vec::new();
    }

    let mut seed = 0xcbf2_9ce4_8422_2325u64;
    for i in 0..count {
        seed = fnv_f32(seed, times[i]);
        seed = fnv_f32(seed, strengths[i]);
    }
    seed = fnv_f32(seed, duration);
    let mut rng = XorShift64::new(seed);

    // Typical beat interval drives how dense the drill can be.
    let mut gaps: Vec<f32> = times[..count]
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|dt| *dt > 0.05)
        .collect();
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let interval = if gaps.is_empty() {
        0.5
    } else {
        gaps[gaps.len() / 2]
    };
    // Fast songs take every other beat so the pace stays human.
    let stride = if interval < 0.32 { 2 } else { 1 };

    let mut notes: Vec<BeatNote> = Vec::new();
    let mut recent_slots: [Option<u8>; 2] = [None, None];
    let mut last_pos: Option<Vec3> = None;

    for i in (0..count).step_by(stride) {
        let t = times[i];
        let strength = strengths[i].clamp(0.0, 1.0);
        // Beats right at the start of the file are skipped: every target is
        // entitled to its full lead-in, so the first note can never spawn
        // already late.
        if t < BEAT_LEAD || t > duration - 0.15 || strength < BEAT_MIN_STRENGTH {
            continue;
        }
        let last_time = notes.last().map(|n| n.time).unwrap_or(-10.0);
        if t - last_time < BEAT_MIN_GAP {
            continue;
        }

        let radius = if strength < 0.35 {
            BEAT_RADIUS_BIG
        } else if strength < 0.7 {
            BEAT_RADIUS_MID
        } else {
            BEAT_RADIUS_SMALL
        };
        push_beat_note(
            &mut notes,
            &mut rng,
            t,
            radius,
            &mut recent_slots,
            &mut last_pos,
        );

        // Strong bars get an off-beat extra target when the gap allows it,
        // which makes loud sections of the song read as faster patterns.
        let bar_lo = i;
        let bar_hi = (i + 4).min(count);
        let bar_energy =
            strengths[bar_lo..bar_hi].iter().sum::<f32>() / (bar_hi - bar_lo).max(1) as f32;
        let half = interval * 0.5;
        let offbeat = t + half;
        if strength > 0.72
            && bar_energy > 0.55
            && half >= 0.25
            && offbeat <= duration - 0.15
            && rng.next_f32() < 0.35
        {
            let last_time = notes.last().map(|n| n.time).unwrap_or(-10.0);
            if offbeat - last_time >= BEAT_MIN_GAP {
                push_beat_note(
                    &mut notes,
                    &mut rng,
                    offbeat,
                    BEAT_RADIUS_MID,
                    &mut recent_slots,
                    &mut last_pos,
                );
            }
        }
    }

    // Extremely quiet tracks can filter everything out. Fall back to a sparse
    // grid on the first beats instead of leaving the mode unplayable.
    if notes.is_empty() && count > 0 {
        for i in (0..count).step_by(4) {
            let t = times[i];
            if t >= BEAT_LEAD && t <= duration - 0.15 {
                push_beat_note(
                    &mut notes,
                    &mut rng,
                    t,
                    BEAT_RADIUS_MID,
                    &mut recent_slots,
                    &mut last_pos,
                );
            }
        }
    }

    notes.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    notes
}

fn push_beat_note(
    notes: &mut Vec<BeatNote>,
    rng: &mut XorShift64,
    time: f32,
    radius: f32,
    recent_slots: &mut [Option<u8>; 2],
    last_pos: &mut Option<Vec3>,
) {
    let mut candidates: Vec<u8> = (0..BEAT_SLOTS as u8)
        .filter(|slot| !recent_slots.contains(&Some(*slot)))
        .collect();
    if candidates.is_empty() {
        candidates = (0..BEAT_SLOTS as u8).collect();
    }
    // Prefer a slot that forces a real flick away from the previous target.
    if let Some(prev) = *last_pos {
        let far: Vec<u8> = candidates
            .iter()
            .copied()
            .filter(|slot| beat_slot_pos(*slot).distance(prev) >= 2.0)
            .collect();
        if !far.is_empty() {
            candidates = far;
        }
    }
    let pick = candidates[(rng.next_u64() as usize) % candidates.len()];
    recent_slots[1] = recent_slots[0];
    recent_slots[0] = Some(pick);
    *last_pos = Some(beat_slot_pos(pick));
    notes.push(BeatNote {
        time,
        spawn_at: time - BEAT_LEAD,
        slot: pick,
        radius,
    });
}

fn fnv_f32(mut hash: u64, value: f32) -> u64 {
    for byte in value.to_bits().to_le_bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn percentile(values: &[f32], q: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((sorted.len() - 1) as f32 * q.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn sample_linear(values: &[f32], pos: f32) -> f32 {
    if values.is_empty() || pos < 0.0 {
        return 0.0;
    }
    let i0 = pos.floor() as usize;
    if i0 + 1 >= values.len() {
        return values[values.len() - 1];
    }
    let frac = pos - i0 as f32;
    values[i0] + (values[i0 + 1] - values[i0]) * frac
}

fn resample_to(samples: &[f32], sample_rate: u32, target: f32) -> Vec<f32> {
    if (sample_rate as f32 - target).abs() < 1.0 {
        return samples.to_vec();
    }
    let ratio = target / sample_rate as f32;
    let out_len = ((samples.len() as f32) * ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src = i as f32 / ratio;
        let i0 = src.floor() as usize;
        let frac = src - i0 as f32;
        let a = samples.get(i0).copied().unwrap_or(0.0);
        let b = samples.get(i0 + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

/// In-place radix-2 Cooley-Tukey FFT (power-of-two length).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two());
    let mut j = 0usize;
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
    let mut len = 2usize;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        let (w_sin, w_cos) = (ang.sin(), ang.cos());
        let mut start = 0usize;
        while start < n {
            let mut wr = 1.0f32;
            let mut wi = 0.0f32;
            let half = len / 2;
            for k in 0..half {
                let (ur, ui) = (re[start + k], im[start + k]);
                let (br, bi) = (re[start + k + half], im[start + k + half]);
                let vr = br * wr - bi * wi;
                let vi = br * wi + bi * wr;
                re[start + k] = ur + vr;
                im[start + k] = ui + vi;
                re[start + k + half] = ur - vr;
                im[start + k + half] = ui - vi;
                let next_wr = wr * w_cos - wi * w_sin;
                wi = wr * w_sin + wi * w_cos;
                wr = next_wr;
            }
            start += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthesizes a click track: a short decaying noise burst every `period`
    /// seconds, starting at `first` seconds.
    fn click_track(bpm: f32, seconds: f32, sample_rate: u32) -> Vec<f32> {
        let n = (seconds * sample_rate as f32) as usize;
        let mut out = vec![0.0f32; n];
        let period = 60.0 / bpm;
        let click_len = (0.012 * sample_rate as f32) as usize;
        let mut seed = 0x1234_5678u32;
        let mut t = 0.25f32;
        while t < seconds - 0.2 {
            let start = (t * sample_rate as f32) as usize;
            for i in 0..click_len {
                if start + i >= n {
                    break;
                }
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = ((seed >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0;
                let env = 1.0 - i as f32 / click_len as f32;
                out[start + i] += noise * env * 0.85;
            }
            t += period;
        }
        out
    }

    fn fft_peak_bin(samples: &[f32], sample_rate: u32) -> usize {
        let mut re = vec![0.0f32; FFT_SIZE];
        let mut im = vec![0.0f32; FFT_SIZE];
        for i in 0..FFT_SIZE.min(samples.len()) {
            re[i] = samples[i];
        }
        fft(&mut re, &mut im);
        let mut best = 1usize;
        let mut best_mag = 0.0f32;
        for k in 1..=FFT_SIZE / 2 {
            let mag = (re[k] * re[k] + im[k] * im[k]).sqrt();
            if mag > best_mag {
                best_mag = mag;
                best = k;
            }
        }
        let _ = sample_rate;
        best
    }

    #[test]
    fn fft_finds_tone_frequency() {
        // 1000 Hz at 8000 Hz sample rate = bin 128 with a 1024-point FFT.
        let samples: Vec<f32> = (0..FFT_SIZE)
            .map(|i| (std::f32::consts::TAU * 1000.0 * i as f32 / 8000.0).sin())
            .collect();
        assert_eq!(fft_peak_bin(&samples, 8000), 128);
    }

    #[test]
    fn detects_120_bpm_click_track() {
        let sr = 22050;
        let samples = click_track(120.0, 12.0, sr);
        let analysis = analyze_track(&samples, sr);
        assert!(
            analysis.bpm > 116.0 && analysis.bpm < 124.0,
            "bpm={}",
            analysis.bpm
        );
        assert!(analysis.beats.len() >= 18, "beats={}", analysis.beats.len());
        assert!(
            (analysis.offset_ms - 250.0).abs() < 45.0,
            "offset={}",
            analysis.offset_ms
        );
        assert!(analysis.beats.iter().any(|b| b.strength > 0.3));
    }

    #[test]
    fn detects_90_bpm_click_track() {
        let sr = 44100;
        let samples = click_track(90.0, 12.0, sr);
        let analysis = analyze_track(&samples, sr);
        assert!(
            analysis.bpm > 86.0 && analysis.bpm < 94.0,
            "bpm={}",
            analysis.bpm
        );
        assert!((analysis.duration - 12.0).abs() < 0.01);
    }

    #[test]
    fn silence_returns_no_beats() {
        let analysis = analyze_track(&vec![0.0f32; 22050 * 5], 22050);
        assert_eq!(analysis.bpm, 0.0);
        assert!(analysis.beats.is_empty());
    }

    #[test]
    fn level_generation_is_deterministic_and_spaced() {
        let times: Vec<f32> = (0..40).map(|i| 0.5 + i as f32 * 0.5).collect();
        let strengths: Vec<f32> = (0..40)
            .map(|i| if i % 4 == 0 { 0.95 } else { 0.5 })
            .collect();
        let a = build_beat_notes(&times, &strengths, 25.0);
        let b = build_beat_notes(&times, &strengths, 25.0);
        assert_eq!(a, b);
        assert!(a.len() >= 20);
        for pair in a.windows(2) {
            assert!(pair[1].time - pair[0].time >= BEAT_MIN_GAP - 1e-4);
            assert_ne!(pair[0].slot, pair[1].slot);
        }
        for note in &a {
            assert!(note.radius >= BEAT_RADIUS_SMALL);
            assert!(note.radius <= BEAT_RADIUS_BIG);
            assert!((note.spawn_at - (note.time - BEAT_LEAD)).abs() < 1e-5);
        }
        // Fast songs take every other beat.
        let fast: Vec<f32> = (0..40).map(|i| i as f32 * 0.28).collect();
        let fast_level = build_beat_notes(&fast, &vec![0.8; 40], 12.0);
        assert!(fast_level.windows(2).all(|w| w[1].time - w[0].time >= 0.28));
    }

    #[test]
    fn every_note_gets_its_full_lead_in() {
        // A beat before 0.28 s cannot spawn in time; it must be skipped rather
        // than appear already late at song time 0.
        let times = [0.05, 0.2, 0.3, 1.0, 1.5];
        let strengths = [0.9; 5];
        let notes = build_beat_notes(&times, &strengths, 3.0);
        assert!(!notes.is_empty());
        assert!(notes.iter().all(|note| note.spawn_at >= -1e-5));
        assert!(notes.iter().all(|note| note.time >= BEAT_LEAD));
        assert!(notes[0].time >= 0.3 - 1e-5);
    }

    #[test]
    fn quiet_beats_get_bigger_targets() {
        let times = [0.5, 1.5, 2.5];
        let quiet = build_beat_notes(&times, &[0.1, 0.1, 0.1], 3.0);
        let loud = build_beat_notes(&times, &[0.95, 0.95, 0.95], 3.0);
        assert!(quiet[0].radius > loud[0].radius);
    }

    #[test]
    fn different_times_change_the_generated_level() {
        let strengths = vec![0.8; 8];
        let a: Vec<f32> = (0..8).map(|i| 0.5 + i as f32 * 0.5).collect();
        let b: Vec<f32> = (0..8).map(|i| 0.5 + i as f32 * 0.6).collect();
        let la = build_beat_notes(&a, &strengths, 8.0);
        let lb = build_beat_notes(&b, &strengths, 8.0);
        assert_ne!(la, lb);
    }
}
