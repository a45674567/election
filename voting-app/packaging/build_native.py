"""Build the Rust module with the same interpreter as the web interface."""
import os
from pathlib import Path
import shutil
import subprocess
import sys

APP = Path(__file__).resolve().parents[1]
ROOT = APP.parent


def build():
    env = dict(os.environ, PYO3_PYTHON=sys.executable, PYO3_BUILD_EXTENSION_MODULE="1")
    subprocess.run(["cargo", "build", "--release", "--locked", "--lib",
                    "--target-dir", str(ROOT / "target")], env=env, cwd=ROOT, check=True)
    library = {"win32": "frca_native.dll", "darwin": "libfrca_native.dylib"}.get(
        sys.platform, "libfrca_native.so")
    extension = "frca_native.pyd" if sys.platform == "win32" else "frca_native.so"
    shutil.copy2(ROOT / "target" / "release" / library, APP / extension)


if __name__ == "__main__":
    build()
