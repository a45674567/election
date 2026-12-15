"""Keep writable data separate from installed read-only resources."""

import ntpath
import os
import posixpath
import sys

DATA_DIR_ENV = "FRCA_DATA_DIR"
PRODUCT_FOLDER = "FRCA Election"


def resolve_data_dir(environ, frozen, base_dir, platform=sys.platform):
    if override := environ.get(DATA_DIR_ENV):
        return override
    if not frozen:
        return os.path.join(base_dir, "data")
    if platform == "win32":
        return ntpath.join(environ.get("ProgramData") or r"C:\ProgramData", PRODUCT_FOLDER, "data")
    home = environ.get("HOME") or os.path.expanduser("~")
    if platform == "darwin":
        return posixpath.join(home, "Library", "Application Support", PRODUCT_FOLDER, "data")
    root = environ.get("XDG_DATA_HOME", "")
    if not posixpath.isabs(root):
        root = posixpath.join(home, ".local", "share")
    return posixpath.join(root, "frca-election", "data")


def resolve_bundle_dir(frozen, meipass, module_dir):
    if frozen and meipass:
        return meipass
    return module_dir
