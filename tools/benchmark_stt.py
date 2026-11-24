import argparse
import json
import math
import re
import statistics
import subprocess
import tempfile
import time
import unicodedata
from pathlib import Path

DEFAULT_CLI = Path(".local/whisper/ucrt64/bin/whisper-cli.exe")


def words(text: str) -> list[str]:
    return re.findall(r"[^\W_]+", unicodedata.normalize("NFC", text).casefold())


def word_errors(reference: list[str], hypothesis: list[str]) -> int:
    previous = list(range(len(hypothesis) + 1))
    for row, expected in enumerate(reference, 1):
        current = [row]
        for column, actual in enumerate(hypothesis, 1):
            current.append(min(
                previous[column] + 1,
                current[column - 1] + 1,
                previous[column - 1] + (expected != actual),
            ))
        previous = current
    return previous[-1]


def transcribe(args: argparse.Namespace, audio: Path, output: Path) -> tuple[str, float, float]:
    command = [
        str(args.cli.resolve()), "-m", str(args.model), "-f", str(audio),
        "-l", args.language, "-t", str(args.threads), "-oj", "-of", str(output),
    ]
    if args.backend == "cpu":
        command.append("--no-gpu")
    started = time.perf_counter()
    result = subprocess.run(command, check=False, capture_output=True, encoding="utf-8", errors="replace", timeout=120)
    elapsed_ms = (time.perf_counter() - started) * 1000
    if result.returncode:
        last_lines = "\n".join(result.stderr.splitlines()[-6:])
        raise ValueError(f"whisper-cli exited with {result.returncode}\n{last_lines}")
    if args.backend == "vulkan" and not re.search(r"using Vulkan\d* backend", result.stderr):
        raise ValueError("whisper-cli did not confirm a Vulkan backend.")
    timing = re.search(r"load time\s*=\s*([\d.]+) ms", result.stderr)
    if timing is None:
        raise ValueError("whisper-cli did not report model load time.")
    transcription = json.loads(output.with_suffix(".json").read_text(encoding="utf-8"))
    text = " ".join(segment["text"].strip() for segment in transcription["transcription"])
    return text, round(elapsed_ms, 2), float(timing[1])


def main() -> None:
    parser = argparse.ArgumentParser(description="Local whisper.cpp benchmark for a WAV corpus.")
    parser.add_argument("--samples", type=Path, default=Path(".local/samples"))
    parser.add_argument("--cli", type=Path, default=DEFAULT_CLI)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--backend", choices=("cpu", "vulkan"), required=True)
    parser.add_argument("--language", default="vi")
    parser.add_argument("--threads", type=int, default=6)
    args = parser.parse_args()
    for file in (args.cli, args.model):
        if not file.is_file():
            parser.error(f"File does not exist: {file}")
    if args.threads < 1:
        parser.error("--threads must be positive.")
    samples = sorted(path for path in args.samples.glob("*") if path.is_dir() and path.name.isdecimal())
    if not samples:
        parser.error(f"No recorded samples in {args.samples}. Run tools/record_samples.py first.")

    reports = Path(".local/reports")
    reports.mkdir(parents=True, exist_ok=True)
    output = reports / f"{args.samples.resolve().name}-{args.backend}-{args.model.stem}.json"
    rows = []
    with tempfile.TemporaryDirectory(dir=reports) as temporary:
        work = Path(temporary)
        for sample in samples:
            try:
                audio = sample / "audio.wav"
                if not audio.is_file():
                    raise ValueError("Missing audio.wav.")
                reference = (sample / "reference.txt").read_text(encoding="utf-8").strip()
                expected = words(reference)
                if not expected:
                    raise ValueError("Empty reference transcript.")
                text, elapsed_ms, load_ms = transcribe(args, audio, work / sample.name)
            except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
                parser.exit(1, f"{sample}: {error}\n")
            errors = word_errors(expected, words(text))
            rows.append({
                "sample": sample.name, "reference": reference, "hypothesis": text,
                "edits": errors, "reference_words": len(expected),
                "elapsed_ms": elapsed_ms, "model_load_ms": load_ms,
            })
            print(f"[{len(rows)}/{len(samples)}] {sample.name}: {elapsed_ms:.0f} ms, {errors} edits", flush=True)

        durations = sorted(row["elapsed_ms"] for row in rows)
        summary = {
            "corpus": str(args.samples.resolve()), "model": args.model.name,
            "backend": args.backend, "language": args.language, "threads": args.threads,
            "clips": len(rows), "wer": sum(row["edits"] for row in rows) / sum(row["reference_words"] for row in rows),
            "cold_start_p50_ms": round(statistics.median(durations), 2),
            "cold_start_p90_ms": durations[math.ceil(len(durations) * 0.9) - 1],
            "model_load_p50_ms": round(statistics.median(row["model_load_ms"] for row in rows), 2),
        }
        pending = work / "report.json"
        pending.write_text(json.dumps({"summary": summary, "clips": rows}, ensure_ascii=False, indent=2), encoding="utf-8")
        pending.replace(output)

    print(f"WER {summary['wer']:.1%} | cold p50 {summary['cold_start_p50_ms']:.0f} ms | "
          f"cold p90 {summary['cold_start_p90_ms']:.0f} ms\n{output}")


if __name__ == "__main__":
    main()
