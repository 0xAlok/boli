#!/usr/bin/env python3
"""Run paired, startup-inclusive CPU benchmarks for the pinned Boli cohorts."""

import argparse
import hashlib
import json
import math
import os
import platform
import re
import select
import shlex
import shutil
import signal
import statistics
import subprocess
import tempfile
import time
from collections import defaultdict
from pathlib import Path

from evaluate import audio_seconds, edit_distance, normalize, read_manifest


PACKS = {"en": "en-ru-uk", "pt": "en-es-it-pt", "hi": "hi-mr-ur"}
ENGINES = ("tinyasr", "voxtype")


def measured(command, env, seconds=120):
    # Redirect output to files so a verbose child cannot block before it exits.
    with tempfile.TemporaryFile() as stdout, tempfile.TemporaryFile() as stderr:
        start = time.perf_counter()
        with subprocess.Popen(
            command, env=env, stdout=stdout, stderr=stderr, start_new_session=True,
        ) as child:
            with os.fdopen(os.pidfd_open(child.pid), "rb") as pid:
                ready, _, _ = select.select([pid], [], [], seconds)
            if not ready:
                os.killpg(child.pid, signal.SIGKILL)
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
            elapsed = time.perf_counter() - start
        stdout.seek(0)
        stderr.seek(0)
        output = stdout.read().decode("utf-8").strip()
        error = stderr.read().decode("utf-8", errors="replace").strip()
    if not ready:
        raise RuntimeError(f"inference exceeded {seconds}s: {command}")
    if child.returncode and error not in (
        "boli: TinyASR returned no speech", "boli: the ASR engine returned no text",
    ):
        raise RuntimeError(f"{command} failed ({child.returncode}): {error}")
    return output, elapsed, usage.ru_maxrss / 1024


def english_matches(reference, hypothesis):
    """Among minimum-edit alignments, maximize exact matches to Latin reference words."""
    previous = [(index, 0) for index in range(len(hypothesis) + 1)]
    latin_ref = 0
    for index, word in enumerate(reference, 1):
        latin = bool(re.fullmatch(r"[a-z]+", word))
        latin_ref += latin
        current = [(index, 0)]
        for other_index, other in enumerate(hypothesis, 1):
            left_errors, left_matches = current[-1]
            up_errors, up_matches = previous[other_index]
            diag_errors, diag_matches = previous[other_index - 1]
            exact = word == other
            current.append(min(
                (left_errors + 1, left_matches),
                (up_errors + 1, up_matches),
                (diag_errors + (not exact), diag_matches - (exact and latin)),
            ))
        previous = current
    return latin_ref, -previous[-1][1]


def score(row, hypothesis):
    reference = normalize(row["reference"])
    result = normalize(hypothesis)
    ref_words = reference.split()
    hyp_words = result.split()
    metrics = {
        "wer_errors": edit_distance(ref_words, hyp_words), "reference_words": len(ref_words),
        "cer_errors": edit_distance(list(reference), list(result)), "reference_characters": len(reference),
        "empty": not result,
    }
    if row["group"] == "hi-en-tutorials":
        count, matched = english_matches(ref_words, hyp_words)
        metrics.update(latin_reference_words=count, latin_exact_matches=matched)
    return metrics


def summarize(samples):
    latency = sorted(sample["wall_seconds"] for sample in samples)
    memory = [sample["peak_rss_mib"] for sample in samples]
    counts = {
        key: sum(sample[key] for sample in samples)
        for key in ("reference_words", "wer_errors", "reference_characters", "cer_errors", "empty")
    }
    seconds = sum(sample["audio_seconds"] for sample in samples)
    result = {
        "clips": len(samples), "audio_seconds": seconds, **counts,
        "wer": counts["wer_errors"] / counts["reference_words"],
        "cer": counts["cer_errors"] / counts["reference_characters"],
        "median_wall_seconds": statistics.median(latency),
        "p95_wall_seconds": latency[math.ceil(len(latency) * 0.95) - 1],
        "rtf": sum(latency) / seconds,
        "median_peak_rss_mib": statistics.median(memory), "max_peak_rss_mib": max(memory),
    }
    if "latin_reference_words" in samples[0]:
        total = sum(sample["latin_reference_words"] for sample in samples)
        matches = sum(sample["latin_exact_matches"] for sample in samples)
        result.update(latin_reference_words=total, latin_exact_matches=matches)
    return result


