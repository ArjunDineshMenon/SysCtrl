import release from '../../../../../public/releases.json';
import { windowsPartitionEditorAvailable, windowsStorageToolsAvailable, windowsToolsAvailable } from '@sysctrl/shared/site';
import DownloadPicker, { type DownloadArtifact } from '../../components/DownloadPicker';
import { siteMetadata } from '../../lib/metadata';

export const metadata = siteMetadata({
  title: 'Download SysCtrl — Find your platform',
  description: 'Choose Windows, Linux, or macOS and find the available SysCtrl build, requirements, and file checksum.',
  path: 'downloads/',
});

export default function DownloadsPage() {
  const downloads = release.downloads as DownloadArtifact[];
  const isPreview = release.channel !== 'stable';
  const downloadOrigin = process.env.SITE_DOWNLOAD_ORIGIN || '';

  return (
    <>
      <section className="page-title centered">
        <span className="eyebrow">MAKE YOURSELF AT HOME</span>
        <h1>Your computer.<br /><em>Your download.</em></h1>
        <p>Choose your operating system. We’ll show exactly what’s available.</p>
      </section>
      <DownloadPicker
        downloads={downloads}
        version={release.version}
        isPreview={isPreview}
        downloadOrigin={downloadOrigin}
      />
      <section className="download-details">
        <article>
          <h3>Honest about your hardware</h3>
          <p>Available readings depend on your OS, drivers, and sensors. Missing readings are explained, rather than shown as zero.</p>
        </article>
        <article>
          <h3>{windowsToolsAvailable ? 'More control on Windows' : 'Advanced tools come later'}</h3>
          <p>
            {windowsPartitionEditorAvailable
              ? 'Windows adds a popup partition editor with draggable edges and size sliders, plus named drive creation and adjacent-space extension. Moving partitions and left-side resizing are recovery previews only; an executable relocation engine is not available. Existing hardware tuning remains device-dependent.'
              : windowsStorageToolsAvailable
                ? 'Windows adds guided partition expansion checks, non-formatting rename, drive optimization, and online NTFS error scans. Partition moving and OS-to-SSD migration are not available yet. Windows and Linux tuning retain the existing device-dependent controls.'
                : windowsToolsAvailable
                  ? 'Windows includes supported NVIDIA power/clocks, compatible AMD voltage tuning, five draft profiles, and reviewed partitions. Linux adds supported NVIDIA controls. Fan writes, NVIDIA voltage curves, cloning, and recovery remain unavailable.'
                  : 'Overclocking, undervolting, fan writes, and partition changes are not included in these builds. Core monitoring is free.'}
          </p>
        </article>
        <article>
          <h3>No account needed</h3>
          <p>Start monitoring on your own computer. Your readings stay local unless you choose to export and share them.</p>
        </article>
      </section>
    </>
  );
}
