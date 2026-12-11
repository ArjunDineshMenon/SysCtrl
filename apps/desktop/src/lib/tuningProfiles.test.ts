import { beforeEach, expect, test } from 'vitest';
import { readProfiles, saveProfile, type TuningDraft } from './tuningProfiles';
const data = new Map<string, string>();
beforeEach(() => { data.clear(); Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: (key: string) => data.get(key) ?? null, setItem: (key: string, value: string) => data.set(key, value) } }); });
const draft: TuningDraft = { power: '90.5', graphics: '100', voltage: '', target: '' };
test('five GPU-specific slots persist and clearing preserves other slots', () => {
  saveProfile('GPU-one', 1, draft); saveProfile('GPU-one', 3, { ...draft, graphics: '-100' });
  expect(readProfiles('GPU-one')[1]).toEqual(draft); expect(readProfiles('GPU-two')).toEqual(Array(5).fill(null));
  saveProfile('GPU-one', 1, null); expect(readProfiles('GPU-one')[1]).toBeNull(); expect(readProfiles('GPU-one')[3]?.graphics).toBe('-100');
});
test('legacy memory offsets are discarded while remaining drafts survive', () => {
  data.set('sysctrl-tuning-profiles-v1:GPU-one', JSON.stringify([{ ...draft, memory: '-50' }, null, null, null, null]));
  expect(readProfiles('GPU-one')[0]).toEqual(draft);
  saveProfile('GPU-one', 1, { ...draft, memory: '-90' } as TuningDraft);
  expect(data.get('sysctrl-tuning-profiles-v1:GPU-one')).not.toContain('memory');
});
test('malformed, oversized, and nonnumeric saved drafts are discarded', () => {
  for (const raw of ['{', '1', '[]', 'x'.repeat(4097), JSON.stringify([{ ...draft, voltage: '<script>' }, null, null, null, null])]) {
    data.set('sysctrl-tuning-profiles-v1:GPU-one', raw); expect(readProfiles('GPU-one')).toEqual(Array(5).fill(null));
  }
  expect(() => saveProfile('GPU-one', -1, draft)).toThrow();
  expect(() => saveProfile('GPU-one', 0, { ...draft, power: 'NaN' })).toThrow();
});