def checksum(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def compare(args, scratch):
    qwen = args.qwen_model.resolve()
    voxtype = Path(shutil.which("voxtype") or "").resolve()
    if not voxtype.is_file():
        raise RuntimeError("voxtype is required")
    config = scratch / "voxtype.toml"
    config.write_text(
        '[gguf]\narchitecture = "qwen3_asr"\n'
        f"model = {json.dumps(str(qwen), ensure_ascii=False)}\n"
    )
    shim = scratch / "voxtype"
    shim.write_text(
        "#!/bin/sh\nexec "
        + shlex.join([str(voxtype), "--config", str(config), "--gguf-backend", args.qwen_backend,
                      "--threads", str(len(args.cpus))])
        + ' "$@"\n'
    )
    shim.chmod(0o700)
    env = os.environ.copy()
    # Ignore Voxtype-specific environment overrides from the logged-in session.
    qwen_env = {name: value for name, value in env.items() if not name.startswith("VOXTYPE_")}
    qwen_env["PATH"] = f"{scratch}{os.pathsep}{env['PATH']}"
    vad = args.models / "silero_vad.onnx"
    paths = {language: args.models / f"{pack}.tzf" for language, pack in PACKS.items()}
    rows = read_manifest(args.manifest)
    model_paths = [qwen, vad, *(paths[language] for language in sorted({row["language"] for row in rows}))]
    model_hashes = {path.name: checksum(path) for path in model_paths}
    if any(not row.get("group") or not row.get("id") for row in rows):
        raise ValueError("the paired manifest needs group and id columns")
    per_clip = []
    groups = defaultdict(lambda: defaultdict(list))
    for index, row in enumerate(rows):
        language = row["language"]
        tiny_env = dict(
            env, BOLI_TINYASR_MODEL=str(paths[language]), BOLI_TINYASR_VAD=str(vad),
            BOLI_TINYASR_THREADS=str(len(args.cpus)),
            BOLI_TINYASR_BEAM=str(args.tiny_beam),
        )
        duration = audio_seconds(Path(row["audio"]))
        order = ENGINES if index % 2 == 0 else ENGINES[::-1]
        for backend in order:
            hypothesis, elapsed, rss = measured(
                [args.boli, "transcribe", row["audio"], "--language", language, "--backend", backend],
                tiny_env if backend == "tinyasr" else qwen_env,
            )
            record = {
                "id": row["id"], "group": row["group"], "backend": backend,
                "audio_seconds": duration, "wall_seconds": elapsed, "peak_rss_mib": rss,
                **score(row, hypothesis),
            }
            per_clip.append(record)
            groups[row["group"]][backend].append(record)
        if index % 8 == 7 or index == len(rows) - 1:
            print(f"Paired clips complete: {index + 1}/{len(rows)}", flush=True)
    return {
        "platform": platform.platform(), "cpus": args.cpus, "qwen_backend": args.qwen_backend,
        "tinyasr_beam": args.tiny_beam,
        "requested_threads_per_engine": len(args.cpus),
        "voxtype_version": subprocess.check_output([voxtype, "--version"], text=True).strip(),
        "voxtype_sha256": checksum(voxtype),
        "boli_version": subprocess.check_output([args.boli, "--version"], text=True).strip(),
        "boli_sha256": checksum(Path(args.boli)), "model_sha256": model_hashes,
        "groups": {
            group: {backend: summarize(samples) for backend, samples in configs.items()}
            for group, configs in groups.items()
        },
        "per_clip": per_clip,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--boli", default="./target/release/boli")
    parser.add_argument("--models", type=Path, required=True, help="directory with unpacked TinyASR packs")
    parser.add_argument("--qwen-model", type=Path, required=True)
    parser.add_argument("--qwen-backend", choices=("cpu", "cpu_accel"), default="cpu")
    parser.add_argument("--tiny-beam", type=int, choices=range(1, 5), default=4)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cpus", metavar="LIST", default=",".join(map(str, sorted(os.sched_getaffinity(0))[:4])),
                        help="comma-separated CPU IDs; use one logical CPU per physical core")
    args = parser.parse_args()
    args.cpus = sorted({int(cpu) for cpu in args.cpus.split(",")})
    os.sched_setaffinity(0, args.cpus)
    with tempfile.TemporaryDirectory(prefix="boli-paired-") as directory:
        report = compare(args, Path(directory))
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    for group, configs in report["groups"].items():
        for backend, metrics in configs.items():
            print(f"{group:17} {backend:7} n={metrics['clips']:2} WER={metrics['wer']:.1%} "
                  f"CER={metrics['cer']:.1%} p50={metrics['median_wall_seconds']:.2f}s "
                  f"p95={metrics['p95_wall_seconds']:.2f}s RSS={metrics['median_peak_rss_mib']:.0f}MiB")


if __name__ == "__main__":
    main()
