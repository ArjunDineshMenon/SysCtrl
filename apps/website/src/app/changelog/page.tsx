import Link from 'next/link';
import release from '../../../../../public/releases.json';
import { windowsPartitionEditorAvailable, windowsStorageToolsAvailable, windowsToolsAvailable } from '@sysctrl/shared/site';
import { siteMetadata } from '../../lib/metadata';

export const metadata = siteMetadata({
  title: 'What’s new in SysCtrl',
  path: 'changelog/',
});

export default function ChangelogPage() {
  return (
    <>
      <section className="page-title">
        <span className="eyebrow">WHAT’S NEW</span>
        <h1>Good things,<br /><em>taking shape.</em></h1>
        <p>Changes to the app, with release status kept clear.</p>
      </section>
      <article className="prose">
        <span className="tag">{release.downloads.length ? `${release.channel} · ${release.version}` : 'Development preview'}</span>
        {windowsPartitionEditorAvailable && (
          <>
            <h2>New in 0.6.1: a visual partition editor</h2>
            <ul>
              <li>Click a partition to open a popup with draggable edges, a size slider, precise MiB entry, and a preview of unallocated space.</li>
              <li>Right-edge NTFS resizing uses freshly checked Windows limits and the existing review and exact-confirmation flow.</li>
              <li>Click unallocated space to name and create a drive, choose its size, filesystem and free drive letter, or review extension into adjacent space on the right.</li>
              <li>Left-edge changes and moving a partition show recovery previews only. Nonadjacent space explains which intervening partitions would need to move; no relocation, reboot or deletion is submitted.</li>
              <li>Keyboard edge controls, focus restoration and narrow-window layouts make the popup easier to use.</li>
            </ul>
            <p>Actual partition relocation, left-side extension, Windows migration and recovery execution remain unavailable. This release improves the editor; it does not add a data-moving engine.</p>
          </>
        )}
        {windowsStorageToolsAvailable && (
          <>
            <h2>New in 0.6: clearer Windows disk management</h2>
            <ul>
              <li>Check actual NTFS shrink and expansion limits before choosing a size. A maximum-size shortcut prepares a resize for review; it never applies it automatically.</li>
              <li>Understand when recovery partitions or free space elsewhere prevent expanding Windows. Protected partitions are not deleted to make room.</li>
              <li>Select partitions and unallocated space from the disk map, and distinguish free space inside volumes from unallocated space.</li>
              <li>Rename supported volumes without formatting. Windows confirms the resulting label.</li>
              <li>Request media-aware Windows drive optimization or an online NTFS error scan. The scan does not automatically repair or reboot.</li>
              <li>Every operation retains expiring previews, exact confirmation, fresh disk identity checks, and a single-operation lock.</li>
            </ul>
            <p>Partition relocation, merging nonadjacent volumes, and bootable OS-to-SSD migration still require a separate offline engine and are unavailable in this release.</p>
          </>
        )}
        {release.version === '0.5.1' && (
          <>
            <h2>New in 0.5.1: the same clear identity</h2>
            <ul>
              <li>The app, desktop shortcuts, tray, and installers use the website&apos;s original black vector logo, rendered at native sizes for Windows, Linux, and macOS.</li>
              <li>The original website address now publishes the current download links, release metadata, and click-to-reveal donation QR.</li>
            </ul>
          </>
        )}
        {windowsToolsAvailable && (
          <>
            <h2>New in 0.5: Tuning Pro preview</h2>
            <ul>
              <li>Support SysCtrl now sits at the bottom of the app sidebar. Donation buttons reveal the verified payment QR.</li>
              <li>Graphics controls add sliders and five local draft profiles per card. Loading a profile never writes to hardware.</li>
              <li>Windows AMD tuning uses compatible ADLX drivers for voltage targets or offsets and maximum core frequency, with driver bounds, step checks, confirmation, component terms, and readback.</li>
              <li>Linux adds compatible NVIDIA tuning discovery and privilege-checked writes. macOS clearly explains that tuning is unavailable.</li>
              <li>A Pro page records planned US$0.50 / ₹49 one-time pricing and Google sign-in setup. Stripe checkout and paid activation remain unavailable.</li>
            </ul>
            <h2>Existing Windows tools</h2>
            <ul>
              <li>The Windows app requests administrator access when opened. Automatic login startup is disabled because these tools need consent.</li>
              <li>NVIDIA tuning discovers supported power limits, graphics and memory clock offsets, and clock locks. Controls use the limits reported by your driver. Unsupported controls stay unavailable.</li>
              <li>Storage now includes physical disks, partition maps, NTFS shrink and extend, partition creation, data-volume formatting and deletion, and drive-letter changes.</li>
              <li>Disk actions require a fresh preview and exact confirmation. Protected, encrypted, dynamic, and unsupported layouts are refused. The app waits for a running disk operation before closing.</li>
              <li>Donation buttons reveal the same verified QR in the app and website. Public downloads work without an account.</li>
            </ul>
          </>
        )}
        <h2>A simpler place for your computer</h2>
        <ul>
          <li>Six clear sections: Home, Activity, Storage, Tuning Pro, Settings, and Support SysCtrl.</li>
          <li>Per-core CPU readings, memory and storage summaries, and expandable hardware details.</li>
          <li>Searchable app activity, bounded session history, exports, and sustained threshold alerts.</li>
          <li>Process management with confirmation and operating-system permission checks.</li>
          <li>A cancellable, read-only folder space analyzer, separate from the disk-management tools.</li>
          <li>Advanced sections load on demand, with local diagnostics, optional metrics, and tray support.</li>
        </ul>
        <h2>Release status</h2>
        <p>Only verified files appear on the <Link href="/downloads/">Downloads page</Link>. Beta installers are unsigned; macOS builds are not notarized. Windows storage actions are tested on a disposable virtual disk. Physical GPU tuning, clean install and recovery testing, Linux desktop hardware, and macOS hardware need further validation. Back up data before changing partitions.</p>
        <h2>Still ahead</h2>
        <p>NVIDIA voltage/frequency curves, manual fan control, partition moving, cloning, recovery, Stripe checkout, paid activation, and signed updates remain in development. AMD voltage control needs physical hardware validation. macOS tuning is unavailable. Donations are voluntary and do not unlock Pro. Follow the <Link href="/roadmap/">roadmap</Link> for the next milestones.</p>
      </article>
    </>
  );
}
