/** A visible explanation accompanies every disabled Review button. */
export function reviewReason(value: string, current: number, min: number, max: number, step: number, blocked: string | null): string | null {
  if (blocked) return blocked;
  const n = Number(value);
  if (!value.trim() || !Number.isFinite(n)) return 'Enter a finite numeric value.';
  if (min > max || step <= 0) return 'The driver returned an invalid range. Refresh hardware.';
  if (n < min || n > max) return `Enter a value from ${min} to ${max}.`;
  const steps = (n - min) / step;
  if (Math.abs(steps - Math.round(steps)) > 0.000001) return `Use increments of ${step}.`;
  if (n === current) return 'The selected value is unchanged.';
  return null;
}
export function cpuCapReason(value: string): string | null {
  if (!/^\d+$/.test(value) || !Number.isSafeInteger(Number(value))) return 'Enter a whole number of MHz.';
  const n = Number(value);
  return n === 0 || (n >= 100 && n <= 64000) ? null : 'Use 0 for no cap, or 100–64000 MHz.';
}
