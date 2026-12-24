"""Regression checks for the distinction between rendering and desktop visibility."""
import json
import unittest
from unittest.mock import patch

from compare import measure


def trace(**changes):
    probe = dict(shot="ready", playing=True, progress=8, mini=False, home=False, fullscreen=True,
                 adaptive=True, lyrics=False, expanded=True, occluded=None, right_pt=40,
                 width=1240, height=780, art=True, art_tab=True, volume=0, failed=False,
                 reduce_motion=True, immersive=True, minimized=False)
    probe.update(changes)
    return "gl: test\ntesttrack00: playing\nwindow-probe " + json.dumps(probe)


class RenderedChecks(unittest.TestCase):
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
