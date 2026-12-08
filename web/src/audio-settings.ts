import type { SoundEngine } from "./audio";
import { byId } from "./dom";
import { SOUND_PROFILES, type SoundProfile } from "./sound-profiles";
import {
  loadSoundProfile,
  loadVolume,
  saveSoundProfile,
  saveVolume,
} from "./storage";

/**
 * Wires the Sonido group in the settings tab: profile cards, master volume and
 * a short preview. Runs while the menu is open, so the preview also unlocks the
 * AudioContext on the user gesture that changes a setting.
 */
export function setupAudioSettings(sound: SoundEngine): void {
  const grid = byId<HTMLElement>("sound-profiles");
  const volumeInput = byId<HTMLInputElement>("audio-volume");
  const volumeOut = byId<HTMLOutputElement>("audio-volume-out");
  const previewBtn = byId<HTMLButtonElement>("audio-preview");
  const buttons: HTMLButtonElement[] = [];

  function paintProfile(profile: SoundProfile): void {
    for (const btn of buttons) {
      const active = btn.dataset.sound === profile;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    }
  }

  function paintVolume(value: number): void {
    const label = value === 0 ? "Mudo" : `${value}%`;
    volumeOut.textContent = label;
    volumeInput.setAttribute("aria-valuetext", label);
  }

  grid.textContent = "";
  for (const entry of SOUND_PROFILES) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "sound-card";
    btn.dataset.sound = entry.id;
    btn.setAttribute("aria-pressed", "false");

    const label = document.createElement("span");
    label.className = "sound-card-label";
    label.textContent = entry.label;
    const blurb = document.createElement("span");
    blurb.className = "sound-card-blurb";
    blurb.textContent = entry.blurb;

    btn.append(label, blurb);
    btn.addEventListener("click", () => {
      sound.setProfile(entry.id);
      saveSoundProfile(entry.id);
      paintProfile(entry.id);
      sound.preview();
    });
    grid.append(btn);
    buttons.push(btn);
  }

  const profile = loadSoundProfile();
  let volume = loadVolume();

  sound.setProfile(profile);
  sound.setVolume(volume);
  paintProfile(profile);
  volumeInput.value = String(volume);
  paintVolume(volume);

  volumeInput.addEventListener("input", () => {
    volume = Number(volumeInput.value);
    sound.setVolume(volume);
    paintVolume(volume);
  });

  volumeInput.addEventListener("change", () => {
    saveVolume(volume);
    sound.preview();
  });

  previewBtn.addEventListener("click", () => sound.preview());
}
