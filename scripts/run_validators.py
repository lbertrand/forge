#!/usr/bin/env python3
import os
import json
import subprocess
import sys
import argparse

def load_manifest():
    with open("forge/registry/manifest.json", "r") as f:
        return json.load(f)

def run_gate_command(command, name):
    print(f"\n--- Running Gate: {name} ---")
    print(f"Command: {command}")
    res = subprocess.run(command, shell=True)
    if res.returncode == 0:
        print(f"✅ Gate {name} passed.")
        return True
    else:
        print(f"❌ Gate {name} failed with exit code {res.returncode}.")
        return False

def verify_purity(manifest):
    print("\n--- Verifying Purity ---")
    purity_cfg = manifest.get("config", {}).get("purity", {})
    if not purity_cfg:
        print("No purity config found.")
        return True

    pure_dirs = purity_cfg.get("pure_directories", [])
    forbidden_patterns = purity_cfg.get("forbidden_patterns", [])
    extensions = purity_cfg.get("extensions", ["rs"])

    violations = 0
    for pure_dir_rel in pure_dirs:
        for root, dirs, files in os.walk(pure_dir_rel):
            for file in files:
                if any(file.endswith(f".{ext}") for ext in extensions):
                    full_path = os.path.join(root, file)
                    with open(full_path, "r", encoding="utf-8") as f:
                        content = f.read()
                    for pattern in forbidden_patterns:
                        if pattern in content:
                            print(f"❌ Purity violation: Forbidden pattern '{pattern}' in {full_path}")
                            violations += 1
    
    if violations == 0:
        print("✅ Purity verified: 0 violations.")
        return True
    else:
        print(f"❌ Purity failed with {violations} violations.")
        return False

def verify_modularity(manifest):
    print("\n--- Verifying Modularity ---")
    mod_cfg = manifest.get("config", {}).get("modularity", {})
    limit = mod_cfg.get("max_file_lines", 500)
    test_limit = mod_cfg.get("max_test_file_lines", 6000)

    violations = 0
    checked = 0
    for root, dirs, files in os.walk("crates"):
        if "target" in root.split(os.sep) or any(part.startswith(".") for part in root.split(os.sep)):
            continue
        for file in files:
            if file.endswith(".rs"):
                full_path = os.path.join(root, file)
                checked += 1
                
                is_test = "tests" in root.split(os.sep) or "property_tests" in root.split(os.sep) or \
                          file.endswith("_test.rs") or file.endswith("_tests.rs") or \
                          file in ["test.rs", "tests.rs"]
                
                effective_limit = test_limit if is_test else limit
                
                with open(full_path, "r", encoding="utf-8") as f:
                    lines = f.readlines()
                line_count = len(lines)
                
                if line_count > effective_limit:
                    print(f"❌ Modularity violation: {full_path} has {line_count} lines (Limit: {effective_limit})")
                    violations += 1

    print(f"Checked {checked} Rust files.")
    if violations == 0:
        print("✅ Modularity verified: 0 violations.")
        return True
    else:
        print(f"❌ Modularity failed with {violations} violations.")
        return False

