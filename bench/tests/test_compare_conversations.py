import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1]))

from compare_conversations import english_matches, measured, score, summarize


class PairedMetricsTests(unittest.TestCase):
    def test_latin_matches_require_alignment_and_count_duplicates(self):
        self.assertEqual(
            english_matches("यह file फिर file है".split(), "यह file फिर फाइल है".split()),
            (2, 1),
        )
        self.assertEqual(english_matches("ये open file है".split(), "ये file open है".split()), (2, 1))

    def test_no_speech_is_scored_as_deletions(self):
        metrics = score({"reference": "यह file है", "group": "hi-en-tutorials"}, "")
        self.assertTrue(metrics["empty"])
        self.assertEqual(metrics["wer_errors"], 3)
        self.assertEqual(metrics["latin_exact_matches"], 0)

    def test_summary_uses_corpus_wer_and_nearest_rank(self):
        first = score({"reference": "one", "group": "en-meetings"}, "")
        second = score({"reference": "one two three four", "group": "en-meetings"}, "one two three four")
        samples = [
            dict(first, audio_seconds=2, wall_seconds=1, peak_rss_mib=50),
            dict(second, audio_seconds=3, wall_seconds=3, peak_rss_mib=60),
        ]
        report = summarize(samples)
        self.assertEqual(report["wer"], 0.2)
        self.assertEqual(report["median_wall_seconds"], 2)
        self.assertEqual(report["p95_wall_seconds"], 3)
        self.assertEqual(report["median_peak_rss_mib"], 55)

    def test_process_measurement_preserves_output_and_reports_rss(self):
        output, elapsed, memory = measured(["/bin/sh", "-c", "printf test"], os.environ)
        self.assertEqual(output, "test")
        self.assertGreater(elapsed, 0)
        self.assertGreater(memory, 0)

    def test_process_measurement_cancels_hung_engines(self):
        with self.assertRaisesRegex(RuntimeError, "inference exceeded"):
            measured(["/bin/sh", "-c", "sleep 5"], os.environ, seconds=0.05)
