#!/bin/bash
set -e

echo "=== 編譯 DocRush (release) ==="
export CARGO_TARGET_DIR=/tmp/docrush-target
cargo build --release

APP="DocRush.app"
CONTENTS="$APP/Contents"
MACOS="$CONTENTS/MacOS"
RESOURCES="$CONTENTS/Resources"

rm -rf "$APP"
mkdir -p "$MACOS" "$RESOURCES"

echo "=== 打包 $APP ==="

# 複製執行檔
cp /tmp/docrush-target/release/docrush "$RESOURCES/docrush"

# 啟動腳本
cat > "$MACOS/DocRush" << 'LAUNCHER'
#!/bin/bash
DIR="$(cd "$(dirname "$0")/../Resources" && pwd)"
PORT=3001

# 找到可用的 port
while lsof -i :"$PORT" >/dev/null 2>&1; do
    PORT=$((PORT + 1))
done

"$DIR/docrush" serve --port "$PORT" &
LAUNCHER
chmod +x "$MACOS/DocRush"

# Info.plist
cat > "$CONTENTS/Info.plist" << 'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>DocRush</string>
    <key>CFBundleDisplayName</key>
    <string>DocRush - 記帳士文件助手</string>
    <key>CFBundleIdentifier</key>
    <string>com.docrush.app</string>
    <key>CFBundleVersion</key>
    <string>0.1.0</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleExecutable</key>
    <string>DocRush</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>LSUIElement</key>
    <false/>
</dict>
</plist>
PLIST

# 生成 App icon (簡單的 SVG → PNG → icns)
# 先用 sips 生成一個簡單的圖標
python3 -c "
import struct, zlib

def create_png(size):
    # 簡單的藍色圓角矩形 icon
    pixels = []
    bg = (37, 99, 235)  # #2563eb
    white = (255, 255, 255)
    for y in range(size):
        row = []
        for x in range(size):
            # 圓角半徑
            r = size // 5
            margin = size // 8
            # 判斷是否在圓角矩形內
            in_rect = margin <= x < size - margin and margin <= y < size - margin
            # 圓角
            corners = [
                (margin + r, margin + r),
                (size - margin - r - 1, margin + r),
                (margin + r, size - margin - r - 1),
                (size - margin - r - 1, size - margin - r - 1),
            ]
            in_corner_zone = False
            in_circle = True
            for cx, cy in corners:
                if (x < margin + r or x >= size - margin - r) and (y < margin + r or y >= size - margin - r):
                    dx, dy = x - cx, y - cy
                    if dx*dx + dy*dy > r*r:
                        in_circle = False
                    in_corner_zone = True
            if in_corner_zone and not in_circle:
                row.extend([0, 0, 0, 0])  # transparent
            elif in_rect:
                # 畫 'D' 字母
                cx, cy = size // 2, size // 2
                lx = size * 3 // 10
                rx = size * 65 // 100
                ty = size * 25 // 100
                by = size * 75 // 100
                bar_w = size // 10
                is_letter = False
                # 豎線
                if lx <= x < lx + bar_w and ty <= y < by:
                    is_letter = True
                # 上橫線
                if lx <= x < rx - size//8 and ty <= y < ty + bar_w:
                    is_letter = True
                # 下橫線
                if lx <= x < rx - size//8 and by - bar_w <= y < by:
                    is_letter = True
                # 右側弧形 (近似)
                arc_cx = rx - size // 5
                arc_cy = cy
                arc_r = (by - ty) // 2
                dx = x - arc_cx
                dy = y - arc_cy
                dist = (dx*dx + dy*dy) ** 0.5
                if arc_r - bar_w < dist < arc_r and x > arc_cx:
                    is_letter = True
                if is_letter:
                    row.extend([*white, 255])
                else:
                    row.extend([*bg, 255])
            else:
                row.extend([0, 0, 0, 0])
        pixels.append(bytes([0] + row))  # filter byte

    raw = b''.join(pixels)
    def chunk(ctype, data):
        c = ctype + data
        return struct.pack('>I', len(data)) + c + struct.pack('>I', zlib.crc32(c) & 0xffffffff)

    ihdr = struct.pack('>IIBBBBB', size, size, 8, 6, 0, 0, 0)
    return (b'\\x89PNG\\r\\n\\x1a\\n' +
            chunk(b'IHDR', ihdr) +
            chunk(b'IDAT', zlib.compress(raw)) +
            chunk(b'IEND', b''))

for size in [16, 32, 128, 256, 512]:
    png = create_png(size)
    with open(f'/tmp/icon_{size}.png', 'wb') as f:
        f.write(png)
" 2>/dev/null

# 建立 iconset
ICONSET="/tmp/DocRush.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
cp /tmp/icon_16.png "$ICONSET/icon_16x16.png"
cp /tmp/icon_32.png "$ICONSET/icon_16x16@2x.png"
cp /tmp/icon_32.png "$ICONSET/icon_32x32.png"
cp /tmp/icon_128.png "$ICONSET/icon_32x32@2x.png"
cp /tmp/icon_128.png "$ICONSET/icon_128x128.png"
cp /tmp/icon_256.png "$ICONSET/icon_128x128@2x.png"
cp /tmp/icon_256.png "$ICONSET/icon_256x256.png"
cp /tmp/icon_512.png "$ICONSET/icon_256x256@2x.png"
cp /tmp/icon_512.png "$ICONSET/icon_512x512.png"
cp /tmp/icon_512.png "$ICONSET/icon_512x512@2x.png"

iconutil -c icns "$ICONSET" -o "$RESOURCES/AppIcon.icns" 2>/dev/null || true

echo ""
echo "=== 完成！==="
echo ""
echo "  $APP 已打包好"
echo ""
echo "  使用方式："
echo "    1. 把 DocRush.app 拖到桌面（或應用程式資料夾）"
echo "    2. 雙擊開啟"
echo "    3. 瀏覽器自動打開，開始用"
echo ""
echo "  ⚠ 第一次開啟可能會被 macOS 阻擋"
echo "    → 右鍵選「打開」→ 再按「打開」就可以了"
echo ""

# 顯示大小
du -sh "$APP"
