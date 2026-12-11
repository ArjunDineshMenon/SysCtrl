/** Five bounded local drafts per GPU. Loading a draft never sends a hardware command. */
export interface TuningDraft { power: string; graphics: string; voltage: string; target: string }
export type TuningProfiles = (TuningDraft | null)[];
const fields = ['power', 'graphics', 'voltage', 'target'] as const;
function key(device: string) { return `sysctrl-tuning-profiles-v1:${device}`; }
export function readProfiles(device: string): TuningProfiles {
  try {
    const raw = localStorage.getItem(key(device)); if (!raw || raw.length > 4096) return Array(5).fill(null);
    const value: unknown = JSON.parse(raw);
    if (!Array.isArray(value) || value.length !== 5) return Array(5).fill(null);
    const clean = value.map(slot => slot && typeof slot === 'object' && fields.every(field => typeof slot[field] === 'string' && slot[field].length <= 16 && /^-?\d*(\.\d*)?$/.test(slot[field])) ? Object.fromEntries(fields.map(field => [field, slot[field]])) as unknown as TuningDraft : null);
    if (value.some(slot => slot && typeof slot === 'object' && 'memory' in slot)) {
      try { localStorage.setItem(key(device), JSON.stringify(clean)); } catch { /* Drafts can still be read when storage is read-only. */ }
    }
    return clean;
  } catch { return Array(5).fill(null); }
}
export function saveProfile(device: string, slot: number, draft: TuningDraft | null): TuningProfiles {
  if (!Number.isInteger(slot) || slot < 0 || slot > 4) throw new Error('Choose a profile from 1 to 5.');
  if (draft && !fields.every(field => draft[field].length <= 16 && /^-?\d*(\.\d*)?$/.test(draft[field]))) throw new Error('Enter valid numeric settings before saving a profile.');
const next = readProfiles(device); next[slot] = draft ? Object.fromEntries(fields.map(field => [field, draft[field]])) as unknown as TuningDraft : null;
  localStorage.setItem(key(device), JSON.stringify(next)); return next;
}
