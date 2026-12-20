#!/usr/bin/env python3
import argparse
import json
import os
import subprocess
import sys


def write_summary(summary_path: str, total: int, caught: int, missed: int) -> None:
    os.makedirs(os.path.dirname(summary_path), exist_ok=True)
    summary_data = {
        "total_mutants": total,
        "caught": caught,
        "missed": missed,
    }
    with open(summary_path, "w") as f:
        json.dump(summary_data, f, indent=2)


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
    args = parser.parse_args()

    os.makedirs("target", exist_ok=True)
    summary_path = "target/mutants.out/mutation_summary.json"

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
