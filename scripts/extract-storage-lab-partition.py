"""Slice the original NTFS partition from a previously verified, closed lab copy.

The installed 7-Zip cannot open our native-4K GPT/NTFS fixture. Extract by
verified byte range, with an optional independent Dissect NTFS file reader.
The caller must run verify-storage-lab-evidence.py before invoking this helper.
"""
import argparse
import json
from pathlib import Path
import struct
import sys


def extract_partition(image, output, geometry, baseline, tools):
    tools = Path(tools).resolve(strict=True)
    image = Path(image).resolve(strict=True)
    output = Path(output)
    parent = output.parent.resolve(strict=True)
    if not image.is_relative_to(tools) or not parent.is_relative_to(tools):
        raise ValueError("Extraction must remain inside workspace .tools")
    if not image.is_file() or output.exists() or output.is_symlink():
        raise ValueError("Use a regular source and a fresh output file")
    if not all(geometry.get(k) is True for k in (
        "six_operation_readbacks", "redundant_journal_verified",
        "gpt_copies_verified", "ntfs_boot_geometry_verified",
        "partition_identity_preserved",
    )):
        raise ValueError("Independent geometry verification is required first")
    matches = [p for p in geometry["partitions"] if p["guid"] == baseline["partition_guid"]]
    if len(matches) != 1:
        raise ValueError("Original partition identity must match exactly once")
    offset, size = matches[0]["offset"], matches[0]["size"]
    if (type(offset) is not int or type(size) is not int or offset < 4096
            or size < 4096 or offset % 4096 or size % 4096
            or offset + size > image.stat().st_size):
        raise ValueError("Invalid verified partition byte range")
    with image.open("rb") as source:
        source.seek(offset)
        boot = source.read(512)
        if boot[3:11] != b"NTFS    " or boot[510:512] != b"\x55\xaa":
            raise ValueError("Selected partition is not NTFS")
        sector = struct.unpack_from("<H", boot, 11)[0]
        if sector not in (512, 4096):
            raise ValueError("Unsupported NTFS sector size")
        source.seek(offset)
        # Exclusive creation preserves previous evidence, including broken links.
        with output.open("xb") as destination:
            remaining = size
            while remaining:
                chunk = source.read(min(4 * 1024**2, remaining))
                if not chunk:
                    raise ValueError("Image was truncated during extraction")
                destination.write(chunk)
                remaining -= len(chunk)


def extract_sentinel(partition, output, reader_path, tools):
    tools = Path(tools).resolve(strict=True)
    reader_path = Path(reader_path).resolve(strict=True)
    output = Path(output)
    if not reader_path.is_dir() or not reader_path.is_relative_to(tools):
        raise ValueError("The optional NTFS reader must be installed inside .tools")
    if not output.parent.resolve(strict=True).is_relative_to(tools) or output.exists() or output.is_symlink():
        raise ValueError("Use a fresh sentinel output inside .tools")
    sys.path.insert(0, str(reader_path))
    from dissect.ntfs import NTFS
    with Path(partition).open("rb") as source:
        fs = NTFS(source)
        record = fs.mft.get("/sentinel.bin")
        # This fixture writes a small fixed file, never an arbitrary guest path.
        if not 0 < record.size() <= 16 * 1024**2:
            raise ValueError("Unexpected sentinel length")
        with record.open() as content, output.open("xb") as destination:
            remaining = record.size()
            while remaining:
                chunk = content.read(min(1024**2, remaining))
                if not chunk:
                    raise ValueError("Truncated NTFS sentinel stream")
                destination.write(chunk)
                remaining -= len(chunk)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image")
    parser.add_argument("output")
    parser.add_argument("geometry")
    parser.add_argument("baseline")
    parser.add_argument("--sentinel-output")
    parser.add_argument("--ntfs-reader-path")
    args = parser.parse_args()
    if bool(args.sentinel_output) != bool(args.ntfs_reader_path):
        parser.error("--sentinel-output and --ntfs-reader-path are required together")
    tools = Path(__file__).resolve().parent.parent / ".tools"
    extract_partition(args.image, args.output,
                      json.loads(Path(args.geometry).read_text(encoding="utf-8-sig")),
                      json.loads(Path(args.baseline).read_text(encoding="utf-8-sig")),
                      tools)
    if args.sentinel_output:
        extract_sentinel(args.output, args.sentinel_output, args.ntfs_reader_path, tools)


if __name__ == "__main__":
    main()
