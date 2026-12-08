import type { SoundProfile } from "./sound-profiles";

/** One oscillator voice: exponential pitch glide plus a percussive envelope. */
export interface ToneVoice {
  type: OscillatorType;
  from: number;
  to?: number;
  /** Time the pitch takes to reach `to`; defaults to `duration`. */
  glide?: number;
  peak: number;
  delay?: number;
  duration: number;
}

/** One filtered noise burst, used for clicks and "tick" layers. */
export interface NoiseVoice {
  filter: BiquadFilterType;
  frequency: number;
  q?: number;
  peak: number;
  delay?: number;
  duration: number;
}

/** Scheduling surface the profiles paint on; implemented by `SoundEngine`. */
export interface SfxBus {
  tone(voice: ToneVoice): void;
  noise(voice: NoiseVoice): void;
}

export interface SfxProfile {
  shot(bus: SfxBus): void;
  hit(bus: SfxBus, streak: number): void;
  miss(bus: SfxBus): void;
  movePenalty(bus: SfxBus): void;
  trackingTick(bus: SfxBus): void;
}

/** Semitone steps layered on the Satisfactorio pop so a streak climbs a scale. */
const PENTATONIC_STEPS = [0, 2, 4, 7, 9, 12, 14, 16, 19, 21, 24];

function semitone(base: number, steps: number): number {
  return base * 2 ** (steps / 12);
}

const classic: SfxProfile = {
  shot(bus) {
    bus.tone({ type: "triangle", from: 190, to: 52, glide: 0.045, peak: 0.14, duration: 0.05 });
  },
  hit(bus, streak) {
    const pitch = 780 + Math.min(streak, 12) * 32;
    bus.tone({
      type: "sine",
      from: pitch,
      to: pitch * 1.28,
      glide: 0.06,
      peak: 0.16,
      duration: 0.09,
    });
  },
  miss(bus) {
    bus.tone({ type: "sine", from: 220, to: 132, glide: 0.09, peak: 0.06, duration: 0.1 });
  },
  movePenalty(bus) {
    bus.tone({
      type: "sawtooth",
      from: 125,
      to: 68,
      glide: 0.07,
      peak: 0.08,
      duration: 0.075,
    });
  },
  trackingTick(bus) {
    bus.tone({ type: "sine", from: 980, peak: 0.055, duration: 0.035 });
  },
};

const satisfying: SfxProfile = {
  shot(bus) {
    bus.noise({ filter: "highpass", frequency: 1800, peak: 0.055, duration: 0.026 });
    bus.tone({ type: "sine", from: 1500, to: 950, peak: 0.05, duration: 0.035 });
  },
  hit(bus, streak) {
    // Layered on purpose: crystalline pop + headshot ding + sub thump, tuned up
    // a pentatonic step per streak so a good run sounds melodic.
    const base = semitone(784, PENTATONIC_STEPS[Math.min(streak, PENTATONIC_STEPS.length - 1)]);
    bus.tone({ type: "sine", from: base, peak: 0.12, duration: 0.1 });
    bus.tone({ type: "sine", from: base * 2, peak: 0.045, duration: 0.075 });
    bus.tone({ type: "triangle", from: base * 2.99, peak: 0.028, delay: 0.008, duration: 0.07 });
    bus.tone({ type: "sine", from: 92, to: 78, peak: 0.1, duration: 0.08 });
    bus.noise({ filter: "highpass", frequency: 4200, peak: 0.022, delay: 0.004, duration: 0.016 });
  },
  miss(bus) {
    bus.tone({ type: "sine", from: 150, to: 96, peak: 0.055, duration: 0.075 });
    bus.tone({ type: "triangle", from: 74, to: 62, peak: 0.03, duration: 0.06 });
  },
  movePenalty(bus) {
    bus.tone({ type: "square", from: 104, to: 74, peak: 0.04, duration: 0.045 });
  },
  trackingTick(bus) {
    bus.tone({ type: "sine", from: 1680, peak: 0.032, duration: 0.018 });
    bus.noise({ filter: "highpass", frequency: 5200, peak: 0.012, duration: 0.008 });
  },
};

