#!/usr/bin/env python3
import argparse
import json
import os
import subprocess
import sys
from typing import Optional


def write_summary(summary_path: str, total: int, caught: int, missed: int) -> None:
    parent = os.path.dirname(summary_path)
    if parent:
        os.makedirs(parent, exist_ok=True)
    summary_data = {
        "total_mutants": total,
        "caught": caught,
        "missed": missed,
    }
    with open(summary_path, "w") as f:
        json.dump(summary_data, f, indent=2)


def aggregate_summaries(
    aggregate_dir: str,
    summary_path: str,
    min_score: Optional[float],
    expected_shards: Optional[int],
) -> int:
    summary_files = []
    for root, _, files in os.walk(aggregate_dir):
        for name in files:
            if name == "mutation_summary.json":
                summary_files.append(os.path.join(root, name))
    summary_files.sort()

    if expected_shards is not None and len(summary_files) != expected_shards:
        print(
            f"Error: Expected {expected_shards} shard summaries under {aggregate_dir}, found {len(summary_files)}",
            file=sys.stderr,
        )
        return 1

    if not summary_files:
        print(
            f"Error: No mutation_summary.json files found under {aggregate_dir}",
            file=sys.stderr,
        )
        return 1

    total = 0
    caught = 0
    missed = 0

    for path in summary_files:
        with open(path, "r") as f:
            data = json.load(f)

        shard_total = data.get("total_mutants")
        shard_caught = data.get("caught")
        shard_missed = data.get("missed")

        if (
            not isinstance(shard_total, int)
            or isinstance(shard_total, bool)
            or not isinstance(shard_caught, int)
            or isinstance(shard_caught, bool)
            or not isinstance(shard_missed, int)
            or isinstance(shard_missed, bool)
            or shard_caught + shard_missed != shard_total
        ):
            print(
                f"Error: Invalid or inconsistent shard summary in {path}: {data}",
                file=sys.stderr,
            )
            return 1

        shard_label = os.path.basename(os.path.dirname(path)) or path
        shard_score = (shard_caught / shard_total) * 100 if shard_total > 0 else 100.0
        print(
            f"Shard {shard_label}: {shard_caught}/{shard_total} caught, "
            f"{shard_missed} missed ({shard_score:.2f}%)"
        )

        total += shard_total
        caught += shard_caught
        missed += shard_missed

    write_summary(summary_path, total, caught, missed)

    print("\n--- Aggregate Mutation Testing Summary ---")
    print(f"Shards: {len(summary_files)}")
    print(f"Total Mutants: {total}")
    print(f"Caught: {caught}")
    print(f"Missed: {missed}")
    if total > 0:
        score = (caught / total) * 100
        print(f"Mutation Score: {score:.2f}%")
    else:
        score = 0.0
        print("Mutation Score: N/A (0 mutants)")

    print(f"Written summary to {summary_path}")

    if min_score is not None:
        if total == 0:
            print(
                "Error: Aggregate mutation summary has 0 total mutants",
                file=sys.stderr,
            )
            return 1
        if score < min_score:
            print(
                f"Error: Aggregate mutation score {score:.2f}% is below minimum {min_score:.2f}%",
                file=sys.stderr,
            )
            return 1

    return 0


def main():
    parser = argparse.ArgumentParser(description="Run Forge Pure Core mutation tests")
    parser.add_argument(
        "--min-score",
        type=float,
        default=None,
        help="Minimum required mutation score percentage (0-100)",
    )
    parser.add_argument(
        "--shard",
        type=str,
        default=None,
        help="Optional cargo-mutants shard (e.g. 0/4)",
    )
    parser.add_argument(
        "--in-diff",
        type=str,
        default=None,
        help="Optional git diff path to limit mutation testing to changed lines",
    )
    parser.add_argument(
        "--jobs",
        type=int,
        default=None,
        help="Number of parallel cargo build/test jobs for cargo-mutants",
    )
    parser.add_argument(
        "--aggregate-dir",
        type=str,
        default=None,
        help="Directory containing shard mutation_summary.json files to aggregate",
    )
    parser.add_argument(
        "--expected-shards",
        type=int,
        default=None,
        help="Expected number of shard summaries when aggregating",
    )
    parser.add_argument(
        "--output",
        type=str,
        default="target/mutants.out/mutation_summary.json",
        help="Output path for mutation_summary.json",
    )
    args = parser.parse_args()

    if args.aggregate_dir is not None:
        sys.exit(
            aggregate_summaries(
                args.aggregate_dir,
                args.output,
                args.min_score,
                args.expected_shards,
            )
        )

    os.makedirs("target", exist_ok=True)
    summary_path = args.output

    if args.in_diff is not None and (
        not os.path.exists(args.in_diff) or os.path.getsize(args.in_diff) == 0
    ):
        print("No Pure Core diff to mutate.")
        write_summary(summary_path, 0, 0, 0)
        print(f"Written summary to {summary_path}")
        sys.exit(0)

    cmd = [
        "cargo", "mutants",
        "--package", "forge-core",
        "--file", "**/pure/**/*.rs",
        "--exclude", "**/*tests.rs",
        "--exclude", "**/*proofs.rs",
        "--output", "target",
        "--test-workspace", "false",
    ]
    if args.shard:
        cmd.extend(["--shard", args.shard])
    if args.in_diff:
        cmd.extend(["--in-diff", args.in_diff])
    if args.jobs is not None:
        cmd.extend(["--jobs", str(args.jobs)])
    cmd.extend([
        "--",
        "pure::",
    ])

    print(f"Running command: {' '.join(cmd)}")
    proc = subprocess.run(cmd)

    outcomes_path = "target/mutants.out/outcomes.json"
    if not os.path.exists(outcomes_path):
        if proc.returncode == 0:
            print("No mutants generated for the provided scope.")
            write_summary(summary_path, 0, 0, 0)
            print(f"Written summary to {summary_path}")
            sys.exit(0)
        print(f"Error: outcomes.json not found at {outcomes_path}", file=sys.stderr)
        sys.exit(1)

    with open(outcomes_path, "r") as f:
        outcomes_data = json.load(f)

    caught = 0
    missed = 0
    total = 0

    for outcome in outcomes_data.get("outcomes", []):
        if outcome.get("scenario") == "Baseline":
            continue
        summary = outcome.get("summary", "")
        if "Caught" in summary or "Timeout" in summary:
            caught += 1
            total += 1
        elif "Missed" in summary:
            missed += 1
            total += 1

    write_summary(summary_path, total, caught, missed)

    print("\n--- Mutation Testing Summary ---")
    print(f"Total Mutants: {total}")
    print(f"Caught: {caught}")
    print(f"Missed: {missed}")
    if total > 0:
        score = (caught / total) * 100
        print(f"Mutation Score: {score:.2f}%")
    else:
        score = 100.0
        print("Mutation Score: N/A (0 mutants generated)")

    print(f"Written summary to {summary_path}")
    if args.min_score is not None and total > 0 and score < args.min_score:
        print(
            f"Error: Mutation score {score:.2f}% is below minimum {args.min_score:.2f}%",
            file=sys.stderr,
        )
        sys.exit(1)
    sys.exit(0)


if __name__ == "__main__":
    main()
