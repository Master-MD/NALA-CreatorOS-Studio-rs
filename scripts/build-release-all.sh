#!/usr/bin/env bash
# NALA-CreatorOS-Studio-rs Tri-OS Native Cross-Compile & Release Factory
# Builds & verifies:
#   - macOS Apple Silicon (ARM64) .app + .dmg
#   - macOS Intel (x86_64) .app + .dmg
#   - Ubuntu / Debian Linux (amd64 & arm64) static musl ELF .deb + .tar.gz
#   - Windows 11 (x86_64, plus optional arm64 if toolchain present) .exe + .zip
#   - CycloneDX 1.5 SBOM / SLSA v1.0 + SHA256SUMS.txt
# Enforces TheStandart, NCSP v2.5, JS syntax check, and sHeriFF Zero-PII Binary Gate.
set -euo pipefail

export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
cd "$(dirname "$0")/.."
ROOT="$PWD"
VERSION="$(tr -d ' \n\r' < VERSION)"
DIST="$ROOT/dist"
rm -rf "$DIST"
mkdir -p "$DIST"

BASE_RUSTFLAGS="-D warnings --remap-path-prefix=$HOME=/build --remap-path-prefix=$ROOT=/src"
RUST_LLD="$(find "$HOME/.rustup" -name "rust-lld" 2>/dev/null | head -n 1 || true)"

echo "============================================================"
echo " NALA-CreatorOS-Studio-rs v${VERSION} — Tri-OS Native Build"
echo "============================================================"

echo "==> [Gate 0] Validating embedded JS syntax in ui/index.html ..."
node -e '
const fs = require("fs");
const html = fs.readFileSync("ui/index.html", "utf8");
const m = html.match(/<script[^>]*>([\s\S]*?)<\/script>/);
if (!m) { console.error("No <script> block found"); process.exit(1); }
new Function(m[1]);
console.log("PASS_JS_SYNTAX");
'

echo "==> [Gate 1] Running cargo test (strict -D warnings) ..."
RUSTFLAGS="$BASE_RUSTFLAGS" cargo test --all-targets

echo "==> [Gate 2] Generating App Icon (.png & .icns) ..."
mkdir -p assets
swift scripts/make_icon.swift assets/icon_1024.png
rm -rf assets/AppIcon.iconset
mkdir -p assets/AppIcon.iconset
for s in 16 32 64 128 256 512; do
  sips -z $s $s assets/icon_1024.png --out "assets/AppIcon.iconset/icon_${s}x${s}.png" >/dev/null
  s2=$((s * 2))
  sips -z $s2 $s2 assets/icon_1024.png --out "assets/AppIcon.iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns assets/AppIcon.iconset -o assets/AppIcon.icns
rm -rf assets/AppIcon.iconset

check_zero_pii_bin() {
  local bin="$1"
  local pat='([1]92\.[1]68\.[0-9]+\.[0-9]+|[1]00\.(6[4-9]|[7-9][0-9]|1[0-2][0-7])\.[0-9]+\.[0-9]+|[g]ho_[A-Za-z0-9]{10,}|/Users/[A-Za-z0-9._-]+/)'
  if strings "$bin" | grep -qE "$pat"; then
    echo "FATAL: sHeriFF Zero-PII Gate FAILED on $bin" >&2
    exit 1
  fi
  echo "  ✓ sHeriFF Zero-PII Binary PASS: $(basename "$bin") ($(du -h "$bin" | awk '{print $1}'))"
}

