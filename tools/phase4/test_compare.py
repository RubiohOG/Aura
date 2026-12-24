"""Regression checks for the distinction between rendering and desktop visibility."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from compare import check, measure


def trace(**changes):
    probe = dict(shot="ready", playing=True, progress=8, mini=False, home=False, fullscreen=True,
                 adaptive=True, lyrics=False, expanded=True, occluded=None, right_pt=40,
                 width=1240, height=780, art=True, art_tab=True, volume=0, failed=False,
                 reduce_motion=True, immersive=True, minimized=False)
    probe.update(changes)
    return "gl: test\ntesttrack00: playing\nwindow-probe " + json.dumps(probe)


class RenderedChecks(unittest.TestCase):
    @patch("subprocess.run")
    def test_track_duration_applies_to_audio_records_and_lyrics(self, run):
        run.side_effect = lambda cmd, **kw: Path(cmd[-1]).touch()
        with tempfile.TemporaryDirectory() as root:
            for duration in (179, 180, 480):
                folder = Path(root) / str(duration)
                folder.mkdir()
                records, lyrics = check.fixtures(folder, 8080, duration)
                self.assertIn(f"duration={duration}", " ".join(run.call_args.args[0]))
                self.assertTrue(all(r["duration_ms"] == duration * 1000 and r["track"]["duration"] == duration
                                    for r in records.values()))
                last = json.loads(lyrics)["sources"][0]["lines"][-1]
                self.assertEqual(last["start"] + last["dur"], duration * 1000)

    def test_strict_verification_still_requires_visibility(self):
        with self.assertRaises(RuntimeError):
            measure.validate("full-art", trace(), recommended=True)
        self.assertEqual(measure.validate("full-art", trace(occluded=False), True), "visible")

    @patch("verify.bright_pixels", return_value=[80])
    def test_rendered_window_with_missing_appkit_info_remains_unknown(self, pixels):
        self.assertEqual(measure.validate("full-art", trace(), True, "frame.png"), "unknown")
        pixels.assert_called_once()

    @patch("verify.bright_pixels", return_value=[80])
    def test_invalid_states_still_fail(self, pixels):
        for key, value in [("occluded", True), ("minimized", True), ("playing", False), ("art", False),
                           ("volume", 0.3), ("failed", True), ("art_tab", False), ("immersive", False)]:
            with self.subTest(key=key), self.assertRaises(RuntimeError):
                measure.validate("full-art", trace(**{key: value}), True, "frame.png")

    @patch("verify.bright_pixels", return_value=[0])
    def test_blank_capture_is_rejected(self, pixels):
        with self.assertRaises(RuntimeError):
            measure.validate("full-art", trace(), True, "frame.png")


if __name__ == "__main__":
    unittest.main()
