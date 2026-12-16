#!/usr/bin/env node
// Headless smoke test for the web build in dist/web-online/. Run through `make web-online-smoke`
// so the Playwright image provides the browser and the `playwright` module.
//
// Environment:
//   SMOKE_VIEWPORT   CSS viewport, WIDTHxHEIGHT (default 480x800, or 390x844 for mobile)
//   SMOKE_MOBILE=1   touch, isMobile, deviceScaleFactor 3, viewport 390x844
//   SMOKE_OUT        output directory (default .local/web-smoke[-file][-mobile])
//   SMOKE_URL        page to test instead of serving dist/web-online over http (used
//                    with file:// by `make web-offline-smoke`)
//
// Exit code 0 when no page error, no console error and no panic was seen, the
// canvas rendered and every localStorage save check passed; 1 otherwise. In
// SMOKE_URL mode no request may go outside file:/data:.

import http from "node:http";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

let chromium;
try {
    ({ chromium } = require("playwright"));
} catch (err) {
    console.error(`web-smoke: cannot load the playwright module (${err.message})`);
    console.error("web-smoke: run this through `make web-online-smoke`, which installs it in the container");
    process.exit(1);
}

const mobile = process.env.SMOKE_MOBILE === "1";
const smokeUrl = process.env.SMOKE_URL || "";
const fileMode = smokeUrl !== "";
const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const distDir = path.join(repoRoot, "dist", "web-online");
const defaultOut = `.local/web-smoke${fileMode ? "-file" : ""}${mobile ? "-mobile" : ""}`;
const outDir = path.resolve(repoRoot, process.env.SMOKE_OUT || defaultOut);

// Keys from src/save.rs (localStorage doubles as the save path on wasm).
const SAVE_KEY = "oshi-hop/save.json";
const SAVE_BAK_KEY = `${SAVE_KEY}.bak`;

function parseViewport(value, fallback) {
    if (!value) return fallback;
    const match = /^(\d+)x(\d+)$/.exec(value.trim());
    if (!match) {
        console.error(`web-smoke: invalid SMOKE_VIEWPORT "${value}", expected WIDTHxHEIGHT`);
        process.exit(1);
    }
    return { width: Number(match[1]), height: Number(match[2]) };
}

const viewport = parseViewport(process.env.SMOKE_VIEWPORT, mobile ? { width: 390, height: 844 } : { width: 480, height: 800 });

const MIME = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".mjs": "text/javascript; charset=utf-8",
    ".wasm": "application/wasm",
    ".json": "application/json",
    ".css": "text/css; charset=utf-8",
    ".png": "image/png",
    ".ico": "image/x-icon",
    ".mid": "audio/midi",
    ".wav": "audio/wav",
    ".ogg": "audio/ogg",
};

// The panic hook and miniquad report failures through both console messages and
// uncaught exceptions, so both channels are collected. "panicked" covers native
// Rust panic messages, "PanicHookInfo" the formatted hook output miniquad logs,
// "RuntimeError"/"unreachable" the wasm trap that follows.
const FATAL_PATTERNS = ["panicked", "RuntimeError", "unreachable", "PanicHookInfo"];

const reasons = [];
const reasonSet = new Set();
const logLines = [];
const repeats = new Map();
const screenshots = [];
const saveChecks = [];
let firstFrameMs = null;
let phase = "startup";
let finished = false;
let t0 = Date.now();
const elapsed = () => Math.max(0, Date.now() - t0);

// A dying wasm frame rethrows the same panic 60 times a second, so identical
// messages are logged once and counted instead of flooding the log.
function record(kind, text) {
    const oneLine = String(text).replace(/\r?\n/g, "\\n");
    const key = `${kind}\t${oneLine}`;
    if (repeats.has(key)) {
        repeats.set(key, repeats.get(key) + 1);
        return;
    }
    repeats.set(key, 1);
    const line = `[${String(elapsed()).padStart(6)}ms] ${kind}: ${oneLine}`;
    logLines.push(line);
    console.log(line);
}

