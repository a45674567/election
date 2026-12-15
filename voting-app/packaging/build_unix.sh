#!/bin/sh
# Run inside the Python environment with requirements-test.txt and PyInstaller.
set -eu
cd "$(dirname "$0")/.."
version=$(python -c 'from version import __version__; print(__version__)')
python packaging/build_native.py
python -m pytest -q
python -m PyInstaller packaging/frca_election.spec --distpath packaging/dist \
    --workpath packaging/build --noconfirm --log-level WARN
dist="$PWD/packaging/dist"
case "$(uname -s)" in
Darwin)
    app="$dist/FRCA Election.app"
    python packaging/smoke_test.py "$app/Contents/MacOS/FRCA-Election"
    codesign --verify --deep --strict "$app"
    ditto -c -k --keepParent "$app" "$dist/FRCA-Election-$version-macOS-$(uname -m).zip"
    ;;
Linux)
    python packaging/smoke_test.py "$dist/FRCA-Election/FRCA-Election"
    arch=$(dpkg --print-architecture)
    stage=$(mktemp -d "$PWD/packaging/build/deb.XXXXXX")
    mkdir -p "$stage/opt" "$stage/DEBIAN" "$stage/usr/share/applications"
    cp -a "$dist/FRCA-Election" "$stage/opt/frca-election"
    install -m 644 packaging/frca-election.desktop "$stage/usr/share/applications/"
    cat > "$stage/DEBIAN/control" <<META
Package: frca-election
Version: $version
Architecture: $arch
Maintainer: FRCA Election <a45674567@users.noreply.github.com>
Depends: libc6 (>= 2.35), libgl1, libegl1, libxkbcommon0, libx11-6, xdg-utils
Description: Offline office bearer elections with a local voting server
META
    dpkg-deb --root-owner-group --build "$stage" "$dist/frca-election_${version}_${arch}.deb"
    ;;
*) echo "Unsupported platform" >&2; exit 1 ;;
esac
