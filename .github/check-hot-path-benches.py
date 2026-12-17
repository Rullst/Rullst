#!/usr/bin/env python3
"""Gate the 13.1 hot-path benchmarks with ratios measured in one job.

Reads the Criterion `--output-format bencher` output of the `rullst-core`
benches `waf_bench` and `security_baseline_bench` (`test <id> ... bench: <n>
ns/iter (+/- <sd>)`, the median of the samples) and divides each figure that
.github/hot-path-benches/budget.toml lists by its denominator, a benchmark of
the same run: the same request without the layer, the 13.0 rules, or a
`reference/*` workload that does not call Rullst. Absolute times vary between
shared hosted runners; these ratios vary much less.

The ratios still depend on the runner's CPU model (a ratio to a `reference/*`
workload differed up to 1.69 times between the hosted models calibrated), so an
entry sets its upper limit per model in a `cpu` table, keyed by the
`model name` of /proc/cpuinfo. On a model the table does not list, the
entry's `max` applies if it has one; an entry without `max` (the ratios to a
`reference/*` workload) is then reported, not enforced. An optional `min`
applies on every model: it catches a benchmark that stopped doing its work
(for example 13.1 rules that no longer cost more than the 13.0 ones). An
entry with `report_only = true` is always reported, never enforced: its
ratio varied too much on one CPU model for a limit (see the budget).

Blocking: a ratio above its upper limit or below its `min`; a benchmark the
budget names that the output lacks (it no longer runs, or was renamed). The
job summary lists every ratio, the limit applied and where it came from, and
the runner's CPU model.

Usage: check-hot-path-benches.py BENCH_OUTPUT... [--json NAME] [--report-only]

The bencher outputs and the JSON report are files of the current directory,
named without a directory.
"""

from __future__ import annotations

import argparse
import json
import math
import os
from pathlib import Path
import re
import sys
import tomllib

HERE = Path(__file__).resolve().parent
BUDGET = HERE / "hot-path-benches" / "budget.toml"
UNKNOWN_CPU = "unknown CPU"
# Margin of a suggested limit over the measured ratio (--report-only).
MARGIN = 1.10

LINE = re.compile(r"^test (?P<id>\S+) \.\.\. bench:\s+(?P<value>[\d,]+) ns/iter")


def parse(text: str) -> dict[str, float]:
    """Benchmark ID to nanoseconds per iteration; a repeated ID keeps its last figure."""
    figures = {}
    for line in text.splitlines():
        match = LINE.match(line.strip())
        if match:
            figures[match["id"]] = float(match["value"].replace(",", ""))
    return figures


def limits(budget: dict) -> list[dict]:
    """The `[[ratio]]` entries of the budget, each checked for its keys."""
    entries = budget.get("ratio", [])
    if not entries:
        raise ValueError("the budget lists no [[ratio]]")
    for entry in entries:
        missing = {"numerator", "denominator"} - entry.keys()
        if missing:
            raise ValueError(f"a [[ratio]] lacks {', '.join(sorted(missing))}: {entry}")
        per_cpu = entry.get("cpu", {})
        if not isinstance(per_cpu, dict):
            raise ValueError(f"cpu must be a table of CPU models: {entry}")
        if entry.get("report_only", False) is not False:
            if entry["report_only"] is not True or {"cpu", "max", "min"} & entry.keys():
                raise ValueError(f"report_only = true takes no limit: {entry}")
            continue
        if not per_cpu and "max" not in entry:
            raise ValueError(f"a [[ratio]] needs a cpu table, a max or report_only: {entry}")
        bounds = [*per_cpu.values(), *(entry[key] for key in ("max", "min") if key in entry)]
        if not all(isinstance(value, (int, float)) and value > 0 for value in bounds):
            raise ValueError(f"every limit must be a positive number: {entry}")
    return entries


def limit(entry: dict, cpu: str) -> tuple[float | None, str]:
    """The entry's upper limit for a runner whose CPU model is `cpu`, and its
    source; `None` when the ratio is only reported on that model."""
    if entry.get("report_only"):
        return None, "report only: too noisy for a limit"
    per_cpu = entry.get("cpu", {})
    if cpu in per_cpu:
        return per_cpu[cpu], "CPU model"
    if "max" in entry:
        return entry["max"], "any model"
    return None, "report only: CPU model not calibrated"


def in_current_directory(name: str) -> Path:
    """The file `name` of the current directory; a directory part is dropped."""
    return Path.cwd() / os.path.basename(name)


def label(entry: dict) -> str:
    return f"{entry['numerator']} / {entry['denominator']}"


