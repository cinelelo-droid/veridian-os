#!/usr/bin/env python3
"""Verify corruptions, input drift, native checksum interoperability and rollback."""

import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import build_d1_disk as d1
import release_artifacts as release
import release_test_fixtures as fixture


class ReleaseArtifactsTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="veridian-release-artifacts-")
        self.addCleanup(self.temporary.cleanup)
        self.cwd = Path(self.temporary.name)
        self.root = fixture.bundle(self.cwd / "release with spaces")

    def error(self, message):
        return self.assertRaisesRegex(release.ReleaseError, message)

    def cli(self, *args, input=None):
        return subprocess.run([sys.executable, str(fixture.TOOLS / "release_artifacts.py"), *map(str, args)],
                              cwd=self.cwd, input=input, text=True, capture_output=True, timeout=10)

    def test_default_bundle_reports_complete_inventory(self):
        result, _, records = release.check(self.root)
        self.assertEqual(result["artifacts"], 29)
        self.assertEqual(result["members"], 20)
        self.assertEqual(set(records), release.FIXED | {"userland/" + m["elf"] for m in release.roster(self.root / "metadata/userland.toml", "assistant")})

    def test_no_assistant_profile_omits_member_and_disk_model(self):
        root = fixture.bundle(self.cwd / "lean", "no-assistant")
        result, pins, _ = release.check(root)
        self.assertEqual((result["artifacts"], result["members"], pins["model_sha256"]), (28, 19, "none"))
        self.assertFalse((root / "userland/assistant.elf").exists())

    def test_spaces_backslashes_unicode_and_dash_names_work_with_gnu_sha256sum(self):
        text = fixture.DEFAULT_COMPOSITION.decode()
        text += '\n[[member]]\nname = "local"\nkind = "service"\nelf = "-local é\\name.elf"\npackage = "local"\n'
        root = fixture.bundle(self.cwd / "odd names", composition=text.encode())
        self.assertEqual(release.check(root)[0]["artifacts"], 30)
        result = subprocess.run(["sha256sum", "-c", "--quiet", "MANIFEST.sha256"], cwd=root, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_cli_json_success_and_usage_status(self):
        result = self.cli("check", self.root, "--json")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(json.loads(result.stdout)["ok"])
        self.assertEqual(self.cli("check").returncode, 2)

    def test_cli_errors_are_structured_and_have_no_traceback(self):
        (self.root / "disks/d1.img").write_bytes(b"corrupt")
        result = self.cli("check", self.root, "--json")
        self.assertEqual(result.returncode, 1)
        self.assertIn("checksum mismatch", json.loads(result.stdout)["error"])
        self.assertNotIn("Traceback", result.stderr)

    def test_each_artifact_class_detects_corrupted_bytes(self):
        for path in ("esp/EFI/veridian/kernel.bin", "esp/EFI/BOOT/BOOTX64.EFI", "esp/EFI/veridian/init.elf",
                     "esp/EFI/veridian/initramfs.tar", "userland/user-echo.elf", "disks/d1.img",
                     "linux-guest/bzImage", "linux-guest/initramfs.cpio", "vmm_smoke.elf", "metadata/userland.toml"):
            with self.subTest(path=path):
                file = self.root / path
                previous = file.read_bytes()
                file.write_bytes(previous + b"changed")
                with self.error("checksum mismatch"):
                    release.check(self.root)
                file.write_bytes(previous)

    def test_missing_and_unrecorded_files_are_rejected(self):
        member = self.root / "userland/user-echo.elf"
        saved = member.read_bytes()
        member.unlink()
        with self.error("checksum coverage"):
            release.check(self.root)
        member.write_bytes(saved)
        (self.root / "userland/forgotten.elf").write_bytes(b"extra")
        with self.error("checksum coverage"):
            release.check(self.root)

    def test_extra_hashed_member_cannot_bypass_composition_layout(self):
        (self.root / "userland/forgotten.elf").write_bytes(b"extra")
        fixture.resign(self.root)
        with self.error("release layout"):
            release.check(self.root)

    def test_unknown_root_entries_are_rejected(self):
        (self.root / "forgotten.bin").write_bytes(b"extra")
        with self.error("unrecorded root entry"):
            release.check(self.root)

    def test_empty_artifact_is_rejected_even_with_matching_checksum(self):
        (self.root / "linux-guest/bzImage").write_bytes(b"")
        fixture.resign(self.root)
        with self.error("empty shipped"):
            release.check(self.root)

    def test_symlink_artifact_and_manifest_are_rejected(self):
        for path in ("userland/user-echo.elf", "MANIFEST.sha256"):
            with self.subTest(path=path):
                file = self.root / path
                saved = file.read_bytes()
                outside = self.cwd / "outside"
                outside.write_bytes(saved)
                file.unlink()
                file.symlink_to(outside)
                with self.error("symlink"):
                    release.check(self.root)
                file.unlink()
                file.write_bytes(saved)

    def test_symlink_directory_and_root_are_rejected(self):
        (self.root / "userland/linked").symlink_to(self.cwd, target_is_directory=True)
        with self.error("symlink"):
            release.check(self.root)
        linked = self.cwd / "link"
        linked.symlink_to(self.root, target_is_directory=True)
        with self.error("symlink"):
            release.check(linked)

    def test_private_build_caches_are_outside_shipped_inventory(self):
        for name in release.INTERNAL:
            (self.root / name).mkdir()
            (self.root / name / "host-cache").write_bytes(b"not shipped")
        self.assertEqual(release.check(self.root)[0]["artifacts"], 29)

    def test_checksum_record_duplicates_and_malformed_hashes_are_rejected(self):
        file = self.root / "MANIFEST.sha256"
        text = file.read_text()
        record = next(line for line in text.splitlines() if not line.startswith("#"))
        for changed, message in ((text + record + "\n", "duplicate checksum"),
                                 (text.replace(record, "Z" + record[1:]), "malformed checksum")):
            with self.subTest(message=message):
                file.write_text(changed)
                with self.error(message):
                    release.check(self.root)

    def test_absolute_parent_and_cache_checksum_paths_are_rejected(self):
        for name in ("/etc/passwd", "../outside", "userland/../outside", "userland//user-echo.elf", "cargo-target/cache"):
            with self.subTest(name=name), self.error("invalid checksum path|outside shipped roots"):
                release.decode_record("0" * 64 + "  " + name)

    def test_bad_checksum_escaping_is_rejected(self):
        with self.error("path escape"):
            release.decode_record("\\" + "0" * 64 + "  userland/bad\\q.elf")

    def test_duplicate_and_missing_input_pins_are_rejected(self):
        file = self.root / "MANIFEST.sha256"
        original = file.read_text()
        for text, diagnostic in ((original + "# profile=assistant\n", "duplicate input pin"),
                                 (original.replace("# release_format=veridian-release-1\n", ""), "missing input pins")):
            with self.subTest(diagnostic=diagnostic):
                file.write_text(text)
                with self.error(diagnostic):
                    release.check(self.root)

    def test_legacy_and_invalid_format_are_rejected(self):
        file = self.root / "MANIFEST.sha256"
        file.write_text(file.read_text().replace(release.FORMAT, "legacy"))
        with self.error("unsupported release format"):
            release.check(self.root)

    def test_invalid_hash_source_firmware_and_buildroot_pins_are_rejected(self):
        file = self.root / "MANIFEST.sha256"
        original = file.read_text()
        for key, value in (("composition_sha256", "bad"), ("source_commit", "HEAD"),
                           ("source_tree_dirty", "maybe"), ("ovmf_fd", "unhashed"), ("buildroot", "unhashed")):
            with self.subTest(key=key):
                pins, _ = release.parse_manifest(original)
                file.write_text(original.replace(f"# {key}={pins[key]}\n", f"# {key}={value}\n"))
                with self.error("invalid"):
                    release.check(self.root)

    def test_incomplete_and_ambiguous_ovmf_pair_are_rejected(self):
        file = self.root / "MANIFEST.sha256"
        original = file.read_text()
        for text in (original.replace("# ovmf_fd=fixture.fd sha256=" + "3" * 64 + "\n", "# ovmf_code=code sha256=" + "3" * 64 + "\n"),
                     original + "# ovmf_vars=vars sha256=" + "3" * 64 + "\n"):
            file.write_text(text)
            with self.error("OVMF pins"):
                release.check(self.root)

    def test_complete_ovmf_pair_is_valid_without_host_firmware(self):
        fixture.resign(self.root, ovmf_code="absent-code sha256=" + "5" * 64,
                       ovmf_vars="absent-vars sha256=" + "6" * 64)
        file = self.root / "MANIFEST.sha256"
        file.write_text("\n".join(line for line in file.read_text().split("\n") if not line.startswith("# ovmf_fd=")))
        self.assertEqual(release.check(self.root)[0]["artifacts"], 29)

    def test_snapshot_hash_pin_is_checked_independently(self):
        fixture.resign(self.root, composition_sha256="f" * 64)
        with self.error("snapshot hash"):
            release.check(self.root)

    def test_tar_missing_duplicate_and_reordered_members_are_rejected(self):
        names = [m["elf"] for m in release.roster(self.root / "metadata/userland.toml", "assistant")]
        for entries in (names[:-1], names + names[:1], list(reversed(names))):
            fixture.pack_tar(self.root, entries)
            fixture.resign(self.root)
            with self.error("membership/order"):
                release.check(self.root)

    def test_tar_owner_mtime_and_nonregular_entries_are_rejected(self):
        for field, value in (("uid", 1), ("gid", 1), ("mtime", 1), ("type", b"2")):
            with self.subTest(field=field):
                def mutate(index, entry, payload):
                    if index == 0:
                        setattr(entry, field, value)
                        if field == "type":
                            return b""
                    return payload
                fixture.pack_tar(self.root, mutate=mutate)
                fixture.resign(self.root)
                with self.error("metadata is not normalized"):
                    release.check(self.root)

    def test_tar_member_bytes_must_match_individual_elf(self):
        fixture.pack_tar(self.root, mutate=lambda index, entry, payload: payload + (b"changed" if index == 0 else b""))
        fixture.resign(self.root)
        with self.error("bytes differ"):
            release.check(self.root)

    def test_non_ustar_archive_is_rejected_with_matching_hashes(self):
        import tarfile
        import io
        names = [m["elf"] for m in release.roster(self.root / "metadata/userland.toml", "assistant")]
        with tarfile.open(self.root / "esp/EFI/veridian/initramfs.tar", "w", format=tarfile.GNU_FORMAT) as archive:
            for name in names:
                payload = (self.root / "userland" / name).read_bytes()
                entry = tarfile.TarInfo(name)
                entry.size = len(payload)
                archive.addfile(entry, io.BytesIO(payload))
        fixture.resign(self.root)
        with self.error("ustar format"):
            release.check(self.root)

    def test_disk_magic_size_count_mask_and_extent_corruptions_are_rejected(self):
        file = self.root / "disks/d1.img"
        original = file.read_bytes()
        cases = ((0, b"BADMAGIC"), (8, struct.pack("<I", 6)), (12, struct.pack("<I", 0)),
                 (80, struct.pack("<Q", 0)), (88, struct.pack("<Q", 2**63)))
        for start, changed in cases:
            with self.subTest(start=start):
                data = bytearray(original)
                data[start:start + len(changed)] = changed
                file.write_bytes(data)
                fixture.resign(self.root)
                with self.error("D1"):
                    release.check(self.root)
        file.write_bytes(original[:-1])
        fixture.resign(self.root)
        with self.error("D1 image size"):
            release.check(self.root)

    def test_disk_fixed_payload_model_and_padding_are_checked(self):
        file = self.root / "disks/d1.img"
        original = file.read_bytes()
        model_lba = struct.unpack_from("<Q", original, 16 + 4 * 80 + 64)[0]
        for start in (512, model_lba * 512, len(original) - 1):
            with self.subTest(start=start):
                data = bytearray(original)
                data[start] ^= 1
                file.write_bytes(data)
                fixture.resign(self.root)
                with self.error("D1"):
                    release.check(self.root)

    def test_model_pin_and_assistant_profile_must_agree(self):
        fixture.resign(self.root, model_sha256="none")
        with self.error("model input pin"):
            release.check(self.root)

    def test_large_real_model_image_remains_sector_aligned(self):
        model = self.cwd / "large.gguf"
        model.write_bytes(b"m" * (d1.IMAGE_SIZE + 17))
        image = d1.build_image(model_file=str(model))
        self.assertEqual(len(image) % 512, 0)
        disk = self.cwd / "large.img"
        disk.write_bytes(image)
        release.check_disk(disk, release.sha(model))

    def test_default_disk_bytes_remain_unchanged(self):
        # Re-derived from the lane base's actual builder, not from a second
        # invocation of the changed implementation.
        for with_model, checksum in ((False, "f2be37a426162ddc3f683a25dfddaa632388fade60165f101f7d6434fad99149"),
                                     (True, "7e03eb3486a4a20890c795cc61d3f5f569c05a7f5c9edce847ae768dc18bac7d")):
            with self.subTest(with_model=with_model):
                image = d1.build_image(with_model=with_model)
                self.assertEqual(len(image), 8 * 1024 * 1024)
                self.assertEqual(release.digest(image), checksum)

    def test_pe_normalization_changes_only_stamps_and_guid_and_is_idempotent(self):
        path = self.cwd / "boot.efi"
        before = fixture.pe_image()
        path.write_bytes(before)
        path.chmod(0o755)
        release.normalize_pe(path)
        expected = bytearray(before)
        for start, size in ((136, 4), (772, 4), (836, 16)):
            expected[start:start + size] = bytes(size)
        self.assertEqual(path.read_bytes(), expected)
        self.assertEqual(path.stat().st_mode & 0o777, 0o755)
        release.normalize_pe(path)
        self.assertEqual(path.read_bytes(), expected)

    def test_pe_malformed_headers_sections_and_debug_bounds_preserve_original(self):
        path = self.cwd / "invalid.efi"
        for offset, changed in ((0, b"NO"), (0x3c, struct.pack("<I", 2**31)),
                                (132, b"\0\0"), (220, b"\3\0"),
                                (412, struct.pack("<I", 2**31)), (312, struct.pack("<I", 0x9000)),
                                (792, struct.pack("<I", 2**31)), (784, struct.pack("<I", 8))):
            with self.subTest(offset=offset):
                data = bytearray(fixture.pe_image())
                data[offset:offset + len(changed)] = changed
                path.write_bytes(data)
                with self.error("PE|RSDS"):
                    release.normalize_pe(path)
                self.assertEqual(path.read_bytes(), data)

    def test_non_normalized_pe_is_rejected_with_fresh_checksum(self):
        (self.root / "esp/EFI/BOOT/BOOTX64.EFI").write_bytes(fixture.pe_image())
        fixture.resign(self.root)
        with self.error("not normalized"):
            release.check(self.root)

    def test_release_rejects_noncanonical_init_and_nested_member_before_packaging(self):
        path = self.cwd / "bad.toml"
        original = fixture.DEFAULT_COMPOSITION.decode()
        for old, new, message in (('features = "blk-conf-profile"', 'features = "other"', "unsupported init"),
                                  ('package = "init"', 'package = "other"', "unsupported init"),
                                  ('elf = "registry.elf"', 'elf = "nested/registry.elf"', "member name")):
            with self.subTest(new=new):
                path.write_text(original.replace(old, new, 1))
                with self.error(message):
                    release.roster(path, "assistant")

    def test_required_assistant_cannot_be_silently_dropped(self):
        path = self.cwd / "required.toml"
        path.write_text(fixture.DEFAULT_COMPOSITION.decode().replace('optional = "yes"\n', 'optional = "no"\n', 1))
        with self.error("optional assistant"):
            release.roster(path, "no-assistant")

    def test_source_only_changes_are_reported_and_allowed(self):
        rebuilt = fixture.bundle(self.cwd / "rebuilt", source_commit="a" * 40, source_tree_dirty="yes")
        self.assertTrue(release.compare(self.root, rebuilt)["source_changed"])

    def test_non_source_pin_drift_is_strict_and_exact_key_based(self):
        rebuilt = fixture.bundle(self.cwd / "rebuilt", rustc_version="source_commit=not a compiler")
        with self.error("DRIFT.*rustc_version"):
            release.compare(self.root, rebuilt)

    def test_artifact_drift_reports_path_after_integrity_checks(self):
        rebuilt = fixture.bundle(self.cwd / "rebuilt")
        (rebuilt / "linux-guest/bzImage").write_bytes(b"different linux")
        fixture.resign(rebuilt)
        with self.error("DRIFT.*linux-guest/bzImage"):
            release.compare(self.root, rebuilt)

    def test_comparison_checks_actual_reference_and_rebuilt_bytes(self):
        rebuilt = fixture.bundle(self.cwd / "rebuilt")
        for root in (self.root, rebuilt):
            with self.subTest(root=root):
                file = root / "vmm_smoke.elf"
                saved = file.read_bytes()
                file.write_bytes(b"corrupt")
                with self.error("checksum mismatch"):
                    release.compare(self.root, rebuilt)
                file.write_bytes(saved)

    def test_unknown_destination_and_source_ancestor_are_preserved(self):
        output = self.cwd / "unrelated"
        output.mkdir()
        (output / "keep").write_bytes(b"keep")
        with self.error("unrecorded"):
            release.destination(output)
        self.assertEqual((output / "keep").read_bytes(), b"keep")
        for path in (fixture.TOOLS.parent, fixture.TOOLS.parent.parent):
            with self.error("source repository"):
                release.destination(path, fixture.TOOLS.parent)

    def test_symlink_destination_ancestor_is_refused(self):
        parent = self.cwd / "redirect"
        parent.symlink_to(self.root, target_is_directory=True)
        with self.error("symlink"):
            release.destination(parent / "child")

    def test_successful_publication_replaces_valid_release_without_old_caches(self):
        (self.root / "cargo-target").mkdir()
        (self.root / "cargo-target/old").write_bytes(b"old cache")
        staging = fixture.bundle(self.cwd / "staged", "no-assistant")
        result = release.publish(staging, self.root)
        self.assertEqual(result["artifacts"], 28)
        self.assertFalse((self.root / "cargo-target/old").exists())
        self.assertFalse(staging.exists())
        self.assertFalse(list(self.cwd.glob("*.previous.*")))

    def test_invalid_staging_cannot_replace_previous_release(self):
        staging = fixture.bundle(self.cwd / "staged")
        before = fixture.tree_bytes(self.root)
        (staging / "vmm_smoke.elf").write_bytes(b"bad")
        with self.error("checksum mismatch"):
            release.publish(staging, self.root)
        self.assertEqual(fixture.tree_bytes(self.root), before)

    def test_publication_rename_failure_rolls_back_previous_directory(self):
        staging = fixture.bundle(self.cwd / "staged", "no-assistant")
        before = fixture.tree_bytes(self.root)
        rename = os.rename
        def fail_new(source, target):
            if Path(source) == staging:
                raise OSError("injected final rename failure")
            return rename(source, target)
        with patch.object(release.os, "rename", side_effect=fail_new):
            with self.assertRaisesRegex(OSError, "final rename failure"):
                release.publish(staging, self.root)
        self.assertEqual(fixture.tree_bytes(self.root), before)
        self.assertTrue(staging.exists())

    def test_cross_parent_publication_is_rejected(self):
        staging = fixture.bundle(self.cwd / "different/staged")
        with self.error("sibling staging"):
            release.publish(staging, self.root)

    def test_invalid_write_keeps_existing_manifest(self):
        before = (self.root / "MANIFEST.sha256").read_bytes()
        (self.root / "linux-guest/bzImage").write_bytes(b"")
        with self.error("empty shipped"):
            release.write(self.root, fixture.header(self.root))
        self.assertEqual((self.root / "MANIFEST.sha256").read_bytes(), before)

    def test_write_refuses_checksum_records_in_header_without_overwrite(self):
        before = (self.root / "MANIFEST.sha256").read_bytes()
        result = self.cli("write", self.root, input=before.decode())
        self.assertEqual(result.returncode, 1)
        self.assertIn("without checksum records", result.stderr)
        self.assertEqual((self.root / "MANIFEST.sha256").read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
