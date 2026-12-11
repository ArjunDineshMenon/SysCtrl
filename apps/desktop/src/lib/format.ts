'use client';

import { isTauri, invoke } from '@tauri-apps/api/core';
export { bytes, csvCell, number } from '@sysctrl/shared/format';

export async function download(name: string, text: string, type = 'application/json') {
  if (typeof window !== 'undefined' && isTauri()) {
    await invoke('export_file', { name, contents: text });
    return;
  }
  const url = URL.createObjectURL(new Blob([text], { type }));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
