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

/** Whether the output is colored: on a terminal or on GitHub Actions, unless `NO_COLOR` is set. */
const COLOR =
    !process.env.NO_COLOR && (process.stdout.isTTY || process.env.GITHUB_ACTIONS === "true");

/** A function that styles text with the ANSI escape code `code`, if the output is colored. */
function style(code) {
    return (text) => (COLOR ? `\x1b[${code}m${text}\x1b[0m` : text);
}
const bold = style("1");
const dim = style("2");
const green = style("32");
const red = style("31");

/** `milliseconds` as e.g. "4.2 s" or "3 min 6 s". */
function formatDuration(milliseconds) {
    const seconds = milliseconds / 1000;
    if (seconds < 60) {
        return `${seconds.toFixed(1)} s`;
    }
    return `${Math.floor(seconds / 60)} min ${Math.round(seconds % 60)} s`;
}

/** The time since `start`, a `performance.now()` time. */
function since(start) {
    return formatDuration(performance.now() - start);
}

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

console.log(
    bold(`Taking screenshots of ${examples.length} web examples`) +
        dim(` (${WIDTH}×${HEIGHT}, ${formatDuration(DELAY)} after loading)`)
);
const nameWidth = Math.max(...examples.map(({ name }) => name.length));
const started = performance.now();

let failures = 0;
for (const { name, thumbnail_crop } of examples) {
    const exampleStarted = performance.now();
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
        const status = page.locator("#status.error");
        if ((await status.count()) > 0) {
            throw new Error(await status.textContent());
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
        console.log(`  ${green("✓")} ${name.padEnd(nameWidth)}  ${dim(since(exampleStarted))}`);
    } catch (error) {
        failures++;
        console.log(`  ${red("✗")} ${bold(name.padEnd(nameWidth))}  ${dim(since(exampleStarted))}`);
        for (const line of error.message.split("\n")) {
            console.log(`      ${red(line)}`);
        }
        for (const line of log) {
            console.log(`      ${dim(line)}`);
        }
    }
    await page.close();
}

await browser.close();
server.close();
console.log();
if (failures > 0) {
    console.log(
        red(bold(`${failures} of ${examples.length} screenshots failed`)) +
            dim(` in ${since(started)}`)
    );
    process.exit(1);
}
console.log(green(bold(`${examples.length} screenshots taken`)) + dim(` in ${since(started)}`));
