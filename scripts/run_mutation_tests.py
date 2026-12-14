#!/usr/bin/env python3
import argparse
import subprocess
import json
import os
import sys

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
    args = parser.parse_args()
    # Make sure target directory exists
    os.makedirs("target", exist_ok=True)
    
    # Run cargo mutants on all Pure Core files (crates/forge-core/src/pure/**).
    # We output to target/mutants.out to make sure we generate output files into the target folder.
    # We restrict tests to the mutated package and use the `pure::` test filter to make it extremely fast.
    # Test/proof files are excluded from mutation (mirrors the coverage gate's ignore-filename-regex
    # in forge/registry/manifest.json) since mutating test code itself is not meaningful.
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
    cmd.extend([
        "--",
        "pure::"
    ])
    
    print(f"Running command: {' '.join(cmd)}")
    
    # Run cargo mutants. It might return a non-zero exit code if some mutants survived.
    # We don't fail immediately on non-zero exit code so we can generate the summary report.
    subprocess.run(cmd)
    
    outcomes_path = "target/mutants.out/outcomes.json"
    if not os.path.exists(outcomes_path):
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
        # Robust match on "Caught" / "Timeout" vs "Missed"
        if "Caught" in summary or "Timeout" in summary:
            caught += 1
            total += 1
        elif "Missed" in summary:
            missed += 1
            total += 1
            
    summary_data = {
        "total_mutants": total,
        "caught": caught,
        "missed": missed
    }
    
    # Write to target folder
    summary_path = "target/mutants.out/mutation_summary.json"
    with open(summary_path, "w") as f:
        json.dump(summary_data, f, indent=2)
        
    print(f"\n--- Mutation Testing Summary ---")
    print(f"Total Mutants: {total}")
    print(f"Caught: {caught}")
    print(f"Missed: {missed}")
    if total > 0:
        score = (caught / total) * 100
        print(f"Mutation Score: {score:.2f}%")
    else:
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
