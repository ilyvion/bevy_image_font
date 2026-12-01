// Takes a screenshot of each web example in a headless Chromium, for the
// thumbnails of the gallery page and the README, and writes them to
// dist/thumbnails/<example>.png.
//
// Usage, after build-web.sh:
//
//     cd example_runner
//     npm install --no-save playwright
//     npx playwright install chromium
//     node screenshots.mjs
//
// Each screenshot is taken once the example's page has loaded its assets and
// then run for SCREENSHOT_DELAY_MS milliseconds (3000 by default). An example
// fails if any of its page's requests fails.
//
// The page is 1280x720. An example's `thumbnail_crop` in examples.json,
// `[x, y, width, height]`, crops its thumbnail to that part of the page.

import { createReadStream } from "node:fs";
import { mkdir, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";

import { chromium } from "playwright";

const DIST = join(import.meta.dirname, "dist");
const DELAY = Number(process.env.SCREENSHOT_DELAY_MS ?? 3000);
const WIDTH = 1280;
const HEIGHT = 720;

const CONTENT_TYPES = {
    ".css": "text/css",
    ".html": "text/html",
    ".js": "text/javascript",
    ".json": "application/json",
    ".png": "image/png",
    ".ttf": "font/ttf",
    ".wasm": "application/wasm",
};

/** Serves the files in `DIST`. */
const server = createServer(async (request, response) => {
    let path = normalize(decodeURIComponent(new URL(request.url, "http://localhost").pathname));
    if (path.endsWith("/")) {
        path += "index.html";
    }
    const file = join(DIST, path);
    try {
        if (!file.startsWith(DIST) || !(await stat(file)).isFile()) {
            throw new Error("not a file");
        }
    } catch {
        response.writeHead(404).end();
        return;
    }
    response.writeHead(200, {
        "Content-Type": CONTENT_TYPES[extname(file)] ?? "application/octet-stream",
    });
    createReadStream(file).pipe(response);
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const base = `http://127.0.0.1:${server.address().port}`;

const examples = await (await fetch(`${base}/examples.json`)).json();
await mkdir(join(DIST, "thumbnails"), { recursive: true });

// Renders WebGL in software, so no GPU is needed.
const browser = await chromium.launch({
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
});

let failures = 0;
for (const { name, thumbnail_crop } of examples) {
    const page = await browser.newPage({ viewport: { width: WIDTH, height: HEIGHT } });
    const log = [];
    page.on("console", (message) => log.push(`${message.type()}: ${message.text()}`));
    page.on("pageerror", (error) => log.push(`page error: ${error.message}`));
    const failedRequests = [];
    page.on("response", (response) => {
        if (response.status() >= 400) {
            failedRequests.push(`${response.status()} ${response.url()}`);
        }
    });
    try {
        await page.goto(`${base}/run/?example=${name}`);
        await page.waitForSelector("canvas, #status.error", { timeout: 120_000 });
        const error = await page
            .locator("#status.error")
            .textContent({ timeout: 1 })
            .catch(() => null);
        if (error !== null) {
            throw new Error(error);
        }
        await page.waitForLoadState("networkidle", { timeout: 120_000 });
        await page.waitForTimeout(DELAY);
        const [x, y, width, height] = thumbnail_crop ?? [0, 0, WIDTH, HEIGHT];
        if (x < 0 || y < 0 || x + width > WIDTH || y + height > HEIGHT) {
            throw new Error(`thumbnail_crop extends past the ${WIDTH}x${HEIGHT} page`);
        }
        await page.screenshot({
            path: join(DIST, "thumbnails", `${name}.png`),
            clip: { x, y, width, height },
        });
        if (failedRequests.length > 0) {
            throw new Error(`requests failed:\n${failedRequests.join("\n")}`);
        }
        console.log(`${name}: done`);
    } catch (error) {
        failures++;
        console.error(`${name}: ${error.message}\n${log.join("\n")}`);
    }
    await page.close();
}

await browser.close();
server.close();
if (failures > 0) {
    console.error(`${failures} of ${examples.length} screenshots failed`);
    process.exit(1);
}