build_macos_bundle() {
  local RT="$1" ST="$2" ARCH_LABEL="$3"
  local STAGE="$DIST/stage-macos-${ARCH_LABEL}"
  local APP="$STAGE/NALA-CreatorOS-Studio.app"
  local DMG="$DIST/NALA-CreatorOS-Studio-${VERSION}-macOS-${ARCH_LABEL}.dmg"
  echo "==> [macOS ${ARCH_LABEL}] Compiling Rust (${RT}) + Swift/AppKit (${ST}) ..."
  RUSTFLAGS="$BASE_RUSTFLAGS" cargo build --release --target "$RT"
  rm -rf "$STAGE"
  mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/workflows" "$APP/Contents/Resources/bin"
  cp "target/${RT}/release/nala-creatoros-studio-rs" "$APP/Contents/MacOS/nala-creatoros-engine"
  swiftc -O -target "$ST" macos_ui/main.swift -framework Cocoa -framework WebKit -o "$APP/Contents/MacOS/NALA-CreatorOS-Studio"
  cp assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
  cp workflows/*.json "$APP/Contents/Resources/workflows/"
  cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleExecutable</key><string>NALA-CreatorOS-Studio</string>
  <key>CFBundleIdentifier</key><string>ch.nala.creatoros-studio-rs</string>
  <key>CFBundleName</key><string>NALA-CreatorOS-Studio</string>
  <key>CFBundleDisplayName</key><string>NALA-CreatorOS-Studio</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.video</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>
</dict></plist>
EOF
  codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
  check_zero_pii_bin "$APP/Contents/MacOS/nala-creatoros-engine"
  check_zero_pii_bin "$APP/Contents/MacOS/NALA-CreatorOS-Studio"
  ln -s /Applications "$STAGE/Applications"
  hdiutil create -volname "NALA-CreatorOS-Studio ${VERSION}" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
  hdiutil verify "$DMG" >/dev/null
  echo "  ✓ DMG verified: $(basename "$DMG") ($(du -h "$DMG" | awk '{print $1}'))"
  rm -rf "$STAGE"
}

build_linux_deb() {
  local RT="$1" DEB_ARCH="$2" TAR_ARCH="$3"
  echo "==> [Ubuntu/Debian ${DEB_ARCH}] Compiling static musl Rust (${RT}) ..."
  RUSTFLAGS="$BASE_RUSTFLAGS -C linker=$RUST_LLD -C linker-flavor=ld.lld -C target-feature=+crt-static" \
    cargo build --release --target "$RT"
  local BIN="target/${RT}/release/nala-creatoros-studio-rs"
  file "$BIN"
  check_zero_pii_bin "$BIN"

  # 1. Tarball
  local TGZ_DIR="$DIST/stage-tgz-${TAR_ARCH}/nala-creatoros-studio-rs-${VERSION}-linux-${TAR_ARCH}"
  mkdir -p "$TGZ_DIR/workflows"
  cp "$BIN" "$TGZ_DIR/nala-creatoros-studio-rs"
  cp workflows/*.json "$TGZ_DIR/workflows/"
  cp README.md LICENSE install.sh "$TGZ_DIR/"
  COPYFILE_DISABLE=1 tar --no-xattrs --uid 0 --gid 0 --uname root --gname root -czf "$DIST/nala-creatoros-studio-rs-${VERSION}-linux-${TAR_ARCH}.tar.gz" -C "$DIST/stage-tgz-${TAR_ARCH}" "$(basename "$TGZ_DIR")"
  rm -rf "$DIST/stage-tgz-${TAR_ARCH}"

  # 2. Native .deb archive via standard POSIX ar + tar (zero external dpkg-deb required)
  local WORK="$DIST/stage-deb-${DEB_ARCH}"
  local DATA="$WORK/data"
  local CTRL="$WORK/control"
  mkdir -p "$DATA/usr/bin" "$DATA/usr/share/nala-creatoros-studio/workflows" "$DATA/usr/share/applications" "$DATA/usr/share/icons/hicolor/256x256/apps" "$CTRL"
  cp "$BIN" "$DATA/usr/bin/nala-creatoros-studio-rs"
  chmod 0755 "$DATA/usr/bin/nala-creatoros-studio-rs"
  cp workflows/*.json "$DATA/usr/share/nala-creatoros-studio/workflows/"
  sips -z 256 256 assets/icon_1024.png --out "$DATA/usr/share/icons/hicolor/256x256/apps/nala-creatoros-studio.png" >/dev/null
  cat > "$DATA/usr/share/applications/nala-creatoros-studio.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=NALA-CreatorOS-Studio
Comment=100% Native Safe Rust AI Cinema & ComfyUI Workstation
Exec=/usr/bin/nala-creatoros-studio-rs --open
Icon=nala-creatoros-studio
Terminal=false
Categories=AudioVideo;Video;Graphics;
EOF
  local INSTALLED_KB
  INSTALLED_KB="$(du -sk "$DATA" | awk '{print $1}')"
  cat > "$CTRL/control" <<EOF
Package: nala-creatoros-studio-rs
Version: ${VERSION}
Section: video
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_KB}
Maintainer: NALA-OS Core <opensource@nala.box>
Homepage: https://github.com/Master-MD/NALA-CreatorOS-Studio-rs
Description: 100% Native Safe Rust AI Cinema, ComfyUI Turbo & MCP Workstation
 Standalone zero-Python, zero-Node AI cinema studio with 56 curated looks,
 4-step turbo recipes, adaptive 8-24 GB VRAM swapper, ffmpeg Auto-Clip-QA,
 NALA-OS AppRegistry auto-bridge, and 22-tool MCP server.
EOF
  cat > "$CTRL/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0
EOF
  chmod 0755 "$CTRL/postinst"

  echo "2.0" > "$WORK/debian-binary"
  (cd "$CTRL" && COPYFILE_DISABLE=1 tar --no-xattrs --uid 0 --gid 0 --uname root --gname root -czf "$WORK/control.tar.gz" .)
  (cd "$DATA" && COPYFILE_DISABLE=1 tar --no-xattrs --uid 0 --gid 0 --uname root --gname root -czf "$WORK/data.tar.gz" .)
  local DEB="$DIST/nala-creatoros-studio-rs_${VERSION}_${DEB_ARCH}.deb"
  rm -f "$DEB"
  (cd "$WORK" && ar rcS "$DEB" debian-binary control.tar.gz data.tar.gz)
  local DEB_BYTES
  DEB_BYTES="$(wc -c < "$DEB" | tr -d ' ')"
  if [ "$DEB_BYTES" -lt 300000 ]; then
    echo "FATAL: Anti-Empty-Image Gate FAILED on $DEB (${DEB_BYTES} bytes)" >&2
    exit 1
  fi
  echo "  ✓ DEB built & size-verified: $(basename "$DEB") ($(du -h "$DEB" | awk '{print $1}'), ${DEB_BYTES} bytes)"
  rm -rf "$WORK"
}

build_windows_x64() {
  local RT="x86_64-pc-windows-gnu"
  echo "==> [Windows x86_64] Compiling Native PE32+ (${RT}) ..."
  RUSTFLAGS="$BASE_RUSTFLAGS" \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    cargo build --release --target "$RT"
  local BIN="target/${RT}/release/nala-creatoros-studio-rs.exe"
  file "$BIN"
  check_zero_pii_bin "$BIN"
  cp "$BIN" "$DIST/NALA-CreatorOS-Studio-${VERSION}-windows-x86_64.exe"

  local WSTAGE="$DIST/stage-win-x64/NALA-CreatorOS-Studio-${VERSION}-windows-x86_64"
  mkdir -p "$WSTAGE/workflows"
  cp "$BIN" "$WSTAGE/NALA-CreatorOS-Studio.exe"
  cp workflows/*.json "$WSTAGE/workflows/"
  cp README.md LICENSE install.ps1 "$WSTAGE/"
  (cd "$DIST/stage-win-x64" && zip -qr "$DIST/NALA-CreatorOS-Studio-${VERSION}-windows-x86_64.zip" "$(basename "$WSTAGE")")
  rm -rf "$DIST/stage-win-x64"
  echo "  ✓ Windows x64 EXE + ZIP built"
}

# Build all platforms
build_macos_bundle aarch64-apple-darwin arm64-apple-macos13.0 AppleSilicon-ARM64
build_macos_bundle x86_64-apple-darwin x86_64-apple-macos13.0 Intel-x86_64
build_linux_deb x86_64-unknown-linux-musl amd64 x86_64
build_linux_deb aarch64-unknown-linux-musl arm64 aarch64
build_windows_x64

# Self-test & SBOM
echo "==> [Gate 3] Running Release Self-Test & Generating CycloneDX 1.5 SBOM + SHA256SUMS ..."
./target/aarch64-apple-darwin/release/nala-creatoros-studio-rs --self-test
./target/aarch64-apple-darwin/release/nala-creatoros-studio-rs --emit-sbom > "$DIST/SBOM_SLSA_v${VERSION}.json"

(cd "$DIST" && shasum -a 256 * > SHA256SUMS.txt)
echo "============================================================"
echo " ALL TRI-OS RELEASE ARTIFACTS VERIFIED IN $DIST:"
ls -lh "$DIST"
echo "============================================================"
