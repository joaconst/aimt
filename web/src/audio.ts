import {
  SFX_PROFILES,
  type NoiseVoice,
  type SfxBus,
  type ToneVoice,
} from "./sfx-profiles";
import type { SoundProfile } from "./sound-profiles";

export class SoundEngine implements SfxBus {
  private ctx: AudioContext | null = null;
  /** Every SFX is routed through this node so the volume slider is one knob. */
  private master: GainNode | null = null;
  /** Reused white noise, shaped per burst instead of allocating one buffer each time. */
  private noiseBuffer: AudioBuffer | null = null;
  private profile: SoundProfile = "classic";
  private volume = 100;

  setProfile(profile: SoundProfile): void {
    this.profile = profile;
  }

  /** Master volume, 0–100. Applies immediately when the context exists. */
  setVolume(value: number): void {
    this.volume = Math.min(100, Math.max(0, Math.round(value)));
    if (this.ctx && this.master) {
      this.master.gain.setTargetAtTime(
        this.gainForVolume(),
        this.ctx.currentTime,
        0.01
      );
    }
  }

  /** Short audition of the active profile (shot + hit). */
  preview(): void {
    this.playShot();
    window.setTimeout(() => this.playHit(0), 60);
  }

  /** Shared AudioContext (created lazily and resumed). Music playback reuses it. */
  context(): AudioContext | null {
    return this.ensureContext();
  }

  tone(voice: ToneVoice): void {
    const ctx = this.ctx;
    const master = this.master;
    if (!ctx || !master) return;

    const start = ctx.currentTime + (voice.delay ?? 0);
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = voice.type;
    osc.frequency.setValueAtTime(voice.from, start);
    if (voice.to !== undefined && voice.to !== voice.from) {
      osc.frequency.exponentialRampToValueAtTime(
        voice.to,
        start + (voice.glide ?? voice.duration)
      );
    }

    const attack = Math.min(0.002, voice.duration * 0.4);
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.exponentialRampToValueAtTime(voice.peak, start + attack);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + voice.duration);

    osc.connect(gain);
    gain.connect(master);
    osc.start(start);
    osc.stop(start + voice.duration + 0.02);
  }

  noise(voice: NoiseVoice): void {
    const ctx = this.ctx;
    const master = this.master;
    if (!ctx || !master) return;

    const start = ctx.currentTime + (voice.delay ?? 0);
    const buffer = this.getNoiseBuffer(ctx);
    const src = ctx.createBufferSource();
    src.buffer = buffer;

    const filter = ctx.createBiquadFilter();
    filter.type = voice.filter;
    filter.frequency.value = voice.frequency;
    if (voice.q !== undefined) filter.Q.value = voice.q;

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.exponentialRampToValueAtTime(voice.peak, start + 0.0015);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + voice.duration);

    src.connect(filter);
    filter.connect(gain);
    gain.connect(master);

    // Random offset so repeated shots never replay the same noise grains.
    const maxOffset = Math.max(0, buffer.duration - voice.duration - 0.02);
    src.start(start, Math.random() * maxOffset, voice.duration + 0.01);
  }

  playShot(): void {
    if (!this.ensureContext()) return;
    SFX_PROFILES[this.profile].shot(this);
  }

  playHit(streak: number): void {
    if (!this.ensureContext()) return;
    SFX_PROFILES[this.profile].hit(this, streak);
  }

  playMiss(): void {
    if (!this.ensureContext()) return;
    SFX_PROFILES[this.profile].miss(this);
  }

  playMovePenalty(): void {
    if (!this.ensureContext()) return;
    SFX_PROFILES[this.profile].movePenalty(this);
  }

  playTrackingTick(): void {
    if (!this.ensureContext()) return;
    SFX_PROFILES[this.profile].trackingTick(this);
  }

  private gainForVolume(): number {
    // Slight perceptual taper: the top half of the slider is fine control.
    return (this.volume / 100) ** 1.35;
  }

  private ensureContext(): AudioContext | null {
    if (!this.ctx) {
      const AudioCtx =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtx) return null;
      this.ctx = new AudioCtx();
      this.master = this.ctx.createGain();
      this.master.gain.value = this.gainForVolume();
      this.master.connect(this.ctx.destination);
    }
    if (this.ctx.state === "suspended") {
      void this.ctx.resume();
    }
    return this.ctx;
  }

  private getNoiseBuffer(ctx: AudioContext): AudioBuffer {
    if (this.noiseBuffer) return this.noiseBuffer;
    const frames = Math.floor(ctx.sampleRate * 0.25);
    const buffer = ctx.createBuffer(1, frames, ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < frames; i += 1) {
      data[i] = Math.random() * 2 - 1;
    }
    this.noiseBuffer = buffer;
    return buffer;
  }
}
