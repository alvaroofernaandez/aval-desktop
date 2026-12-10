// Write a reference image of every board view to design/out/<Board>/<view>.png (git-ignored).
// Usage: node design/tools/shoot.mjs [Board …]
// Needs Chrome, Brave or Chromium (set CHROME to its binary if it is elsewhere), and the network:
// the boards load Inter and JetBrains Mono from Google Fonts.
import fs from 'node:fs';
import { spawnSync } from 'node:child_process';
import { board, boards, page, views } from './render.mjs';

const OUT = new URL('../out/', import.meta.url).pathname;
const chrome = [
  process.env.CHROME,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/Applications/Brave Browser.app/Contents/MacOS/Brave Browser',
  '/Applications/Chromium.app/Contents/MacOS/Chromium',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/usr/bin/chromium-browser'
].find((p) => p && fs.existsSync(p));
if (!chrome) throw new Error('no Chrome found: set CHROME to a Chrome, Brave or Chromium binary');

const names = process.argv.length > 2 ? process.argv.slice(2) : boards();
let n = 0;
for (const name of names) {
  fs.mkdirSync(`${OUT}${name}`, { recursive: true });
  const { width = 1280, height = 820 } = board(name).preview || {};
  for (const props of views(name)) {
    const file = `${OUT}${name}/${Object.values(props).join('-') || 'default'}`;
    fs.writeFileSync(`${file}.html`, page(name, props));
    fs.rmSync(`${file}.png`, { force: true });
    // Headless Chrome on the CI runner now and then hangs on a shot: try it up to three times.
    for (let tries = 0; tries < 3 && !fs.existsSync(`${file}.png`); tries++) {
      spawnSync(chrome, ['--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1', `--window-size=${width},${height}`,
        '--virtual-time-budget=5000', `--screenshot=${file}.png`, `file://${file}.html`], { stdio: 'ignore', timeout: 60000 });
    }
    if (!fs.existsSync(`${file}.png`)) throw new Error(`screenshot failed: ${file}.png`);
    n++;
  }
}
console.log(`${n} reference images in design/out/`);
