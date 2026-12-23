#!/usr/bin/env bash
# Regenerates the README screenshots in docs/screenshots/ from the
# readme_shots test (a made-up machine, so they look the same everywhere).
# Needs: node with Playwright and Chromium, the JetBrains Mono and DejaVu
# fonts, Python with Pillow (for the theme gallery), and optionally
# pngquant to shrink the files.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
html="$(mktemp -d)"
trap 'rm -rf "$html"' EXIT
cd "$root"
TK_OUT="$html" cargo test -q readme_shots -- --ignored >/dev/null
node - "$html" "$root/docs/screenshots" <<'JS'
const { chromium } = require('playwright');
const fs = require('fs');
(async () => {
  const [src, dst] = process.argv.slice(2);
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: 2 });
  for (const f of fs.readdirSync(src).filter(f => f.endsWith('.html'))) {
    await page.goto('file://' + src + '/' + f);
    await page.evaluate(() => document.fonts.ready);
    const shot = f.startsWith('theme-') ? { scale: 'css' } : {};
    await page.locator('#t').screenshot({ path: dst + '/' + f.replace('.html', '.png'), ...shot });
  }
  await browser.close();
})();
JS
python3 "$root/docs/theme-gallery.py"
if command -v pngquant >/dev/null; then
  pngquant --force --skip-if-larger --ext .png --quality 80-95 docs/screenshots/*.png || true
fi
ls -la docs/screenshots
