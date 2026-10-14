"""Read-only verification of extracted, closed disposable storage-lab evidence.

This verifies GPT/NTFS boot geometry and durable results, not Windows bootability
or NTFS's complete allocation structures. Never accepts a physical device path.
"""
import argparse
import hashlib
import json
import pathlib
import struct
import uuid
import zlib


def require(condition, message):
    if not condition:
        raise ValueError(message)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", help="Extracted evidence directory in .tools")
    parser.add_argument("image", help="Closed raw data-disk copy in .tools")
    parser.add_argument("--sentinel", help="Independently extracted sentinel.bin")
    parser.add_argument("--require-worker-resume", action="store_true", help="Require the deliberate process-exit/resume fixture")
    args = parser.parse_args()
    tools = pathlib.Path(__file__).resolve().parent.parent / ".tools"

    def local(value):
        path = pathlib.Path(value).resolve(strict=True)
        require(path.is_relative_to(tools), "Evidence must remain inside workspace .tools")
        return path

    root, image = local(args.directory), local(args.image)
    require(image.is_file(), "Only a regular image file is accepted")
    marker = json.loads((root / "storage-fixture-complete.json").read_text(encoding="utf-8-sig"))
    require(all(marker.get(k) is True for k in ("storage_verified", "file_hash_verified", "acl_verified", "stream_verified")), "Fixture verification did not complete")
    require(marker.get("windows_boot_verified") is False, "Storage evidence cannot claim Windows boot verification")
    report = json.loads((root / "SysCtrlStorageLab/storage-report.json").read_text(encoding="utf-8"))
    require(report.get("storage_verified") is True and report.get("windows_boot_verified") is False, "Report and storage-only completion marker disagree")
    require(report["disk"]["serial"] == "SYSCTRL_LAB_DATA" and report["disk"]["size"] == 8 * 1024**3 and report["disk"]["logical_sector"] in (512, 4096), "Unexpected fixture identity")
    results = report["operations"]
    require(len(results) == 6 and all(r["index"] == i and r["verified"] is True for i, r in enumerate(results)), "All six operation readbacks are required")
    baseline = json.loads((root / "storage-baseline.json").read_text(encoding="utf-8-sig"))
    resumed = report.get("abrupt_worker_exit_resumed", False)
    if args.require_worker_resume or resumed:
        require(resumed is True and marker.get("abrupt_worker_exit_resumed") is True, "Worker-resumption evidence is missing")
        interruption = json.loads((root / "SysCtrlStorageLab/worker-exit-checkpoint.json").read_text(encoding="utf-8"))
        require(interruption["kind"] == "abrupt_worker_exit" and interruption["operation"] == 1 and 16 * 1024**2 <= interruption["completed"] < interruption["total"], "Expected interruption during the overlapping move was not recorded")

    # Independently read both versioned journal slots and their checksums.
    journal = (root / "SysCtrlStorageLab/job.journal").read_bytes()
    require(len(journal) == 2 * 1024**2, "Unexpected journal length")
    records = []
    for index in range(2):
        slot = journal[index * 1024**2:(index + 1) * 1024**2]
        require(slot[:8] == b"SCTRLJ02", "Journal slot magic mismatch")
        sequence, length = struct.unpack_from("<QI", slot, 8)
        require(sequence % 2 == index and length <= len(slot) - 52, "Journal generation or length mismatch")
        payload = slot[52:52 + length]
        require(hashlib.sha256(slot[8:20] + payload).digest() == slot[20:52], "Journal checksum mismatch")
        records.append((sequence, json.loads(payload)))
    records.sort(key=lambda r: r[0])
    require(records[0][0] + 1 == records[1][0], "Journal generations disagree")
    trust = json.loads((root / "SysCtrlStorageLab/trust.json").read_text(encoding="utf-8"))
    for _, state in records:
        require(state["job_id"] == trust["job_id"] and state["job_digest"] == trust["job_digest"], "Journal belongs to a different approval; independently verify its signature with verify-job")
        require(state["state"] == "awaiting_windows_verification" and state["operation_index"] == 6 and state["results"] == results and state["active_move"] is None and state["active_create"] is None, "Final redundant storage checkpoints disagree")

    sector = report["disk"]["logical_sector"]
    require(image.stat().st_size == report["disk"]["size"], "Raw image length mismatch")
    sectors = image.stat().st_size // sector
    with image.open("rb") as disk:
        def read(offset, size):
            disk.seek(offset)
            value = disk.read(size)
            require(len(value) == size, "Truncated image")
            return value

        def header(lba, reciprocal):
            data = read(lba * sector, sector)
            require(data[:8] == b"EFI PART", "GPT signature mismatch")
            revision, size, checksum = struct.unpack_from("<III", data, 8)
            require(revision == 0x10000 and 92 <= size <= sector, "GPT revision or header length mismatch")
            checked = bytearray(data[:size]); checked[16:20] = b"\0" * 4
            require(zlib.crc32(checked) == checksum, "GPT header checksum mismatch")
            current, other, first, last = struct.unpack_from("<QQQQ", data, 24)
            require(current == lba and other == reciprocal and 1 < first <= last < sectors - 1, "GPT reciprocity or usable bounds mismatch")
            require(str(uuid.UUID(bytes_le=data[56:72])) == report["disk"]["guid"], "GPT disk identity mismatch")
            table_lba, count, entry_size, table_crc = struct.unpack_from("<QIII", data, 72)
            require(0 < count <= 4096 and entry_size == 128 and table_lba * sector + count * entry_size <= image.stat().st_size, "GPT table bounds mismatch")
            entries = read(table_lba * sector, count * entry_size)
            require(zlib.crc32(entries) == table_crc, "GPT entries checksum mismatch")
            return first, last, entries

        mbr = read(0, sector)
        require(mbr[510:512] == b"\x55\xaa", "Protective MBR signature mismatch")
        protective = mbr[446:462]
        start, count = struct.unpack_from("<II", protective, 8)
        require(protective[0] == 0 and protective[4] == 0xee and start == 1 and count in (min(sectors - 1, 0xffffffff), 0xffffffff) and not any(mbr[462:510]), "Unexpected protective or hybrid MBR")
        primary, backup = header(1, sectors - 1), header(sectors - 1, 1)
        require(primary == backup, "Primary/backup GPT disagree")
        partitions = []
        for offset in range(0, len(primary[2]), 128):
            entry = primary[2][offset:offset + 128]
            if entry[:16] == bytes(16):
                continue
            first, last, attributes = struct.unpack_from("<QQQ", entry, 32)
            require(primary[0] <= first <= last <= primary[1], "Partition is outside usable bounds")
            partitions.append({"guid": str(uuid.UUID(bytes_le=entry[16:32])), "type_guid": str(uuid.UUID(bytes_le=entry[:16])), "attributes": attributes, "offset": first * sector, "size": (last - first + 1) * sector})
        require(sorted(partitions, key=lambda p: p["guid"]) == sorted(report["projected"], key=lambda p: p["guid"]), "Final GPT differs from the verified projection")
        require(baseline["partition_guid"] in [p["guid"] for p in partitions], "Original partition identity was lost")
        for part in partitions:
            boot = read(part["offset"], sector)
            require(boot[3:11] == b"NTFS    " and boot[510:512] == b"\x55\xaa", "NTFS boot signature mismatch")
            bps = struct.unpack_from("<H", boot, 11)[0]
            hidden = struct.unpack_from("<I", boot, 28)[0]
            count = struct.unpack_from("<Q", boot, 40)[0]
            require(bps == sector and hidden == part["offset"] // sector and count in (part["size"] // sector, part["size"] // sector - 1), "NTFS geometry differs from GPT")
            backup_boot = read(part["offset"] + part["size"] - sector, sector)
            require(boot == backup_boot, "Primary/backup NTFS boot records disagree")

    sentinel_verified = False
    if args.sentinel:
        sentinel_verified = hashlib.sha256(local(args.sentinel).read_bytes()).hexdigest().upper() == baseline["hash"]
        require(sentinel_verified, "Independent extracted file hash differs from baseline")
    print(json.dumps({"six_operation_readbacks": True, "redundant_journal_verified": True, "gpt_copies_verified": True, "ntfs_boot_geometry_verified": True, "partition_identity_preserved": True, "independent_file_hash_verified": sentinel_verified, "guest_acl_and_stream_checks": True, "abrupt_worker_exit_resumed": resumed, "vm_power_interruption_verified": False, "windows_boot_verified": False, "physical_hardware_verified": False, "partitions": partitions}, indent=2))


if __name__ == "__main__":
    main()