const competitive: SfxProfile = {
  shot(bus) {
    // Dry click: no low tail, so repeated shots never smear into each other.
    bus.noise({ filter: "highpass", frequency: 2500, peak: 0.04, duration: 0.02 });
    bus.tone({ type: "sine", from: 2200, to: 1500, peak: 0.035, duration: 0.022 });
  },
  hit(bus) {
    // Fixed pitch on purpose: a competitive hit reads the same every time.
    bus.tone({ type: "triangle", from: 2600, peak: 0.12, duration: 0.055 });
    bus.tone({ type: "sine", from: 3900, peak: 0.04, duration: 0.045 });
    bus.noise({ filter: "highpass", frequency: 6500, peak: 0.015, duration: 0.01 });
  },
  miss(bus) {
    bus.tone({ type: "sine", from: 180, to: 120, peak: 0.03, duration: 0.05 });
  },
  movePenalty(bus) {
    bus.tone({ type: "square", from: 92, to: 70, peak: 0.028, duration: 0.035 });
  },
  trackingTick(bus) {
    bus.tone({ type: "sine", from: 1400, peak: 0.024, duration: 0.012 });
  },
};

const asmr: SfxProfile = {
  shot(bus) {
    bus.noise({ filter: "highpass", frequency: 1200, peak: 0.028, duration: 0.012 });
  },
  hit(bus) {
    // Two soft taps: tactile feedback without any musical pitch.
    bus.noise({ filter: "highpass", frequency: 2000, peak: 0.04, duration: 0.014 });
    bus.noise({ filter: "highpass", frequency: 2600, peak: 0.025, delay: 0.012, duration: 0.012 });
    bus.tone({ type: "sine", from: 2400, peak: 0.015, delay: 0.004, duration: 0.01 });
  },
  miss(bus) {
    bus.noise({ filter: "lowpass", frequency: 420, peak: 0.02, duration: 0.02 });
  },
  movePenalty(bus) {
    bus.noise({ filter: "lowpass", frequency: 300, peak: 0.018, duration: 0.012 });
  },
  trackingTick(bus) {
    bus.tone({ type: "sine", from: 2100, peak: 0.018, duration: 0.01 });
    bus.noise({ filter: "highpass", frequency: 6000, peak: 0.008, duration: 0.006 });
  },
};

const bass: SfxProfile = {
  shot(bus) {
    bus.tone({ type: "sine", from: 140, to: 45, glide: 0.05, peak: 0.16, duration: 0.06 });
    bus.noise({ filter: "highpass", frequency: 1600, peak: 0.03, duration: 0.01 });
  },
  hit(bus, streak) {
    // A little lift per streak keeps the sub from feeling static.
    const lift = 1 + Math.min(streak, 10) * 0.02;
    bus.tone({ type: "sine", from: 58 * lift, to: 58 * lift, peak: 0.14, duration: 0.14 });
    bus.tone({ type: "sine", from: 116 * lift, peak: 0.05, duration: 0.1 });
    bus.noise({ filter: "highpass", frequency: 2500, peak: 0.02, duration: 0.008 });
  },
  miss(bus) {
    bus.tone({ type: "sine", from: 70, to: 45, peak: 0.05, duration: 0.09 });
  },
  movePenalty(bus) {
    bus.tone({ type: "square", from: 70, to: 52, peak: 0.045, duration: 0.055 });
  },
  trackingTick(bus) {
    bus.tone({ type: "sine", from: 300, peak: 0.03, duration: 0.02 });
    bus.tone({ type: "sine", from: 90, peak: 0.02, duration: 0.03 });
  },
};

export const SFX_PROFILES: Record<SoundProfile, SfxProfile> = {
  classic,
  satisfying,
  competitive,
  asmr,
  bass,
};
