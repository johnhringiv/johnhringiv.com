"""What the site uses, as reported by the server itself (`site --manifest`): the icons,
responsive images (with width presets), Open Graph images and pages that rendering
actually touches, plus the image size constants. The build scripts read this instead of
scanning templates or a database, so they can't drift from the server.

The binary comes from SITE_BIN (the Docker build sets it) or `cargo run` in server/.
"""

import json
import os
import subprocess
import sys
from functools import cache
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


@cache
def load():
    site_bin = os.environ.get("SITE_BIN")
    cmd = [site_bin] if site_bin else ["cargo", "run", "-q", "--manifest-path", str(ROOT / "server/Cargo.toml"), "--"]
    env = {**os.environ, "SITE_ROOT": str(ROOT / "www")}
    result = subprocess.run([*cmd, "--manifest"], check=False, capture_output=True, text=True, env=env)
    if result.returncode != 0:
        sys.exit(f"ERROR: `site --manifest` failed:\n{result.stderr}")
    return json.loads(result.stdout)
