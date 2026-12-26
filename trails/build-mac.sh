#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=12.0
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo test --locked --release
cargo build --locked --release
app="$PWD/dist/Tidal.app"
bin="$app/Contents/MacOS"
libs="$app/Contents/Frameworks"
res="$app/Contents/Resources"
mkdir -p "$bin" "$libs" "$res"
cp "$CARGO_TARGET_DIR/release/tidal-unified" "$bin/Tidal"
cp /opt/homebrew/opt/mpfr/lib/libmpfr.6.dylib /opt/homebrew/opt/gmp/lib/libgmp.10.dylib "$libs/"
cp assets/{OFL.txt,COPYING,COPYING.LESSER} "$res/"
chmod u+w "$libs/"*.dylib
for lib in libmpfr.6.dylib libgmp.10.dylib; do
  install_name_tool -id "@rpath/$lib" "$libs/$lib"
done
relink(){
  local old
  old=$(otool -L "$1" | awk -v name="/$2" 'index($1,name){print $1; exit}')
  if [ -n "$old" ]; then install_name_tool -change "$old" "@executable_path/../Frameworks/$2" "$1"; fi
}
relink "$bin/Tidal" libmpfr.6.dylib
relink "$bin/Tidal" libgmp.10.dylib
relink "$libs/libmpfr.6.dylib" libgmp.10.dylib
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>潮汐</string>
<key>CFBundleDisplayName</key><string>潮汐 · 高精度三模式版</string>
<key>CFBundleIdentifier</key><string>local.tidal.gravity.trails</string>
<key>CFBundleExecutable</key><string>Tidal</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>12.0</string>
</dict></plist>
PLIST
for f in "$libs/"*.dylib "$bin/Tidal" "$app"; do codesign --force --sign - "$f"; done
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent --norsrc "$app" dist/Tidal-arm64.zip
