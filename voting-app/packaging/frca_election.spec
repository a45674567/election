# Bundle the Rust desktop module with the Flask pages and report dependencies.
import runpy
import sys
import os

from PyInstaller.utils.hooks import collect_data_files

APP_DIR = os.path.abspath(os.path.join(SPECPATH, ".."))

datas = [
    (os.path.join(APP_DIR, "templates"), "templates"),
    (os.path.join(APP_DIR, "static"), "static"),
    (os.path.join(APP_DIR, "docs", "COUNCIL_PROPOSAL.md"), "docs"),
]
datas += collect_data_files("reportlab") + collect_data_files("docx")

a = Analysis(
    [os.path.join(APP_DIR, "desktop.py")],
    pathex=[APP_DIR],
    # PyO3 uses the stable Windows ABI (python3.dll).
    binaries=[(os.path.join(sys.base_prefix, "python3.dll"), ".")] if sys.platform == "win32" else [],
    datas=datas,
    hiddenimports=["app"],
    excludes=["pytest", "tkinter"],
)
pyz = PYZ(a.pure)
exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="FRCA-Election",
    console=False,
)
coll = COLLECT(exe, a.binaries, a.datas, name="FRCA-Election")

if sys.platform == "darwin":
    app = BUNDLE(
        coll,
        name="FRCA Election.app",
        bundle_identifier="com.github.a45674567.frca-election",
        version=runpy.run_path(os.path.join(APP_DIR, "version.py"))["__version__"],
        info_plist={"NSHighResolutionCapable": True,
                    "NSLocalNetworkUsageDescription": "Serve voting pages to phones on the election network."},
    )
