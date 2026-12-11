'use client';

import { useState } from 'react';
import Link from 'next/link';
import { architectureName, platformName } from '@sysctrl/shared/site';

export interface DownloadArtifact {
  platform: string;
  arch: string;
  format: string;
  url: string;
  sha256: string;
  minimum_os: string;
  size_bytes: number;
}

const platforms = ['windows', 'linux', 'macos'] as const;

export default function DownloadPicker({
  downloads,
  version,
  isPreview,
  downloadOrigin,
}: {
  downloads: DownloadArtifact[];
  version: string;
  isPreview: boolean;
  downloadOrigin: string;
}) {
  const [selectedPlatform, setSelectedPlatform] = useState<string>('windows');
  const [selectedArchByPlatform, setSelectedArchByPlatform] = useState<Record<string, string>>(() => {
    const initial: Record<string, string> = {};
    for (const platform of platforms) {
      const first = downloads.find(d => d.platform === platform);
      if (first) initial[platform] = first.arch;
    }
    return initial;
  });

  const downloadUrl = (url: string) =>
    downloadOrigin ? new URL(`installers/${new URL(url).pathname.split('/').pop()}`, downloadOrigin).toString() : url;

  return (
    <section className="download-picker" aria-label="Choose a SysCtrl download">
      <div className="os-picker" role="group" aria-label="Operating system">
        {platforms.map(platform => (
          <button
            key={platform}
            type="button"
            className="os-choice"
            data-platform={platform}
            aria-pressed={selectedPlatform === platform ? 'true' : 'false'}
            onClick={() => setSelectedPlatform(platform)}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5">
              {platform === 'windows' ? (
                <path d="M3 5l8-1v7H3zM13 3.8l8-1V11h-8zM3 13h8v7l-8-1zM13 13h8v8.2l-8-1z" />
              ) : platform === 'linux' ? (
                <>
                  <path d="M7 17c-3 4-5 2-3 0l3-5V8a5 5 0 0110 0v4l3 5c2 2 0 4-3 0M7 17c0 4 10 4 10 0M8 11l4 2 4-2" />
                  <path d="M10 8v1M14 8v1" />
                </>
              ) : (
                <>
                  <rect x="3" y="4" width="18" height="13" rx="2" />
                  <path d="M8 21h8M12 17v4" />
                </>
              )}
            </svg>
            {platformName(platform)}
          </button>
        ))}
      </div>

      {platforms.map(platform => {
        const artifacts = downloads.filter(d => d.platform === platform);
        const arches = [...new Set(artifacts.map(d => d.arch))];
        const activeArch = selectedArchByPlatform[platform] ?? arches[0] ?? '';

        return (
          <article
            key={platform}
            className="download-panel"
            data-download-panel={platform}
            hidden={selectedPlatform !== platform}
          >
            <div className="download-heading">
              <div>
                <span className="eyebrow">SYSCTRL FOR {platformName(platform).toUpperCase()}</span>
                <h2>{artifacts.length ? 'A clearer view awaits.' : 'A little more time.'}</h2>
              </div>
              <span className="tag">
                {artifacts.length ? `${isPreview ? 'Development preview' : 'Release'} · ${version}` : 'No public build yet'}
              </span>
            </div>

            {artifacts.length > 0 ? (
              <>
                <label className="architecture-label" htmlFor={`architecture-${platform}`}>
                  Your processor architecture
                </label>
                <select
                  id={`architecture-${platform}`}
                  data-architecture-picker={platform}
                  value={activeArch}
                  onChange={e =>
                    setSelectedArchByPlatform(prev => ({ ...prev, [platform]: e.target.value }))
                  }
                >
                  {arches.map(arch => (
                    <option key={arch} value={arch}>
                      {architectureName(arch)}
                    </option>
                  ))}
                </select>
                <div className="artifact-list">
                  {artifacts.map(d => (
                    <div
                      key={`${d.platform}-${d.arch}-${d.format}`}
                      className="download-option"
                      data-architecture={d.arch}
                      hidden={d.arch !== activeArch}
                    >
                      <div className="artifact-summary">
                        <div>
                          <h3>
                            {d.format} {platform === 'windows' ? 'installer' : 'package'}
                          </h3>
                          <p>
                            {architectureName(d.arch)} · {(d.size_bytes / 1048576).toFixed(1)} MB
                          </p>
                        </div>
                        <a className="button primary" href={downloadUrl(d.url)}>
                          Download {d.format} <span aria-hidden="true">↓</span>
                        </a>
                      </div>
                      <p className="minimum-os">Requires {d.minimum_os}</p>
                      <details>
                        <summary>Verify this download</summary>
                        <p>
                          Compare the SHA-256 checksum of your downloaded file with this value. A checksum verifies file integrity; it does not establish publisher identity.
                        </p>
                        <code>{d.sha256}</code>
                      </details>
                    </div>
                  ))}
                </div>
                {isPreview && (
                  <div className="release-note">
                    <strong>Unsigned development preview.</strong>
                    <p>
                      These installers are unsigned. macOS builds are not notarized. Hardware coverage and long-term stability testing are ongoing; review the release notes and known issues before installing.
                    </p>
                  </div>
                )}
              </>
            ) : (
              <div className="empty-download">
                <span className="empty-symbol" aria-hidden="true">◌</span>
                <p>
                  {platform === 'macos'
                    ? 'macOS builds need native validation before we offer a public download.'
                    : platform === 'linux'
                      ? 'Linux builds are being prepared and validated. There is no published package in the release manifest yet.'
                      : 'A Windows preview is in development. There is no published installer in the release manifest yet.'}
                </p>
                <Link className="text-link" href="/roadmap/">
                  See what’s next <span aria-hidden="true">↗</span>
                </Link>
              </div>
            )}
          </article>
        );
      })}

      <div className="download-footer">
        <Link href="/changelog/">Release notes</Link>
        <Link href="/docs/">Installation guide</Link>
        <Link href="/support/">Need a hand?</Link>
      </div>
    </section>
  );
}