def verify_coverage(manifest):
    print("\n--- Verifying Coverage ---")
    cov_cfg = manifest.get("config", {}).get("gates", {}).get("coverage", {})
    threshold = cov_cfg.get("threshold", 90.0)
    
    lcov_path = "target/lcov.info" if os.path.exists("target/lcov.info") else "lcov.info"
    if not os.path.exists(lcov_path):
        print("❌ lcov.info not found in target/ or root. Please run coverage first.")
        return False

    with open(lcov_path, "r") as f:
        lines = f.readlines()

    lf = 0  # Lines found
    lh = 0  # Lines hit
    for line in lines:
        if line.startswith("LF:"):
            lf += int(line.split(":")[1].strip())
        elif line.startswith("LH:"):
            lh += int(line.split(":")[1].strip())

    if lf == 0:
        print("No lines found in coverage report.")
        return False

    percentage = (lh / lf) * 100
    print(f"Lines found: {lf}")
    print(f"Lines hit: {lh}")
    print(f"Aggregate Coverage: {percentage:.2f}%")
    if percentage >= threshold:
        print(f"✅ Coverage verified (>= {threshold}%): {percentage:.2f}%")
        return True
    else:
        print(f"❌ Coverage below threshold ({threshold}%): {percentage:.2f}%")
        return False

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Forge Quality Gate Validator")
    parser.add_argument("--all", action="store_true", help="Run all quality gates (both fast and slow)")
    parser.add_argument("--style", action="store_true", help="Run style check (cargo fmt)")
    parser.add_argument("--static", "--clippy", action="store_true", dest="static_analysis", help="Run static analysis (cargo clippy)")
    parser.add_argument("--test", "--tests", action="store_true", dest="test", help="Run tests (cargo test)")
    parser.add_argument("--coverage", action="store_true", help="Regenerate coverage (cargo llvm-cov) and verify threshold")
    parser.add_argument("--risk", action="store_true", help="Run risk analysis (cargo crap)")
    parser.add_argument("--mutants", "--mutation", action="store_true", dest="mutation_testing", help="Run mutation testing")
    parser.add_argument("--kani", "--formal", action="store_true", dest="formal_verification", help="Run formal verification")
    parser.add_argument("--fail-above", action="store_true", help="When running risk analysis, force failure if any function exceeds the threshold")
    
    args = parser.parse_args()
    manifest = load_manifest()
    gates_cfg = manifest.get("config", {}).get("gates", {})
    
    results = {}
    
    # 1. Purity (Fast, Always runs)
    results["Purity"] = verify_purity(manifest)
    
    # 2. Modularity (Fast, Always runs)
    results["Modularity"] = verify_modularity(manifest)
    
    # 3. Style (Fast, Always runs by default, or if style/all is requested)
    style_cmd = gates_cfg.get("style", {}).get("command", "cargo fmt --all -- --check")
    results["Style"] = run_gate_command(style_cmd, "Style")
    
    # 4. Coverage (Fast if parsing, slow if regenerating)
    if args.coverage or args.all:
        cov_cmd = gates_cfg.get("coverage", {}).get("command")
        if cov_cmd:
            if run_gate_command(cov_cmd, "Coverage Generation"):
                results["Coverage"] = verify_coverage(manifest)
            else:
                results["Coverage"] = False
        else:
            print("❌ No coverage command found in manifest.")
            results["Coverage"] = False
    else:
        results["Coverage"] = verify_coverage(manifest)
        
    # 5. Static Analysis (Slow)
    if args.static_analysis or args.all:
        static_cmd = gates_cfg.get("static_analysis", {}).get("command")
        if static_cmd:
            results["Static Analysis"] = run_gate_command(static_cmd, "Static Analysis (Clippy)")
        else:
            print("❌ No static_analysis command found in manifest.")
            results["Static Analysis"] = False
            
    # 6. Tests (Slow)
    if args.test or args.all:
        test_cmd = gates_cfg.get("test", {}).get("command")
        if test_cmd:
            results["Tests"] = run_gate_command(test_cmd, "Tests")
        else:
            print("❌ No test command found in manifest.")
            results["Tests"] = False
            
    # 7. Risk Analysis (Slow)
    if args.risk or args.all:
        risk_cmd = gates_cfg.get("risk_analysis", {}).get("command")
        if risk_cmd:
            if args.fail_above:
                # Add --fail-above flag to cargo crap in the command
                if "cargo crap" in risk_cmd and "--fail-above" not in risk_cmd:
                    risk_cmd = risk_cmd.replace("cargo crap", "cargo crap --fail-above")
            results["Risk Analysis"] = run_gate_command(risk_cmd, "Risk Analysis")
        else:
            print("❌ No risk_analysis command found in manifest.")
            results["Risk Analysis"] = False
            
    # 8. Mutation Testing (Slow)
    if args.mutation_testing or args.all:
        mutants_cmd = gates_cfg.get("mutation_testing", {}).get("command")
        if mutants_cmd:
            results["Mutation Testing"] = run_gate_command(mutants_cmd, "Mutation Testing")
        else:
            print("❌ No mutation_testing command found in manifest.")
            results["Mutation Testing"] = False
            
    # 9. Formal Verification (Slow)
    if args.formal_verification or args.all:
        kani_cmd = gates_cfg.get("formal_verification", {}).get("command")
        if kani_cmd:
            results["Formal Verification"] = run_gate_command(kani_cmd, "Formal Verification (Kani)")
        else:
            print("❌ No formal_verification command found in manifest.")
            results["Formal Verification"] = False
            
    print("\n========================================")
    print("           VALIDATION SUMMARY")
    print("========================================")
    all_ok = True
    for gate, ok in results.items():
        status_str = "✅ PASSED" if ok else "❌ FAILED"
        print(f"{gate:<25}: {status_str}")
        if not ok:
            all_ok = False
            
    if all_ok:
        print("\n🎉 ALL COMPLETED QUALITY GATES SATISFIED! 🎉")
        sys.exit(0)
    else:
        print("\n❌ SOME QUALITY GATES FAILED!")
        sys.exit(1)
