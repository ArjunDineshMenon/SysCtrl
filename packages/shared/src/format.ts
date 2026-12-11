export const number = (value: number | null | undefined, unit = '', precision = 0) => value == null || !Number.isFinite(value) ? 'Unavailable' : `${value.toFixed(precision)}${unit}`;
export function bytes(value: number | null | undefined): string {
  if (value == null || !Number.isFinite(value)) return 'Unavailable';
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB']; let v = value; let i = 0;
  while (Math.abs(v) >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(i > 1 ? 1 : 0)} ${units[i]}`;
}
export function csvCell(value: unknown): string {
  const text = String(value ?? ''); const safe = /^[=+@\-\t\r]/.test(text) ? `'${text}` : text;
  return `"${safe.replaceAll('"', '""')}"`;
}
