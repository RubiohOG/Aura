"""No real certificates, Keychain entries or personal profiles are needed."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "macos"))
import aura_sign as signing

TEAM = "TESTTEAM01"
IDENTITY = "F" * 40
INFO = f"Identifier={signing.BUNDLE}\nAuthority=Apple Development: Fixture\nTeamIdentifier={TEAM}\n"


class LocalSettings(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        env = patch.dict(os.environ, {"HOME": home.name}, clear=True)
        env.start()
        self.addCleanup(env.stop)
        self.config = Path(home.name) / ".config" / "aura" / "signing.env"
        self.config.parent.mkdir(parents=True)
        self.data = f"export RUBIOH_SIGN_IDENTITY={IDENTITY}\nexport RUBIOH_TEAM_ID={TEAM}\n"
        self.config.write_text(self.data)
        self.config.chmod(0o600)

    def test_local_settings_work_without_exporting_variables(self):
        line = f'  1) {IDENTITY} "Apple Development: Fixture"\n'
        with patch.object(signing, "output", return_value=line):
            self.assertEqual(signing.identity(), IDENTITY)
        self.assertEqual(signing.expected_team(signing.signing_settings()), TEAM)

    def test_environment_overrides_the_pair_only(self):
        os.environ["RUBIOH_SIGN_IDENTITY"] = "A" * 40
        with self.assertRaises(ValueError):
            signing.identity()
        os.environ["RUBIOH_TEAM_ID"] = "SECONDTEAM"
        self.assertEqual(signing.signing_settings()["RUBIOH_TEAM_ID"], "SECONDTEAM")

    def test_rejects_missing_extra_duplicate_and_executable_values(self):
        for data in ("", self.data.splitlines()[0], self.data + "OTHER=x",
                     self.data * 2, self.data.replace(IDENTITY, "$(whoami)")):
            self.config.write_text(data)
            with patch.object(signing, "output") as invoke, self.assertRaises(ValueError):
                signing.identity()
            invoke.assert_not_called()
        self.config.unlink()
        with self.assertRaises(FileNotFoundError):
            signing.identity()

    @unittest.skipIf(os.name != "posix", "macOS permissions")
    def test_rejects_shared_writes_and_symlinks(self):
        self.config.chmod(0o622)
        with self.assertRaises(ValueError):
            signing.identity()
        self.config.chmod(0o600)
        actual = self.config.rename(self.config.with_suffix(".source"))
        self.config.symlink_to(actual)
        with self.assertRaises(ValueError):
            signing.identity()


@patch.dict(os.environ, RUBIOH_TEAM_ID=TEAM, RUBIOH_SIGN_IDENTITY=IDENTITY)
class Signing(unittest.TestCase):
    def test_missing_and_ad_hoc_identity_never_reach_codesign(self):
        for identity in ("", "-", "Apple Development", "F" * 39):
            with patch.dict(os.environ, RUBIOH_SIGN_IDENTITY=identity), patch.object(signing, "output") as invoke:
                with self.assertRaises(ValueError):
                    signing.identity()
                invoke.assert_not_called()

    def test_one_valid_identity_required(self):
        line = f'  1) {IDENTITY} "Apple Development: Fixture"\n'
        for invalid in ("", line + line, line.replace("Apple Development", "Developer ID Application")):
            with patch.object(signing, "output", return_value=invalid), self.assertRaises(ValueError):
                signing.identity()
        with patch.object(signing, "output", return_value=line):
            self.assertEqual(signing.identity(), IDENTITY)

    def test_different_team_identifier_and_signature_are_rejected(self):
        for invalid in (INFO.replace(TEAM, "WRONGTEAM0"), INFO.replace(signing.BUNDLE, "other"),
                        INFO.replace("Apple Development", "Developer ID Application")):
            with patch.object(signing, "output", side_effect=["", invalid]), self.assertRaises(ValueError):
                signing.verify(Path("Fixture.app"))

    def test_requirements_are_checked_in_both_directions(self):
        comparisons = []

        def codesign(*args):
            if "--display" in args:
                args[-2].write_text(f"designated => identity-{args[-1]}\n")
            elif "-R" in args:
                comparisons.append((args[-2].read_text(), str(args[-1])))
            return ""

        with patch.object(signing, "verify"), patch.object(signing, "output", side_effect=codesign):
            signing.compatible(Path("A"), Path("B"))
        self.assertEqual(comparisons, [("identity-A", "B"), ("identity-B", "A")])

    def test_a_failed_integrity_check_stops_verification(self):
        with patch.object(signing, "output", side_effect=subprocess.CalledProcessError(1, "codesign")):
            with self.assertRaises(subprocess.CalledProcessError):
                signing.verify(Path("Fixture.app"))


if __name__ == "__main__":
    unittest.main()
