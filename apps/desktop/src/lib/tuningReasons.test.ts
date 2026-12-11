import { expect, test } from 'vitest';
import { cpuCapReason, reviewReason } from './tuningReasons';

test('Review explains permissions, invalid values, steps and unchanged settings', () => {
  expect(reviewReason('90', 100, 80, 150, 0.001, 'Administrator required')).toBe('Administrator required');
  for (const input of ['', ' ', 'NaN', 'Infinity', 'oops']) expect(reviewReason(input, 100, 80, 150, 1, null)).toContain('finite');
  expect(reviewReason('79', 100, 80, 150, 1, null)).toContain('from 80 to 150');
  expect(reviewReason('100', 100, 80, 150, 1, null)).toContain('unchanged');
  expect(reviewReason('101.1', 100, 80, 150, 1, null)).toContain('increments');
  expect(reviewReason('90.5', 100, 80, 150, 0.001, null)).toBeNull();
  expect(reviewReason('120', 100, 150, 80, 1, null)).toContain('invalid range');
});
test('CPU cap validation accepts no cap and documented bounds; rejects unsafe and fractional inputs', () => {
  for (const value of ['0', '100', '2400', '64000']) expect(cpuCapReason(value)).toBeNull();
  for (const value of ['', ' ', '-1', '99', '64001', '2500.5', 'NaN', 'Infinity', '9007199254740992']) expect(cpuCapReason(value)).not.toBeNull();
});
