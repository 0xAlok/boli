import importlib.util
import tempfile
import unittest
import wave
from pathlib import Path


MODULE_PATH = Path(__file__).parents[1] / "evaluate.py"
SPEC = importlib.util.spec_from_file_location("boli_evaluate", MODULE_PATH)
evaluate = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(evaluate)


class MetricsTests(unittest.TestCase):
    def test_normalization_folds_case_and_punctuation(self):
        self.assertEqual(evaluate.normalize("Hello, WORLD!"), "hello world")

    def test_word_error_distance_counts_substitution_and_insertion(self):
        self.assertEqual(
            evaluate.edit_distance(["we", "speak"], ["we", "now", "speak"]),
            1,
        )

    def test_character_error_distance(self):
        self.assertEqual(evaluate.edit_distance(list("cat"), list("cut")), 1)

    def test_evaluation_aggregates_sample_metrics(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            audio_path = root / "fixture.wav"
            with wave.open(str(audio_path), "wb") as audio:
                audio.setnchannels(1)
                audio.setsampwidth(2)
                audio.setframerate(16_000)
                audio.writeframes(b"\0\0" * 16_000)
            boli = root / "boli-fixture"
            boli.write_text("#!/bin/sh\nprintf 'Hello, world!\\n'\n", encoding="utf-8")
            boli.chmod(0o700)

            report = evaluate.evaluate(
                [
                    {
                        "audio": str(audio_path),
                        "language": "en",
                        "reference": "Hello world.",
                    }
                ],
                str(boli),
                "native",
            )

            self.assertEqual(report["by_language"]["en"]["wer"], 0)
            self.assertEqual(report["by_language"]["en"]["cer"], 0)
            self.assertEqual(report["by_language"]["en"]["audio_seconds"], 1)


if __name__ == "__main__":
    unittest.main()
