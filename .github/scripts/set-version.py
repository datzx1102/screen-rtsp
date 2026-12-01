"""Set the root package version without resolving or upgrading dependencies."""
import re
import sys
from pathlib import Path

match = re.fullmatch(r"v?((?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))", sys.argv[1])
if not match:
    sys.exit("Enter a version in X.Y.Z format, for example 0.3.1.")
version = match[1]
updates = {}
for file, section in (("Cargo.toml", "[package]"), ("Cargo.lock", "[[package]]")):
    path = Path(file)
    contents = path.read_text()
    prefix = section + '\nname = "screen-rtsp"\nversion = "'
    pattern = re.escape(prefix) + r'[^"]+(?=")'
    if len(re.findall(pattern, contents)) != 1:
        sys.exit(f"Could not identify the screen-rtsp version in {file}")
    updates[path] = re.sub(pattern, prefix + version, contents)
for path, contents in updates.items():
    path.write_text(contents)
print(f"v{version}")
