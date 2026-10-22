"""Evidence extraction must preserve byte geometry and refuse unverified ranges."""
import importlib.util
from pathlib import Path
import struct
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parent.parent / 'scripts/extract-storage-lab-partition.py'
SPEC = importlib.util.spec_from_file_location('storage_extraction', SCRIPT)
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class ExtractionTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.image = self.root / 'data.raw'
        self.output = self.root / 'original.ntfs'
        self.geometry = {k: True for k in (
            'six_operation_readbacks', 'redundant_journal_verified',
            'gpt_copies_verified', 'ntfs_boot_geometry_verified',
            'partition_identity_preserved',
        )}
        self.geometry['partitions'] = [dict(guid='original', offset=4096, size=8192)]
        self.baseline = dict(partition_guid='original')

    def tearDown(self):
        self.tmp.cleanup()

    def source(self, sector):
        body = bytearray(b'X' * 8192)
        body[3:11] = b'NTFS    '
        struct.pack_into('<H', body, 11, sector)
        body[510:512] = b'\x55\xaa'
        self.image.write_bytes(bytes(4096) + body + bytes(4096))
        return bytes(body)

    def extract(self):
        MODULE.extract_partition(self.image, self.output, self.geometry, self.baseline, self.root)

    def test_preserves_exact_512_and_4096_byte_partition_contents(self):
        for sector in (512, 4096):
            with self.subTest(sector=sector):
                body = self.source(sector)
                original = self.image.read_bytes()
                self.extract()
                self.assertEqual(body, self.output.read_bytes())
                self.assertEqual(original, self.image.read_bytes())
                self.output.unlink()

    def test_refuses_failed_verification_and_changed_identity(self):
        self.source(4096)
        self.geometry['gpt_copies_verified'] = False
        with self.assertRaisesRegex(ValueError, 'verification'):
            self.extract()
        self.geometry['gpt_copies_verified'] = True
        self.baseline['partition_guid'] = 'other'
        with self.assertRaisesRegex(ValueError, 'identity'):
            self.extract()
        self.assertFalse(self.output.exists())

    def test_refuses_out_of_bounds_and_non_ntfs_before_creating_output(self):
        self.source(4096)
        self.geometry['partitions'][0]['size'] = 16384
        with self.assertRaisesRegex(ValueError, 'byte range'):
            self.extract()
        self.geometry['partitions'][0]['size'] = 8192
        self.image.write_bytes(bytes(16384))
        with self.assertRaisesRegex(ValueError, 'not NTFS'):
            self.extract()
        self.assertFalse(self.output.exists())

    def test_preserves_existing_evidence_and_refuses_outside_destination(self):
        self.source(512)
        self.output.write_bytes(b'keep')
        with self.assertRaisesRegex(ValueError, 'fresh output'):
            self.extract()
        self.assertEqual(b'keep', self.output.read_bytes())
        self.output = self.root.parent / 'outside.ntfs'
        with self.assertRaisesRegex(ValueError, 'inside workspace'):
            self.extract()


if __name__ == '__main__':
    unittest.main()
