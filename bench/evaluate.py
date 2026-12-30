#!/usr/bin/env python3
"""Evaluate Boli against a local TSV manifest; standard library only."""

from __future__ import annotations

import argparse
import csv
import json
import re
import subprocess
import sys
import time
import unicodedata
import wave
from collections import defaultdict
from pathlib import Path


REQUIRED_COLUMNS = {"audio", "language", "reference"}


def normalize(text: str) -> str:
    text = unicodedata.normalize("NFKC", text).casefold()
    text = "".join(
        " " if unicodedata.category(char).startswith("P") else char
        for char in text
    )
    return re.sub(r"\s+", " ", text).strip()


def edit_distance(reference: list[str], hypothesis: list[str]) -> int:
    previous = list(range(len(hypothesis) + 1))
    for row, ref_token in enumerate(reference, start=1):
        current = [row]
        for column, hyp_token in enumerate(hypothesis, start=1):
            current.append(
                min(
                    current[-1] + 1,
                    previous[column] + 1,
                    previous[column - 1] + (ref_token != hyp_token),
                )
            )
        previous = current
    return previous[-1]


def audio_seconds(path: Path) -> float:
    with wave.open(str(path), "rb") as audio:
        frames = audio.getnframes()
        rate = audio.getframerate()
    return frames / rate if rate else 0.0


def read_manifest(path: Path) -> list[dict[str, str]]:
    with path.open(encoding="utf-8", newline="") as manifest:
        reader = csv.DictReader(manifest, delimiter="\t")
        fields = set(reader.fieldnames or [])
        missing = REQUIRED_COLUMNS - fields
        if missing:
            raise ValueError(f"manifest is missing columns: {', '.join(sorted(missing))}")
        rows = [row for row in reader if row.get("audio") and row.get("reference")]
    if not rows:
        raise ValueError("manifest has no usable rows")
    for row in rows:
        audio = Path(row["audio"]).expanduser()
        if not audio.is_absolute():
            audio = path.parent / audio
        row["audio"] = str(audio.resolve())
    return rows


def evaluate(
    rows: list[dict[str, str]],
    binary: str,
    script: str,
    backend: str = "voxtype",
) -> dict:
    results = []
    for index, row in enumerate(rows, start=1):
        audio = Path(row["audio"]).expanduser().resolve()
        if not audio.is_file():
            raise ValueError(f"row {index}: audio file does not exist: {audio}")
        reference = row["reference"]
        language = row["language"].strip() or "auto"
        command = [
            binary,
            "transcribe",
            str(audio),
            "--language",
            language,
            "--script",
            script,
            "--backend",
            backend,
        ]
        started = time.perf_counter()
        process = subprocess.run(command, capture_output=True, text=True, check=False)
        elapsed = time.perf_counter() - started
        if process.returncode:
            detail = process.stderr.strip() or process.stdout.strip()
            raise RuntimeError(f"row {index}: Boli failed: {detail}")
        hypothesis = process.stdout.strip()
        if not hypothesis:
            raise RuntimeError(f"row {index}: Boli returned empty text")

        ref_words = normalize(reference).split()
        hyp_words = normalize(hypothesis).split()
        ref_chars = list(normalize(reference))
        hyp_chars = list(normalize(hypothesis))
        seconds = audio_seconds(audio)
        results.append(
            {
                "audio": str(audio),
                "language": language,
                "reference": reference,
                "hypothesis": hypothesis,
                "wer_errors": edit_distance(ref_words, hyp_words),
                "reference_words": len(ref_words),
                "cer_errors": edit_distance(ref_chars, hyp_chars),
                "reference_characters": len(ref_chars),
                "audio_seconds": seconds,
                "wall_seconds": elapsed,
                "real_time_factor": elapsed / seconds if seconds else None,
            }
        )

    by_language: dict[str, dict[str, float | int]] = defaultdict(
        lambda: {
            "samples": 0,
            "wer_errors": 0,
            "reference_words": 0,
            "cer_errors": 0,
            "reference_characters": 0,
            "audio_seconds": 0.0,
            "wall_seconds": 0.0,
        }
    )
    for result in results:
        aggregate = by_language[result["language"]]
        aggregate["samples"] += 1
        for key in (
            "wer_errors",
            "reference_words",
            "cer_errors",
            "reference_characters",
            "audio_seconds",
            "wall_seconds",
        ):
            aggregate[key] += result[key]
    for aggregate in by_language.values():
        aggregate["wer"] = (
            aggregate["wer_errors"] / aggregate["reference_words"]
            if aggregate["reference_words"]
            else None
        )
        aggregate["cer"] = (
            aggregate["cer_errors"] / aggregate["reference_characters"]
            if aggregate["reference_characters"]
            else None
        )
        aggregate["real_time_factor"] = (
            aggregate["wall_seconds"] / aggregate["audio_seconds"]
            if aggregate["audio_seconds"]
            else None
        )
    return {"script": script, "backend": backend, "samples": results, "by_language": dict(by_language)}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="UTF-8 TSV: audio, language, reference")
    parser.add_argument("--boli", default="boli", help="Boli executable (default: boli)")
    parser.add_argument("--backend", choices=("voxtype", "tinyasr"), default="voxtype")
    parser.add_argument(
        "--script", choices=("native", "latin", "hinglish"), default="native"
    )
    parser.add_argument("--output", type=Path, help="write full JSON results to this path")
    args = parser.parse_args()

    try:
        report = evaluate(read_manifest(args.manifest), args.boli, args.script, args.backend)
    except (OSError, ValueError, RuntimeError, wave.Error) as error:
        print(f"evaluate: {error}", file=sys.stderr)
        return 1

    if args.output:
        args.output.write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )
    for language, metrics in sorted(report["by_language"].items()):
        print(
            f"{language:>6}  n={metrics['samples']:>3}  "
            f"WER={metrics['wer']:.3f}  CER={metrics['cer']:.3f}  "
            f"RTF={metrics['real_time_factor']:.3f}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
