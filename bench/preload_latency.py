#!/usr/bin/env python3
"""Compare release-to-text latency with and without TinyASR preloading on Linux."""

import argparse
import os
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

from compare_conversations import PACKS
from evaluate import read_manifest


CAPTURE = """#!/usr/bin/env python3
import os, shutil, signal, sys
signal.signal(signal.SIGINT, lambda *_: sys.exit(0))
signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
signal.alarm(15)
wav = sys.argv[-1]
shutil.copyfile(os.environ["BOLI_FIXTURE"], wav + ".tmp")
os.replace(wav + ".tmp", wav)
signal.pause()
"""


def trial(binary, root, env, language, cold, hold):
    start = [binary, "start", "--backend", "tinyasr", "--language", language]
    if cold:
        start.append("--cold")
    subprocess.run(start, env=env, capture_output=True, text=True, check=True, timeout=5)
    try:
        time.sleep(hold)
        before = time.perf_counter()
        stop = subprocess.run(
            [binary, "stop"], env=env, capture_output=True, text=True, timeout=20,
        )
        elapsed = time.perf_counter() - before
        if stop.returncode and stop.stderr.strip() != "boli: TinyASR returned no speech":
            raise RuntimeError(stop.stderr)
        leftovers = set((root / "boli").iterdir()) - {root / "boli/control.lock"}
        if leftovers:
            raise RuntimeError(f"Recording files retained: {leftovers}")
        return elapsed, stop.stdout
    finally:
        subprocess.run([binary, "cancel", "--if-recording"], env=env, capture_output=True, timeout=10)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--boli", default="./target/release/boli")
    parser.add_argument("--models", required=True, type=Path)
    parser.add_argument("--hold", default=1.0, type=float, help="seconds available for background loading")
    args = parser.parse_args()
    rows = read_manifest(args.manifest)[::4]
    cold_times, warm_times = [], []
    with tempfile.TemporaryDirectory(prefix="boli-latency-") as directory:
        root = Path(directory)
        (root / "ffmpeg").write_text(CAPTURE)
        (root / "ffmpeg").chmod(0o700)
        # Simulate text delivery without sending typing events to the user session.
        (root / "wtype").symlink_to("/bin/true")
        for index, row in enumerate(rows):
            env = dict(
                os.environ, PATH=f"{root}{os.pathsep}{os.environ['PATH']}", XDG_RUNTIME_DIR=str(root),
                BOLI_FIXTURE=row["audio"], BOLI_TINYASR_THREADS="4", BOLI_TINYASR_BEAM="4",
                BOLI_TINYASR_MODEL=str(args.models / f"{PACKS[row['language']]}.tzf"),
                BOLI_TINYASR_VAD=str(args.models / "silero_vad.onnx"),
            )
            outcomes = {}
            for cold in (True, False) if index % 2 == 0 else (False, True):
                outcomes[cold] = trial(args.boli, root, env, row["language"], cold, args.hold)
            if outcomes[True][1] != outcomes[False][1]:
                raise RuntimeError(f"Cold and preloaded transcript differ: {row['id']}")
            cold_times.append(outcomes[True][0])
            warm_times.append(outcomes[False][0])
        subprocess.run(
            [args.boli, "start", "--backend", "tinyasr", "--language", rows[-1]["language"]],
            env=env, capture_output=True, check=True, timeout=5,
        )
        subprocess.run([args.boli, "cancel"], env=env, capture_output=True, check=True, timeout=5)
        assert not list((root / "boli").glob("capture-*"))
    print(f"{len(rows)} pairs: transcripts matched; recordings and sockets were removed.")
    print(f"Median: cold {statistics.median(cold_times):.3f}s, preload {statistics.median(warm_times):.3f}s")


if __name__ == "__main__":
    main()