function reason(text) {
    if (reasonSet.has(text)) return;
    reasonSet.add(text);
    reasons.push(text);
    record("FAIL", text);
}

function check(name, ok, detail) {
    saveChecks.push({ name, ok, detail });
    if (ok) record("save", `${name}: PASS (${detail})`);
    else reason(`save check ${name}: ${detail}`);
}

function startServer() {
    const server = http.createServer(async (req, res) => {
        let pathname;
        try {
            pathname = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
        } catch {
            res.writeHead(400).end("bad request");
            return;
        }
        if (pathname === "/favicon.ico") {
            res.writeHead(204).end();
            return;
        }
        if (pathname === "/") pathname = "/index.html";
        const file = path.resolve(distDir, `.${pathname}`);
        if (!file.startsWith(distDir + path.sep)) {
            res.writeHead(403).end("forbidden");
            return;
        }
        try {
            const body = await readFile(file);
            res.writeHead(200, {
                "Content-Type": MIME[path.extname(file)] || "application/octet-stream",
                "Content-Length": body.length,
                "Cache-Control": "no-store",
            });
            res.end(req.method === "HEAD" ? undefined : body);
        } catch {
            res.writeHead(404).end("not found");
        }
    });
    return new Promise((resolve, reject) => {
        server.once("error", reject);
        server.listen(0, "127.0.0.1", () => resolve({ server, port: server.address().port }));
    });
}

