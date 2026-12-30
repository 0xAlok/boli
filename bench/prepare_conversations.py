#!/usr/bin/env python3
"""Materialize a deterministic ASR sample from pinned public Parquet test splits."""

import argparse
import bisect
import concurrent.futures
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


# Dataset, revision, path prefix for test shards, shard count, reference columns.
SOURCES = {
    "en-meetings": (
        "edinburghcstr/ami", "46f28f2503e2ec48f8867a84eef356c70476beab", "ihm/test", 4,
        ("text", "begin_time", "end_time"),
    ),
    "pt-conversation": (
        "VoiceArena/MonsoonASR-pt-BR", "cad09c3ee91c5d789b28ba18bfe7a5360d5e66e5", "data/test", 1,
        ("text", "audio_length_s"),
    ),
    "hi-conversation": (
        "VoiceArena/MonsoonASR-Open-ASR-leaderboard-hi-IN",
        "a4b7375e9adea16c16100295976cdb0aabd9fb6d", "data/test", 1,
        ("lattice", "audio_length_s"),
    ),
    "hi-en-tutorials": (
        "dianavdavidson/MUCS-Hinglish", "3c66ee127a7b0e0a746d4df1002858567135edc1", "data/test", 2,
        ("transcript", "count_english_words", "count_dev_words", "segment_part"),
    ),
}


def download(group, shard, cache):
    dataset, revision, prefix, count, _ = SOURCES[group]
    path = cache / f"{group}-{revision}-{shard}.parquet"
    if not path.exists():
        staging = path.with_suffix(".part")
        url = (f"https://huggingface.co/datasets/{dataset}/resolve/{revision}/"
               f"{prefix}-{shard:05d}-of-{count:05d}.parquet")
        with urllib.request.urlopen(url, timeout=120) as response, staging.open("wb") as output:
            shutil.copyfileobj(response, output)
        staging.replace(path)
    return path


def reference_for(group, row):
    if group == "hi-conversation":
        # Canonical-string WER, distinct from the source's orthographic lattice score.
        return " ".join(variants[0] for variants in row["lattice"])
    return row["transcript"] if group == "hi-en-tutorials" else row["text"]


def eligible(group, row):
    if group == "en-meetings":
        duration = row["end_time"] - row["begin_time"]
    else:
        duration = row.get("audio_length_s")
    if duration is not None and not 2.5 <= float(duration) <= 18:
        return False
    if group == "hi-en-tutorials" and (
        row["count_english_words"] < 2 or row["count_dev_words"] < 3 or int(row["segment_part"]) == 0
    ):
        return False
    return len(normalize(reference_for(group, row)).split()) >= 5


def select(group, files, count):
    columns = [*SOURCES[group][-1], "speaker_id"]
    eligible_by_speaker = {}
    for shard, file in enumerate(files):
        for index, row in enumerate(file.read(columns=columns).to_pylist()):
            if eligible(group, row):
                eligible_by_speaker.setdefault(row["speaker_id"], []).append({"shard": shard, "row": index})
    randomizer = random.Random(f"boli-conversations-v1:{group}")
    speakers = randomizer.sample(sorted(eligible_by_speaker), count)
    return [randomizer.choice(eligible_by_speaker[speaker]) for speaker in speakers]


def materialize(group, files, clips, output):
    audio_rows = {}
    references = {}
    for shard in sorted({clip["shard"] for clip in clips}):
        file = files[shard]
        wanted = sorted(clip["row"] for clip in clips if clip["shard"] == shard)
        offset = 0
        for block in range(file.num_row_groups):
            end = offset + file.metadata.row_group(block).num_rows
            indices = wanted[bisect.bisect_left(wanted, offset):bisect.bisect_left(wanted, end)]
            if indices:
                table = file.read_row_group(block, columns=["audio", *SOURCES[group][-1]])
                for index in indices:
                    key = (shard, index)
                    row = table.slice(index - offset, 1).to_pylist()[0]
                    audio_rows[key] = row["audio"]["bytes"]
                    references[key] = reference_for(group, row)
            offset = end
    for clip in clips:
        key = (clip["shard"], clip["row"])
        audio = audio_rows[key]
        reference = references[key]
        pinned = {
            **clip, "source_sha256": hashlib.sha256(audio).hexdigest(),
            "reference_sha256": hashlib.sha256(reference.encode()).hexdigest(),
        }
        if any(pinned.get(name) != expected for name, expected in clip.items()):
            raise ValueError(f"{group} {key}: pinned data does not match")
        ident = f"{group}-{key[0]}-{key[1]}"
        path = output / f"{ident}.wav"
        subprocess.run(
            ["ffmpeg", "-v", "error", "-y", "-i", "pipe:0", "-map", "0:a:0",
             "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", str(path)],
            input=audio, check=True,
        )
        yield {
            "audio": path.name, "language": group.split("-")[0], "reference": reference,
            "group": group, "id": ident,
        }, pinned


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("selection", type=Path, help="pinned selection JSON")
    parser.add_argument("output", type=Path, help="directory for WAVs and manifest.tsv")
    parser.add_argument("--select", type=int, metavar="COUNT", help="create COUNT clips per group")
    args = parser.parse_args()
    if args.select is not None and (args.select < 1 or args.selection.exists()):
        parser.error("--select needs a positive count and a new selection path")
    cache = args.output / "parquet"
    cache.mkdir(parents=True, exist_ok=True)
    selection = {} if args.select else json.loads(args.selection.read_text())
    fields = ("audio", "language", "reference", "group", "id")
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        shards = {
            group: [pool.submit(download, group, shard, cache) for shard in range(source[3])]
            for group, source in SOURCES.items()
        }
        with (args.output / "manifest.tsv").open("w", encoding="utf-8", newline="") as output:
            writer = csv.DictWriter(output, fieldnames=fields, delimiter="\t")
            writer.writeheader()
            for group, pending in shards.items():
                files = [pq.ParquetFile(task.result()) for task in pending]
                clips = select(group, files, args.select) if args.select else selection[group]
                selection[group] = []
                for record, pinned in materialize(group, files, clips, args.output):
                    writer.writerow(record)
                    selection[group].append(pinned)
                output.flush()
                print(f"{group}: {len(clips)} clips", flush=True)
    if args.select:
        args.selection.write_text(json.dumps(selection, indent=2) + "\n")


if __name__ == "__main__":
    main()
