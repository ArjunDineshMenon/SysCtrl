import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { externalizeInlineCsp } from './postbuild-csp.mjs';

test('externalizes inline scripts into hashed /_next/static/inline files and preserves external scripts', () => {
  const dir = mkdtempSync(join(tmpdir(), 'sysctrl-csp-'));
  try {
    mkdirSync(join(dir, 'downloads'), { recursive: true });
    writeFileSync(
      join(dir, 'downloads', 'index.html'),
      '<!doctype html><html><head><script src="/_next/static/main.js" async=""></script></head><body><script>(self.__next_f=self.__next_f||[]).push([1,"hello"])</script></body></html>',
    );
    const result = externalizeInlineCsp({ outDir: dir, basePath: '/SysCtrl/', forbidInlineStyles: true });
    assert.equal(result.extractedScripts, 1);
    const updated = readFileSync(join(dir, 'downloads', 'index.html'), 'utf8');
    assert.match(updated, /<script src="\/SysCtrl\/_next\/static\/inline\/[a-f0-9]{16}\.js"><\/script>/);
    assert.doesNotMatch(updated, /<script\b(?![^>]*\bsrc=)[^>]*>/i);
    assert.match(updated, /<script src="\/_next\/static\/main\.js" async=""><\/script>/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('rejects inline style attributes when forbidInlineStyles is enabled', () => {
  const dir = mkdtempSync(join(tmpdir(), 'sysctrl-csp-style-'));
  try {
    writeFileSync(join(dir, 'index.html'), '<!doctype html><html><body><div style="color:red">hi</div></body></html>');
    assert.throws(() => externalizeInlineCsp({ outDir: dir, forbidInlineStyles: true }), /inline style attribute/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