async function main() {
    await mkdir(outDir, { recursive: true });

    let url;
    let server = null;
    if (fileMode) {
        url = smokeUrl;
        record("info", `file mode: ${url} (no http server)`);
    } else {
        try {
            await readFile(path.join(distDir, "oshi-hop.wasm"));
        } catch {
            console.error(`web-smoke: ${path.join(distDir, "oshi-hop.wasm")} is missing; run \`make web-online\` first`);
            process.exit(1);
        }
        const started = await startServer();
        server = started.server;
        url = `http://127.0.0.1:${started.port}/index.html`;
        record("info", `serving ${distDir} at ${url}`);
    }
    record("info", mobile
        ? `mobile mode: viewport ${viewport.width}x${viewport.height}, dsf 3, touch`
        : `desktop mode: viewport ${viewport.width}x${viewport.height}`);

    let browser;
    try {
        browser = await chromium.launch({
            headless: true,
            args: [
                // SwiftShader is the only GL implementation available in a
                // headless container without a GPU.
                "--use-gl=angle",
                "--use-angle=swiftshader",
                "--enable-unsafe-swiftshader",
                "--mute-audio",
            ],
        });
    } catch (err) {
        console.error(`web-smoke: cannot launch Chromium: ${err.message}`);
        if (server) server.close();
        process.exit(1);
    }

    const context = await browser.newContext({
        viewport,
        ...(mobile ? { hasTouch: true, isMobile: true, deviceScaleFactor: 3 } : {}),
    });

    await context.addInitScript(() => {
        // Track AudioContexts created by the macroquad audio plugin; the plugin
        // keeps its instance in a closure, so this is the only way to observe
        // whether the autoplay policy leaves audio suspended until a gesture.
        const Native = window.AudioContext || window.webkitAudioContext;
        if (!Native) return;
        window.__smokeAudioContexts = [];
        function Tracked(...args) {
            const ctx = new Native(...args);
            window.__smokeAudioContexts.push(ctx);
            return ctx;
        }
        Tracked.prototype = Native.prototype;
        window.AudioContext = Tracked;
        if (window.webkitAudioContext) window.webkitAudioContext = Tracked;
    });

    const page = await context.newPage();
    page.setDefaultTimeout(20_000);
    page.on("dialog", (dialog) => dialog.dismiss().catch(() => {}));
    // A renderer crash, an unexpected page/context close or a browser
    // disconnect all surface later as a plain "Target page ... has been
    // closed" from whichever call happens next; the event handlers pin down
    // what actually died and when.
    page.on("crash", () => reason(`page crashed during "${phase}" at ${elapsed()} ms (renderer process died)`));
    page.on("close", () => {
        if (!finished) reason(`page closed unexpectedly during "${phase}" at ${elapsed()} ms`);
    });
    context.on("close", () => record("info", `context close event at ${elapsed()} ms`));
    browser.on("disconnected", () => record("info", `browser disconnected at ${elapsed()} ms`));

    page.on("response", (response) => {
        if (response.status() >= 400) {
            reason(`HTTP ${response.status()} for ${response.url()}`);
        }
    });
    // A file:// page may only read its own directory tree (no network), so any
    // other scheme means the offline package is not self-contained.
    if (fileMode) {
        page.on("request", (request) => {
            const requestUrl = request.url();
            if (!requestUrl.startsWith("file:") && !requestUrl.startsWith("data:")) {
                reason(`non-file request in file mode: ${requestUrl}`);
            }
        });
    }

    page.on("console", (msg) => {
        const text = msg.text();
        const location = msg.location();
        record(`console.${msg.type()}`, location.url ? `${text} (${location.url})` : text);
        if (msg.type() === "error") reason(`console error: ${text}`);
        else if (FATAL_PATTERNS.some((pattern) => text.includes(pattern))) reason(`fatal console text: ${text}`);
    });
    // index.html declares `var register_plugin;` before the bundle, so the
    // upstream quad_net TypeError is gone and any page error is ours.
    page.on("pageerror", (err) => {
        reason(`page error: ${err.message.split("\n")[0]}`);
    });

    async function snap(name) {
        const file = path.join(outDir, name);
        // The game renders at a fixed 480x800 logical size and upscales, so CSS
        // pixels carry the same detail. A device-pixel screenshot at DPR 3 takes
        // >1 s and stalls the page, which trips the game's own auto-pause
        // (frame gap > 0.5 s) and would make the play shot show the pause overlay.
        await page.screenshot({ path: file, scale: "css" });
        screenshots.push(file);
        record("step", `screenshot ${name} at ${elapsed()} ms`);
    }

    async function frameClip() {
        const box = await page.locator("#glcanvas").boundingBox();
        if (!box) throw new Error("#glcanvas has no bounding box");
        return {
            x: Math.max(0, Math.min(box.x + box.width / 2 - 32, viewport.width - 64)),
            y: Math.max(0, Math.min(box.y + box.height / 2 - 32, viewport.height - 64)),
            width: 64,
            height: 64,
        };
    }

    async function centerOfCanvas() {
        const box = await page.locator("#glcanvas").boundingBox();
        if (!box) throw new Error("#glcanvas has no bounding box");
        return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    }

    // Downsample the game area of a screenshot to a coarse color grid. The
    // browser does the scaling, so desktop (480x800) and mobile (390x844 with
    // letterbox bars) end up in the same normalized space and can be compared
    // without an image library in the container.
    const FP_COLS = 24;
    const FP_ROWS = 40;
    // The background scrolls with `cx.time`, so raw pixels differ between two
    // screenshots of the same screen. The share of pixels nearest each
    // palette color is stable across that animation and across viewports.
    const FP_PALETTE = [
        [250, 247, 240], // PAPER
        [255, 255, 255], // CARD
        [52, 211, 153], // MINT (PLAY)
        [110, 231, 183], // MINT_LIGHT
        [36, 34, 46], // INK
        [100, 116, 139], // MUTED
        [244, 114, 182], // SHARD
        [226, 236, 245], // PAPER_GRID
        [249, 198, 208], // MARGIN
        [203, 213, 225], // CARD_SHADOW
    ];
    async function fingerprint(png) {
        const box = await page.locator("#glcanvas").boundingBox();
        if (!box) throw new Error("#glcanvas has no bounding box");
        const scale = Math.min(box.width / 480, box.height / 800);
        const rect = {
            x: box.x + (box.width - 480 * scale) / 2,
            y: box.y + (box.height - 800 * scale) / 2,
            width: 480 * scale,
            height: 800 * scale,
        };
        const data = await page.evaluate(async ({ b64, rect, cols, rows }) => {
            const bin = atob(b64);
            const bytes = new Uint8Array(bin.length);
            for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
            const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
            const canvas = document.createElement("canvas");
            canvas.width = cols;
            canvas.height = rows;
            const ctx = canvas.getContext("2d");
            ctx.drawImage(bitmap, rect.x, rect.y, rect.width, rect.height, 0, 0, cols, rows);
            return Array.from(ctx.getImageData(0, 0, cols, rows).data);
        }, { b64: png.toString("base64"), rect, cols: FP_COLS, rows: FP_ROWS });
        return data;
    }

    function paletteShare(pixels) {
        const counts = new Array(FP_PALETTE.length).fill(0);
        let total = 0;
        for (let i = 0; i < pixels.length; i += 4) {
            let best = 0;
            let bestDist = Infinity;
            for (let k = 0; k < FP_PALETTE.length; k++) {
                const [r, g, b] = FP_PALETTE[k];
                const dist = (pixels[i] - r) ** 2 + (pixels[i + 1] - g) ** 2 + (pixels[i + 2] - b) ** 2;
                if (dist < bestDist) {
                    bestDist = dist;
                    best = k;
                }
            }
            counts[best]++;
            total++;
        }
        return counts.map((n) => n / total);
    }

    // Largest absolute difference between the palette shares, 0..1. Measured on
    // calibration runs: the same screen across desktop/mobile is ~0.05 (the
    // letterbox crops a little), while the title screen vs the main menu is
    // ~0.30 (the mint PLAY button), so 0.15 separates them.
    function fpDiff(a, b) {
        if (!a || !b || a.length !== b.length) return Number.NaN;
        const ha = paletteShare(a);
        const hb = paletteShare(b);
        return Math.max(...ha.map((v, i) => Math.abs(v - hb[i])));
    }

    let cdp = null;
    async function tapCenter(label) {
        const { x, y } = await centerOfCanvas();
        if (mobile) {
            cdp = cdp || (await context.newCDPSession(page));
            await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
            await page.waitForTimeout(120);
            await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
        } else {
            // The game polls mouse/touch state at 60 Hz, so a Playwright
            // `click()` or `touchscreen.tap()` can start and end between two
            // frames and be invisible to `is_mouse_button_down`/`touches()`.
            // Holding past one frame makes the gesture a real tap.
            await page.mouse.move(x, y);
            await page.mouse.down();
            await page.waitForTimeout(120);
            await page.mouse.up();
        }
        record("step", `${mobile ? "tap" : "click"} "${label}" at (${Math.round(x)}, ${Math.round(y)}) at ${elapsed()} ms`);
    }

    async function focusCanvas() {
        await page.locator("#glcanvas").focus();
    }

    async function press(key, waitMs = 350) {
        await focusCanvas();
        await page.keyboard.press(key);
        await page.waitForTimeout(waitMs);
    }

    async function readAudioStates() {
        return page.evaluate(() => (window.__smokeAudioContexts || []).map((ctx) => ctx.state)).catch(() => []);
    }

    async function bootAndWaitForFrame(label) {
        const started = Date.now();
        await page.goto(url, { waitUntil: "commit" });
        await page.locator("#glcanvas").waitFor({ state: "attached", timeout: 10_000 });
        const clip = await frameClip();
        const base = await page.screenshot({ clip, type: "png" });
        for (;;) {
            const frame = await page.screenshot({ clip, type: "png" });
            if (!frame.equals(base)) {
                const ms = Date.now() - started;
                record("info", `${label}: first rendered frame ${ms} ms after navigation`);
                return ms;
            }
            if (Date.now() - started > 30_000) {
                record("step", `${label}: no rendered frame within 30 s`);
                return null;
            }
            await page.waitForTimeout(100);
        }
    }

    async function saveState() {
        return page.evaluate(
            ([key, bakKey]) => ({ raw: localStorage.getItem(key), bak: localStorage.getItem(bakKey) }),
            [SAVE_KEY, SAVE_BAK_KEY],
        );
    }

    // Poll until `probe()` returns a truthy value or the timeout expires.
    async function waitFor(label, timeoutMs, probe) {
        const started = Date.now();
        for (;;) {
            const value = await probe();
            if (value) return value;
            if (Date.now() - started > timeoutMs) {
                record("step", `${label}: nothing within ${timeoutMs} ms`);
                return null;
            }
            await page.waitForTimeout(100);
        }
    }

    // Main menu focus layout is PLAY / 3 rows of 2 / QUIT (src/ui/main_menu.rs);
    // from PLAY, Down,Down,Down,Right lands on SETTINGS.
    async function openSettings(label) {
        for (const key of ["ArrowDown", "ArrowDown", "ArrowDown", "ArrowRight"]) await press(key);
        await press("Enter");
        record("step", `${label}: opened SETTINGS at ${elapsed()} ms`);
    }

    // The title screen leaves on any key/tap; the menu it opens keeps focus on PLAY.
    async function leaveTitle(label) {
        await press("Enter");
        record("step", `${label}: left the title screen at ${elapsed()} ms`);
    }

    try {
        phase = "first load";
        // `commit` returns before the document is parsed, so the first frame
        // sample is taken before the wasm has had a chance to draw.
        t0 = Date.now();
        await page.goto(url, { waitUntil: "commit" });
        record("step", "navigation committed");

        await page.locator("#glcanvas").waitFor({ state: "attached", timeout: 10_000 });
        record("step", "#glcanvas exists");

        const glInfo = await page.evaluate(() => {
            const canvas = document.getElementById("glcanvas");
            const gl = canvas && (canvas.getContext("webgl") || canvas.getContext("experimental-webgl"));
            if (!gl) return { webgl: false };
            const ext = gl.getExtension("WEBGL_debug_renderer_info");
            return { webgl: true, renderer: ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : "unknown" };
        }).catch((err) => ({ webgl: false, error: String(err) }));
        record("info", `webgl: ${JSON.stringify(glInfo)}`);

        // Poll the canvas for its first non-uniform frame while taking the
        // scheduled screenshots. The clip is small so each poll stays cheap.
        const schedule = [
            { at: 2_000, name: "01-load.png", done: false },
            { at: 5_000, name: "02-5s.png", done: false },
            { at: 10_000, name: "03-10s.png", done: false },
        ];
        const clip = await frameClip();
        let baseFrame = null;
        const pollLimitMs = 30_000;
        for (;;) {
            const now = elapsed();
            for (const shot of schedule) {
                if (!shot.done && now >= shot.at) {
                    shot.done = true;
                    await snap(shot.name);
                }
            }
            const polling = firstFrameMs === null && now < pollLimitMs;
            if (polling) {
                const frame = await page.screenshot({ clip, type: "png" }).catch(() => null);
                if (frame) {
                    if (baseFrame === null) baseFrame = frame;
                    else if (!frame.equals(baseFrame)) firstFrameMs = elapsed();
                }
            }
            if (firstFrameMs !== null && schedule.every((shot) => shot.done)) break;
            if (!polling && schedule.every((shot) => shot.done)) break;
            await page.waitForTimeout(100);
        }
        if (firstFrameMs !== null) {
            record("info", `first non-uniform frame at ${firstFrameMs} ms after navigation`);
        } else {
            record("step", `first frame not detected within ${pollLimitMs} ms`);
        }

        // Phase A, step 1: the first gesture unlocks the AudioContext and
        // leaves the title screen. localStorage starts empty (fresh context).
        phase = "title tap";
        const audioBefore = await readAudioStates();
        record("info", audioBefore.length
            ? `AudioContext states before first gesture: ${audioBefore.join(", ")}`
            : "AudioContext states before first gesture: no AudioContext created");
        await tapCenter("title");
        await page.waitForTimeout(1_500);
        await snap("04-title-tap.png");
        const afterTap = await fingerprint(await page.screenshot({ scale: "css" }));

        // Phase A, step 2: change MASTER volume one step right; settings writes
        // the save immediately (cx.mark_dirty + the app's per-frame flush).
        phase = "save phase A";
        await openSettings("phase A");
        await press("ArrowRight");
        const saveA = await waitFor("save phase A", 8_000, async () => {
            const state = await saveState();
            if (!state.raw) return null;
            let parsed;
            try {
                parsed = JSON.parse(state.raw);
            } catch {
                return null;
            }
            return { ...state, parsed };
        });
        check(
            "phase A (fresh)",
            Boolean(saveA && saveA.parsed && typeof saveA.parsed === "object"
                && Math.abs((saveA.parsed.master_volume ?? -1) - 0.9) < 1e-3),
            saveA
                ? `wrote ${saveA.raw.length} bytes of JSON, master_volume=${saveA.parsed.master_volume}`
                : "no save written to localStorage after a settings change",
        );
        await snap("06-save-a.png");

        // Back to the menu, then start a run and steer for a moment.
        phase = "play";
        await press("Escape", 800);
        await snap("05-menu.png");
        await press("Enter", 2_500);
        await focusCanvas();
        await page.keyboard.down("ArrowLeft");
        await page.waitForTimeout(600);
        await page.keyboard.up("ArrowLeft");
        await page.keyboard.down("ArrowRight");
        await page.waitForTimeout(600);
        await page.keyboard.up("ArrowRight");
        record("step", `held ArrowLeft/ArrowRight at ${elapsed()} ms`);
        await page.waitForTimeout(3_000);
        await snap("07-play.png");

        const audioAfter = await readAudioStates();
        record("info", audioAfter.length
            ? `AudioContext states after gestures: ${audioAfter.join(", ")}`
            : "AudioContext states after gestures: no AudioContext created");
        if (audioAfter.length && audioAfter.every((state) => state === "suspended")) {
            record("warning", "audio still suspended after the first gesture (autoplay unlock failed)");
        }

        // Phase B: modify a field the game keeps (money is shown on the menu)
        // and check a reload loads it instead of resetting to defaults, then
        // that the next save keeps it and never creates a .bak for valid data.
        phase = "save phase B";
        await page.evaluate(
            ([key]) => {
                const data = JSON.parse(localStorage.getItem(key));
                data.money = 7777;
                data.best_height_m = 4321;
                localStorage.setItem(key, JSON.stringify(data));
            },
            [SAVE_KEY],
        );
        const bootB = await bootAndWaitForFrame("phase B");
        await page.waitForTimeout(1_200);
        await leaveTitle("phase B");
        await openSettings("phase B");
        await press("ArrowRight"); // master 0.9 -> 1.0, writes the save again
        const saveB = await waitFor("save phase B", 8_000, async () => {
            const state = await saveState();
            if (!state.raw) return null;
            let parsed;
            try {
                parsed = JSON.parse(state.raw);
            } catch {
                return null;
            }
            return { ...state, parsed };
        });
        check(
            "phase B (persist)",
            Boolean(bootB && saveB && saveB.parsed.money === 7777
                && saveB.parsed.best_height_m === 4321 && saveB.bak === null),
            saveB
                ? `money=${saveB.parsed.money}, best_height_m=${saveB.parsed.best_height_m}, .bak=${saveB.bak === null ? "absent" : JSON.stringify(saveB.bak)}`
                : "no save written after the reload",
        );
        await snap("08-save-b.png");

        // Phase C: corrupt data is copied to .bak and the game boots on
        // defaults. Nothing may error on the way.
        phase = "save phase C";
        const reasonsBeforeC = reasons.length;
        await page.evaluate(([key]) => localStorage.setItem(key, "not json{"), [SAVE_KEY]);
        const bootC = await bootAndWaitForFrame("phase C");
        await page.waitForTimeout(1_000);
        const saveC = await saveState();
        check(
            "phase C (corrupt)",
            Boolean(bootC) && saveC.bak === "not json{" && reasons.length === reasonsBeforeC,
            `booted=${bootC !== null}, .bak=${JSON.stringify(saveC.bak)}, new errors=${reasons.length - reasonsBeforeC}`,
        );
        await leaveTitle("phase C");
        await snap("09-save-c.png");

        if (firstFrameMs === null) reason(`no rendered frame within ${pollLimitMs} ms`);
        // The audio plugin's own resume handler logs "fix" on the first gesture.
        if (logLines.some((line) => line.includes("console.log: fix"))) {
            record("info", "audio: first-gesture unlock handler ran");
        }

        // Mobile and desktop must land on the same screen after the title tap;
        // the touch path now divides by the DPI scale, so a mismatch would mean
        // the tap was missed or mapped to a different spot.
        phase = "after-tap comparison";
        // Fingerprints live outside SMOKE_OUT so the desktop and mobile runs,
        // which default to different output dirs, can still find each other.
        const fpDir = path.join(repoRoot, ".local");
        const fpFile = path.join(fpDir, `web-smoke-after-tap-${mobile ? "mobile" : "desktop"}.json`);
        const otherFile = path.join(fpDir, `web-smoke-after-tap-${mobile ? "desktop" : "mobile"}.json`);
        if (afterTap) {
            await mkdir(fpDir, { recursive: true });
            let otherFp = null;
            try {
                otherFp = JSON.parse(await readFile(otherFile, "utf8"));
            } catch {
                record("step", `no ${mobile ? "desktop" : "mobile"} after-tap fingerprint yet (${otherFile}); run the other mode once to enable the comparison`);
            }
            if (otherFp) {
                const diff = fpDiff(afterTap, otherFp);
                record("info", `after-tap ${mobile ? "mobile" : "desktop"} vs ${mobile ? "desktop" : "mobile"} palette-share difference: ${diff.toFixed(3)}`);
                if (!(diff < 0.15)) reason(`after-tap screen differs from the ${mobile ? "desktop" : "mobile"} run (palette-share diff ${diff.toFixed(3)})`);
            }
            await writeFile(fpFile, JSON.stringify(afterTap));
        }
    } catch (err) {
        reason(`smoke run failed during "${phase}": ${err.message.split("\n")[0]}`);
    } finally {
        finished = true;
        await context.close().catch(() => {});
        await browser.close().catch(() => {});
        if (server) await new Promise((resolve) => server.close(resolve));
    }
}

