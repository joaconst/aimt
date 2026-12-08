/**
 * Single source of truth for the selectable SFX personalities. `storage.ts`
 * validates the saved id against this list and the settings tab builds its
 * cards from it, so adding a profile is one entry plus its voices.
 */
export const SOUND_PROFILES = [
  { id: "classic", label: "Actual", blurb: "El sonido original del trainer." },
  {
    id: "satisfying",
    label: "Satisfactorio",
    blurb: "Pop + ding + grave, sube con la racha.",
  },
  {
    id: "competitive",
    label: "Competitivo",
    blurb: "Ding de headshot, seco y sin cola.",
  },
  { id: "asmr", label: "ASMR / Tacto", blurb: "Clicks suaves y cortos, sin tono." },
  { id: "bass", label: "Grave", blurb: "Sub-grave contundente, pocos agudos." },
] as const;

export type SoundProfile = (typeof SOUND_PROFILES)[number]["id"];

export function isSoundProfile(value: string | null): value is SoundProfile {
  return SOUND_PROFILES.some((profile) => profile.id === value);
}
