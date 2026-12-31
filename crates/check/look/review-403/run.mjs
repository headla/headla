// Renders the reference text-like controls with the browser that HEADLA_CHROMIUM names (headless, build machine only) and writes
// one picture per control, at 1440 and 390 px, to the folder above this one: make.sh runs it from shots/review-403/reference/,
// so the pictures land in shots/review-403/. A block named *-hover has the mouse over its box and a block named *-focus has its
// first box focused.
import { chromium } from 'playwright-core';
import { mkdirSync } from 'node:fs';
import { pathToFileURL, fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));
const out = fileURLToPath(new URL('../', import.meta.url));
mkdirSync(out, { recursive: true });
const exe = process.env.HEADLA_CHROMIUM;
if (!exe) throw new Error('HEADLA_CHROMIUM is not set');
// The flags the self-test hands over (its safe ones name the headless mode themselves), else Playwright's headless mode.
const args = (process.env.HEADLA_CHROMIUM_ARGS || '').split(/\s+/).filter(Boolean);
const headless = !args.some((a) => a.startsWith('--headless'));
const browser = await chromium.launch({ executablePath: exe, headless, args: ['--no-sandbox', ...args] });
// One picture of a reference control: the control and its parts with a 12 px margin, 2 device pixels per CSS pixel.
async function pictureOf(page, name, file) {
  const box = await page.evaluate((sel) => {
    const el = document.querySelector(sel);
    el.scrollIntoView({ block: 'center' });
    const rects = [el, ...el.querySelectorAll('*')].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0);
    const x = Math.min(...rects.map((r) => r.left)) + scrollX, y = Math.min(...rects.map((r) => r.top)) + scrollY;
    const right = Math.max(...rects.map((r) => r.right)) + scrollX, bottom = Math.max(...rects.map((r) => r.bottom)) + scrollY;
    return { x, y, width: right - x, height: bottom - y };
  }, `[data-ref=${name}]`);
  await page.screenshot({ path: file, fullPage: true, clip: { x: box.x - 12, y: box.y - 12, width: box.width + 24, height: box.height + 24 } });
}
try {
  for (const width of [1440, 390]) {
    const page = await browser.newPage({ viewport: { width, height: 900 }, deviceScaleFactor: 2 });
    await page.goto(pathToFileURL(here + 'index.html').href);
    await page.waitForSelector('[data-ref=root]');
    await page.evaluate(() => document.fonts.ready);
    const names = await page.evaluate(() => [...document.querySelectorAll('[data-ref]')].map((e) => e.dataset.ref).filter((n) => n !== 'root'));
    for (const r of names) {
      const box = page.locator(`[data-ref=${r}] :is(input, textarea, button):visible`).first();
      if (r.endsWith('-hover')) await box.hover();
      if (r.endsWith('-focus')) await box.focus();
      await pictureOf(page, r, `${out}mantine-${r}-${width}.png`);
      await page.mouse.move(0, 0);
      await page.evaluate(() => document.activeElement?.blur());
    }
    await page.close();
  }
  console.log('reference written to shots/review-403');
} finally {
  await browser.close();
}