def suggested(ratio: float) -> float:
    """The measured ratio plus the margin, rounded up to three significant digits."""
    raw = ratio * MARGIN
    digits = 2 - math.floor(math.log10(raw))
    # round() first, so that 90 x 1.1 = 99.00000000000001 suggests 99.
    return math.ceil(round(raw * 10 ** digits, 6)) / 10 ** digits


def verdict(figures: dict[str, float], entries: list[dict], cpu: str = UNKNOWN_CPU,
            report_only: bool = False) -> tuple[list[dict], list[str]]:
    """Each entry's measured ratio on `cpu`, and the problems that fail the job."""
    rows, problems = [], []
    for entry in entries:
        maximum, source = limit(entry, cpu)
        minimum = entry.get("min")
        numerator = figures.get(entry["numerator"])
        denominator = figures.get(entry["denominator"])
        absent = [name for name, value in ((entry["numerator"], numerator),
                                           (entry["denominator"], denominator)) if value is None]
        if absent or not denominator:
            reason = f"missing {', '.join(absent)}" if absent else "denominator is 0 ns"
            problems.append(f"{label(entry)}: {reason}")
            rows.append({"ratio": label(entry), "value": None, "max": maximum, "min": minimum,
                         "source": source, "ok": False})
            continue
        value = numerator / denominator
        over = maximum is not None and value > maximum
        under = minimum is not None and value < minimum
        if over and not report_only:
            problems.append(f"{label(entry)} = {value:.3f}, above its limit {maximum:g} on {cpu}")
        if under and not report_only:
            problems.append(f"{label(entry)} = {value:.3f}, below its minimum {minimum:g}")
        rows.append({"ratio": label(entry), "value": value, "max": maximum, "min": minimum,
                     "source": source, "ok": report_only or not (over or under),
                     "suggested": suggested(value)})
    return rows, problems


def cpu_model(cpuinfo: str) -> str:
    for line in cpuinfo.splitlines():
        key, _, value = line.partition(":")
        if key.strip() == "model name" and value.strip():
            return value.strip()
    return UNKNOWN_CPU


def summary(rows: list[dict], problems: list[str], cpu: str, report_only: bool) -> str:
    lines = ["### 13.1 hot-path benchmark ratios", "",
             f"Runner CPU: {cpu} ({os.cpu_count()} logical CPUs). Each ratio divides two "
             "medians of this run. The limit is the one the budget sets for this CPU model, "
             "else its `max` for any model; a ratio without either is reported only.", "",
             "| Ratio | Measured | Limit | Limit from | Suggested limit | |",
             "|---|---:|---:|---|---:|---|"]
    for row in rows:
        value = "missing" if row["value"] is None else f"{row['value']:.3f}"
        hint = "" if row["value"] is None else f"{row['suggested']:g}"
        bound = "-" if row["max"] is None else f"{row['max']:g}"
        if row["min"] is not None:
            bound = f"{row['min']:g} to {bound}"
        mark = "ok" if row["ok"] else "**out of bounds**"
        lines.append(f"| `{row['ratio']}` | {value} | {bound} | {row['source']} | {hint} | {mark} |")
    lines.append("")
    uncalibrated = sum(1 for row in rows if row["source"].endswith("not calibrated"))
    if uncalibrated:
        lines.extend([f"{uncalibrated} ratio(s) only reported: the budget has no limit for {cpu}. "
                      "Add the model's rows from the suggested limits after calibrating it.", ""])
    if report_only:
        lines.append("Report only: no limit was enforced.")
    elif problems:
        lines.extend(["Failed:", *[f"- {problem}" for problem in problems]])
    else:
        lines.append("Every ratio is within its limit.")
    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("outputs", nargs="+", help="bencher output files in this directory")
    parser.add_argument("--json", help="write the figures and ratios to this file of this directory")
    parser.add_argument("--report-only", action="store_true", help="enforce no limit")
    args = parser.parse_args(argv)

    figures: dict[str, float] = {}
    for output in args.outputs:
        figures.update(parse(in_current_directory(output).read_text(encoding="utf-8")))
    entries = limits(tomllib.loads(BUDGET.read_text(encoding="utf-8")))
    try:
        cpu = cpu_model(Path("/proc/cpuinfo").read_text(encoding="utf-8"))
    except OSError:
        cpu = UNKNOWN_CPU
    rows, problems = verdict(figures, entries, cpu, args.report_only)
    report = summary(rows, problems, cpu, args.report_only)
    print(report)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as handle:
            handle.write(report)
    if args.json:
        in_current_directory(args.json).write_text(json.dumps({"cpu": cpu, "figures": figures, "ratios": rows},
                                        indent=2) + "\n", encoding="utf-8")
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
