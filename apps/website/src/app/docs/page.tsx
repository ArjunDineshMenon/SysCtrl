import Link from 'next/link';
import { windowsPartitionEditorAvailable, windowsStorageToolsAvailable } from '@sysctrl/shared/site';
import { siteMetadata } from '../../lib/metadata';

export const metadata = siteMetadata({
  title: 'The SysCtrl guide — Start with a clearer view',
  path: 'docs/',
});

export default function DocsPage() {
  return (
    <>
      <section className="page-title">
        <span className="eyebrow">THE GUIDE</span>
        <h1>Make sense<br /><em>of your system.</em></h1>
        <p>A short guide to installation, readings, and the details behind them.</p>
      </section>
      <article className="prose">
        <h2>Start here</h2>
        <p>Visit <Link href="/downloads/">Downloads</Link>, choose your operating system, and check the requirements and release notes for the available build. Platform availability is shown clearly before you download.</p>
        <div className="notice-box"><p>SysCtrl is a development preview. Windows is the current commercial release focus; Linux monitoring is maintained, and macOS needs native validation. A working build is not the same as a fully certified release.</p></div>
        <h2 id="readings">Understand your readings</h2>
        <p><strong>Processor activity</strong> shows how busy your CPU is. <strong>Memory used</strong> shows how much RAM is occupied. <strong>Storage remaining</strong> shows free space on mounted volumes. Graphics, temperature, fan, and battery readings appear when supported by your hardware and operating system.</p>
        <p>A missing reading is shown as unavailable. A stale reading means the collector has not provided a recent sample. Neither means the actual value is zero.</p>
        <h2 id="activity">Follow activity over time</h2>
        <p>Activity brings together running apps, history, and alerts. Search and sort processes to find resource-heavy apps. Process CPU readings use a per-core scale, so a process using several cores can exceed 100%. History keeps a bounded session view; unavailable samples leave gaps in the chart. Export a CSV when you want to keep a record.</p>
        <h2>Understand your storage</h2>
        <p>Storage shows mounted volumes and available space. The folder analyzer lets you select a folder and find the largest items without changing your files. You can cancel an in-progress scan. The analyzer does not delete files, change partitions, or claim to measure space it cannot access.</p>
        {windowsPartitionEditorAvailable && (
          <>
            <h2>Resize with the partition popup</h2>
            <p>In Storage → Disk management, click a partition in the map. The popup checks Windows limits before enabling its controls. Drag the right edge or use the size slider to shrink or extend eligible NTFS partitions. The preview shows unallocated space before and after the proposed partition. Arrow keys change an edge by 1 MiB; holding Shift changes it by 1 GiB. Select Review resize, then type the confirmation on the review screen before applying.</p>
            <p>After shrinking, click the new unallocated space to name and create a drive. Choose its size, free drive letter and NTFS or exFAT filesystem, then review and confirm separately. To extend another drive, choose that option in the unallocated-space popup. Adjacent right-hand space can be reviewed within Windows limits.</p>
            <p>Dragging the left edge or moving the middle is a recovery preview only. These changes move the partition&apos;s data and cannot be applied in this beta. For nonadjacent space, SysCtrl explains which intervening partitions would need to move; it does not delete protected partitions or reboot your computer.</p>
          </>
        )}
        <h2>Set helpful alerts</h2>
        <p>Choose temperature and storage thresholds. Alerts require a sustained crossing, with a cooldown to reduce repeat notifications. Your preferences are saved locally. Notification delivery also depends on your operating system settings.</p>
        {windowsStorageToolsAvailable && (
          <>
            <h2 id="disk-management">Manage a Windows drive</h2>
            <p>Open Storage → Disk management. Select a partition or unallocated space on the map. Free space inside a volume is different from unallocated space outside it.</p>
            <ol>
              <li>To expand Windows, select its physical disk and Windows partition, then choose Resize partition.</li>
              <li>Click Check resize limits to ask Windows for the current range. Use maximum size fills in a supported expansion size without applying it.</li>
              <li>Click Review change, check the target and warnings, and type the confirmation exactly before applying.</li>
            </ol>
            <p>Expand requires usable adjacent space on the right. A recovery partition or space elsewhere can block it; SysCtrl explains this and does not delete protected partitions to make room. Unmovable files can limit shrinking. No utility can guarantee zero data loss, so keep a verified backup.</p>
            <p>Rename volume changes a supported NTFS/exFAT volume&apos;s label without formatting. Optimize drive lets Windows select maintenance appropriate for the medium. Check filesystem scans NTFS online without automatically repairing or rebooting; Windows may record detected errors in filesystem metadata. Provider warnings are shown separately and are not automatically retried.</p>
            <p>Nonadjacent moves, merging partitions and bootable Windows-to-SSD migration are unavailable in this beta. The planned offline engine will support recovery mode when needed.</p>
          </>
        )}
        <h2>Missing temperatures or graphics readings?</h2>
        <p>Some hardware does not expose sensors to an unprivileged desktop app. Check your vendor driver and, on Linux, kernel support. SysCtrl does not need to run as root. Sensor availability can differ between computers running the same OS.</p>
        <h2>Background monitoring</h2>
        <p>Use Settings to choose startup and background behavior where supported. Closing to the tray is optional and requires an available system tray. Monitoring remains local.</p>
        <h2>Graphics tuning and Windows storage</h2>
        <p>The Windows beta requests administrator access at launch. Tuning Pro detects supported NVIDIA clock and power controls, plus AMD voltage targets or offsets and maximum core frequency on compatible ADLX Windows drivers and shows the bounds reported by your driver. Read and acknowledge the change before applying it. Changes are not automatically reapplied when you restart.</p>
        <p>Storage → Disk management offers a physical-disk map and supported partition actions. Select a drive, enter the change, review the fresh preview, then type its confirmation exactly. Back up files first and keep the app open until the operation finishes. Partition creation followed by formatting uses two operating-system steps; if formatting fails, a new partition may remain. Protected and encrypted layouts are refused.</p>
        <p>Linux can query compatible NVIDIA tuning controls; writes require effective root permission on a native desktop. WSL tuning is unavailable. macOS provides monitoring, with tuning unavailable. Five local profile slots save drafts only; loading a draft never applies changes. Editable voltage curves, manual fan writes, moving, cloning, and recovery remain unavailable. Disk management remains Windows-only. Check <Link href="/changelog/">release notes</Link> for the version currently downloadable.</p>
        <h2>Optional local metrics</h2>
        <p>The metrics exporter is off by default. When enabled in Settings, it listens only on this computer at the configured port:</p>
        <pre tabIndex={0} role="region" aria-label="Local metrics address">http://127.0.0.1:9184/metrics</pre>
        <p>Unavailable values are omitted. If the port is busy, choose another port. Stale snapshots are not returned as current readings.</p>
        <h2>Report a problem</h2>
        <p>Open Settings, preview a diagnostic report, and review it before exporting and sharing. Include the app version, your OS, steps to reproduce, and what you expected. See <Link href="/support/">help & feedback</Link> for reporting options.</p>
      </article>
    </>
  );
}
