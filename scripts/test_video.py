"""Check acceptance criteria against RGB24 frames from FFmpeg."""
import unittest
from acceptance import verify_green_frames


class DecodedFramesTest(unittest.TestCase):
    def test_clean_eof_before_requested_frame_fails(self):
        with self.assertRaisesRegex(ValueError, "3/95"):
            verify_green_frames(bytes((0, 255, 0)) * 3, 95)

    def test_wrong_first_frame_fails_even_if_playback_recovers(self):
        with self.assertRaisesRegex(ValueError, "frame 1"):
            verify_green_frames(bytes((128, 128, 128, 0, 255, 0)), 2)

    def test_accepts_small_compression_error(self):
        verify_green_frames(bytes((6, 246, 5)), 1)
