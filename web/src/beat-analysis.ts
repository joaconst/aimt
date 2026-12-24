import { analyze_track } from "./wasm/aim_engine";

/** Rhythm rounds use at most this many seconds from the start of the song. */
export const MAX_BEAT_SECONDS = 300;

export interface BeatPoint {
  time: number;
  strength: number;
}

export interface BeatAnalysisData {
  bpm: number;
  offsetMs: number;
  duration: number;
  beats: BeatPoint[];
}

interface RawBeatAnalysis {
  bpm?: number;
  offset_ms?: number;
  duration?: number;
  beats?: Array<{ time?: number; strength?: number }>;
}

/**
 * Downmixes the decoded buffer to mono (first `MAX_BEAT_SECONDS`) and runs the
 * Rust FFT/onset/tempo analysis compiled into the engine wasm.
 */
export function analyzeAudioBuffer(buffer: AudioBuffer): BeatAnalysisData {
  const sampleRate = buffer.sampleRate;
  const frames = Math.min(buffer.length, Math.floor(sampleRate * MAX_BEAT_SECONDS));
  const mono = new Float32Array(frames);
  const channels = buffer.numberOfChannels;
  for (let c = 0; c < channels; c += 1) {
    const channel = buffer.getChannelData(c);
    for (let i = 0; i < frames; i += 1) mono[i] += channel[i];
  }
  if (channels > 1) {
    const scale = 1 / channels;
    for (let i = 0; i < frames; i += 1) mono[i] *= scale;
  }

  const raw = analyze_track(mono, sampleRate) as RawBeatAnalysis;
  const duration = Math.min(
    frames / sampleRate,
    Math.max(0, Number(raw.duration) || frames / sampleRate)
  );
  const bpm = Number.isFinite(raw.bpm) ? Number(raw.bpm) : 0;
  const offsetMs = Number.isFinite(raw.offset_ms) ? Number(raw.offset_ms) : 0;
  const beats: BeatPoint[] = Array.isArray(raw.beats)
    ? raw.beats
        .map((beat) => ({
          time: Number(beat?.time),
          strength: Math.min(1, Math.max(0, Number(beat?.strength) || 0)),
        }))
        .filter((beat) => Number.isFinite(beat.time) && beat.time >= 0 && beat.time <= duration)
    : [];

  return { bpm, offsetMs, duration, beats };
}
