#!/usr/bin/env python3
"""Materialize a pinned sample of spontaneous Hindi-English speech.

Source test split (single Parquet shard):
VoiceArena-style mirror of IndicVoices Hinglish at a pinned revision.
References use the source's mixed-script form: Hindi in Devanagari with
English words in Latin script, which is exactly the output Boli targets.
"""

import argparse
import bisect
import csv
import hashlib
import json
import random
import shutil
import subprocess
import urllib.request
from pathlib import Path

import pyarrow.parquet as pq

from evaluate import normalize

DATASET = "dianavdavidson/indicvoices-hinglish-spontaneous"
REVISION = "ed131c55109e467bfa079343732577a7ba7e3e71"
GROUP = "hi-en-spontaneous"
COLUMNS = (
    "audio",
    "hinglish_mixed_scripts",
    "duration",
    "count_english_words",
    "count_dev_words_with_dupes",
    "speaker_id",
)


def download(cache: Path) -> Path:
    path = cache / f"{GROUP}-{REVISION}.parquet"
    if not path.exists():
        staging = path.with_suffix(".part")
        url = (
            f"https://huggingface.co/datasets/{DATASET}/resolve/{REVISION}/"
            "data/test-00000-of-00001.parquet"
        )
        with urllib.request.urlopen(url, timeout=180) as response, staging.open("wb") as output:
            shutil.copyfileobj(response, output)
        staging.replace(path)
    return path


def eligible(row) -> bool:
    return (
        2.5 <= float(row["duration"]) <= 18
        and row["count_english_words"] >= 2
        and row["count_dev_words_with_dupes"] >= 3
        and len(normalize(row["hinglish_mixed_scripts"]).split()) >= 5
    )


def select(file: pq.ParquetFile, count: int) -> list[dict]:
    by_speaker: dict[str, list[int]] = {}
    for index, row in enumerate(file.read(columns=COLUMNS[1:]).to_pylist()):
        if eligible(row):
            by_speaker.setdefault(row["speaker_id"], []).append(index)
    randomizer = random.Random("boli-hinglish-spontaneous-v1")
    speakers = randomizer.sample(sorted(by_speaker), count)
    return [{"shard": 0, "row": randomizer.choice(by_speaker[speaker])} for speaker in speakers]


def materialize(file: pq.ParquetFile, clips: list[dict], output: Path):
    wanted = sorted(clip["row"] for clip in clips)
    rows: dict[int, dict] = {}
    offset = 0
    for block in range(file.num_row_groups):
        end = offset + file.metadata.row_group(block).num_rows
        indices = wanted[bisect.bisect_left(wanted, offset) : bisect.bisect_left(wanted, end)]
        if indices:
            table = file.read_row_group(block, columns=list(COLUMNS))
            for index in indices:
                rows[index] = table.slice(index - offset, 1).to_pylist()[0]
        offset = end
    pinned = []
    for clip in clips:
        row = rows[clip["row"]]
        audio = row["audio"]["bytes"]
        reference = row["hinglish_mixed_scripts"]
        entry = {
            **clip,
            "source_sha256": hashlib.sha256(audio).hexdigest(),
            "reference_sha256": hashlib.sha256(reference.encode()).hexdigest(),
        }
        if any(entry.get(name) != expected for name, expected in clip.items()):
            raise ValueError(f"row {clip['row']}: pinned data does not match")
        ident = f"{GROUP}-{clip['row']}"
        path = output / f"{ident}.wav"
        subprocess.run(
            ["ffmpeg", "-v", "error", "-y", "-i", "pipe:0", "-map", "0:a:0",
             "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", str(path)],
            input=audio, check=True,
        )
        yield (
            {
                "audio": path.name,
                "language": "hi",
                "reference": reference,
                "group": GROUP,
                "id": ident,
            },
            entry,
        )
        pinned.append(entry)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("selection", type=Path, help="pinned selection JSON")
    parser.add_argument("output", type=Path, help="directory for WAVs and manifest.tsv")
    parser.add_argument("--select", type=int, metavar="COUNT", help="create a new selection")
    args = parser.parse_args()
    if args.select is not None and (args.select < 1 or args.selection.exists()):
        parser.error("--select needs a positive count and a new selection path")
    cache = args.output / "parquet"
    cache.mkdir(parents=True, exist_ok=True)
    file = pq.ParquetFile(download(cache))
    clips = select(file, args.select) if args.select else json.loads(args.selection.read_text())[GROUP]
    fields = ("audio", "language", "reference", "group", "id")
    pinned = []
    with (args.output / "manifest.tsv").open("w", encoding="utf-8", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=fields, delimiter="\t")
        writer.writeheader()
        for record, entry in materialize(file, clips, args.output):
            writer.writerow(record)
            pinned.append(entry)
    print(f"{GROUP}: {len(pinned)} clips")
    if args.select:
        args.selection.write_text(json.dumps({GROUP: pinned}, indent=2) + "\n")


if __name__ == "__main__":
    main()
