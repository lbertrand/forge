import json
with open('forge/registry/manifest.json', 'r') as f:
    data = json.load(f)
# Add a new specification entry to the list
s14 = {
    "id": "S0014",
    "title": "JSON Schema Governance & Patching",
    "status": "PROPOSED",
    "blueprints": [
        {
            "id": "B014",
            "title": "JSON Schema & Patching Architecture",
            "status": "PROPOSED",
            "tasks": [
                {"id": "T01", "title": "Define Canonical JSON Schemas for Registry", "status": "READY"},
                {"id": "T02", "title": "Implement Validation Middleware", "status": "PENDING"},
                {"id": "T03", "title": "Implement Atomic Partial Updates (Patching) via MCP tools", "status": "PENDING"},
                {"id": "T04", "title": "Purge TOON dependencies and legacy code", "status": "PENDING"}
            ]
        }
    ]
}
data['specifications'].append(s14)
# Add to schedule
if 'production_schedule' in data:
    data['production_schedule'].insert(0, "S0014")
else:
    data['production_schedule'] = ["S0014"]

with open('forge/registry/manifest.json', 'w') as f:
    json.dump(data, f, indent=2)
