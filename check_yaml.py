import yaml
import sys

for path in sys.argv[1:]:
    try:
        with open(path, 'r') as f:
            yaml.safe_load(f)
        print(f"{path}: OK")
    except Exception as e:
        print(f"{path}: ERROR: {e}")
