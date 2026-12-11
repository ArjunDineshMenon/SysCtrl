import { expect, it } from 'vitest';
import { bytes, csvCell, number } from './format';
it('does not label unknown readings as zero', () => { expect(number(null, '%')).toBe('Unavailable'); expect(number(0, '%')).toBe('0%'); expect(bytes(undefined)).toBe('Unavailable'); });
it('uses binary units consistently', () => { expect(bytes(1048576)).toBe('1.0 MiB'); });
it('escapes CSV and neutralizes spreadsheet formulas', () => { expect(csvCell('=HYPERLINK("bad")')).toBe('"\'=HYPERLINK(""bad"")"'); expect(csvCell('a,b')).toBe('"a,b"'); });
