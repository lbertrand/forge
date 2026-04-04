import re
with open('forge/registry/manifest.json', 'r') as f:
    content = f.read()

# Fix the trailing comma at the end of the specifications array
content = re.sub(r',\s*\]\s*$', ']', content, flags=re.MULTILINE)

with open('forge/registry/manifest.json', 'w') as f:
    f.write(content)