await main();

const logFile = path.join(outDir, "console.log");
const repeatCount = [...repeats.values()].reduce((sum, count) => sum + count - 1, 0);
await writeFile(logFile, [
    `mode: ${mobile ? "mobile" : "desktop"} ${viewport.width}x${viewport.height}`,
    `first frame: ${firstFrameMs === null ? "not detected" : `${firstFrameMs} ms`}`,
    `repeated messages suppressed: ${repeatCount}`,
    "",
    ...logLines,
    "",
].join("\n"));

console.log("");
console.log("== web smoke summary ==");
console.log(`mode:                 ${mobile ? "mobile" : "desktop"} ${viewport.width}x${viewport.height}`);
console.log(`page:                 ${smokeUrl || "http (dist/web-online served by the script)"}`);
console.log(`load to first frame:  ${firstFrameMs === null ? "not detected within 30 s" : `${firstFrameMs} ms`}`);
console.log(`console log:          ${logFile}`);
console.log(`screenshots:          ${screenshots.length ? screenshots.join(", ") : "none"}`);
const counts = logLines.reduce((acc, line) => {
    const kind = /^\s*\[\s*\d+ms\] ([^:]+):/.exec(line)?.[1] || "other";
    acc[kind] = (acc[kind] || 0) + 1;
    return acc;
}, {});
console.log(`console messages:     ${JSON.stringify(counts)} (${repeatCount} repeats suppressed)`);
console.log("save checks:");
for (const item of saveChecks) {
    console.log(`  ${item.ok ? "PASS" : "FAIL"}  ${item.name}: ${item.detail}`);
}
if (!saveChecks.length) console.log("  (none ran)");
console.log(`errors:               ${reasons.length}`);
console.log(`captured messages:    ${logLines.length}`);
if (reasons.length) {
    console.log(`RESULT: FAIL (${reasons.length} reason${reasons.length === 1 ? "" : "s"})`);
    for (const text of reasons) console.log(`  - ${text}`);
    process.exitCode = 1;
} else {
    console.log("RESULT: PASS");
}
