import json
with open('forge/registry/manifest.json', 'r') as f:
    data = json.load(f)
with open('forge/registry/manifest.json', 'w') as f:
    json.dump(data, f, indent=2)
