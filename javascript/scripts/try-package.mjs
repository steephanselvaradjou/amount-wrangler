/**
 * Pack the package as npm would publish it, install that file into projects of their own, and use
 * it there in every way that is promised: Node.js with import and require, strict TypeScript, Vite,
 * webpack, and a browser (Chrome or Edge, found by itself or named in CHROME).
 *
 *     node scripts/try-package.mjs              # packs it first
 *     node scripts/try-package.mjs packed.tgz   # tries this file
 */

import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(dirname(fileURLToPath(import.meta.url)));
const place = mkdtempSync(join(tmpdir(), "amount-wrangler-"));
const windows = process.platform === "win32";
const npm = (args, cwd) => execFileSync("npm", args, { cwd, shell: windows, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
const node = (args, cwd) => execFileSync(process.execPath, args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
const EXPECTED = "391035000000 US$391.035 billion MismatchError";
const USE = `
const a = parseAmount("391,035", { scale: "(US$ in millions)" });
let error = "";
try { a.add(parseAmount("€5")); } catch (e) { error = (e as Error).name; }
const answer = [a.value, String(a), error].join(" ");
`;
const PLAIN = USE.replace("(e as Error)", "e");
const failed = [];

function check(name, run) {
  try {
    const given = run();
    if (given.trim() !== EXPECTED) throw new Error(`it gave ${JSON.stringify(given)}`);
    console.log(`ok   ${name}`);
  } catch (e) {
    failed.push(name);
    console.log(`FAIL ${name}: ${e.message}`);
  }
}

try {
  let given = here;
  if (process.argv[2]) {
    given = `./${basename(process.argv[2])}`;
    copyFileSync(resolve(process.argv[2]), join(place, given));
  }
  // Packing a file that is packed already gives the same file, and the list of what is in it.
  const [{ filename, files, size }] = JSON.parse(npm(["pack", given === here ? "." : given, "--json", ...(given === here ? ["--pack-destination", windows ? `"${place}"` : place] : ["--dry-run"])], given === here ? here : place));
  console.log(`${filename}: ${(size / 1024).toFixed(0)} KB, ${files.length} files`);
  const names = files.map((f) => f.path);
  for (const needed of ["README.md", "LICENSE", "THIRD-PARTY-LICENSES.txt", "dist/amount-wrangler.wasm", "dist/index.d.cts", "dist/slim.d.cts"]) {
    if (!names.includes(needed)) failed.push(`${needed} is not in the package`);
  }

  const project = join(place, "project");
  mkdirSync(join(project, "src"), { recursive: true });
  writeFileSync(join(project, "package.json"), '{ "name": "try", "private": true, "type": "module" }');
  npm(["install", "--no-fund", "--no-audit", "--loglevel=error", `../${filename}`, "typescript@5", "vite@7", "webpack@5", "webpack-cli@6", "@types/node@22"], project);
  const write = (name, text) => writeFileSync(join(project, name), text);

  write("use.mjs", `import { parseAmount } from "amount-wrangler";${PLAIN}console.log(answer);`);
  check("Node.js, import", () => node(["use.mjs"], project));
  write("use.cjs", `const { parseAmount } = require("amount-wrangler");${PLAIN}console.log(answer);`);
  check("Node.js, require", () => node(["use.cjs"], project));
  write("slim.mjs", `import { readFileSync } from "node:fs"; import { createRequire } from "node:module"; import { init, parseAmount } from "amount-wrangler/slim";
await init(readFileSync(createRequire(import.meta.url).resolve("amount-wrangler/amount-wrangler.wasm")));${PLAIN}console.log(answer);`);
  check("Node.js, slim", () => node(["slim.mjs"], project));

  const typed = `import { type Amount, type Found, findAmounts, parseAmount } from "amount-wrangler";
const all: Found[] = findAmounts("€5 million"); const first: Amount | null | undefined = all[0]?.amount; void first;${USE}`;
  write("src/typed.mts", `${typed}console.log(answer);`);
  write("src/typed.cts", `${typed.replace("import {", "import {")}console.log(answer);`);
  const tsc = join(project, "node_modules/typescript/bin/tsc");
  const strict = ["--strict", "--exactOptionalPropertyTypes", "--noUncheckedIndexedAccess", "--target", "es2022", "--types", "node"];
  for (const kind of ["mts", "cts"]) {
    check(`TypeScript, ${kind === "mts" ? "import" : "CommonJS"}`, () => {
      node([tsc, ...strict, "--module", "nodenext", "--outDir", "typed", `src/typed.${kind}`], project);
      return node([`typed/typed.${kind.replace("t", "j")}`], project);
    });
  }
  check("TypeScript, as bundlers resolve", () => {
    node([tsc, ...strict, "--module", "esnext", "--moduleResolution", "bundler", "--noEmit", "src/typed.mts"], project);
    return EXPECTED;
  });

  // Each page sends its answer to the server, or what went wrong.
  const TELL = 'fetch("/answer", { method: "POST", body: answer });';
  const LISTEN = '<script>for (const kind of ["error", "unhandledrejection"]) addEventListener(kind, (e) => fetch("/answer", { method: "POST", body: `${kind}: ${e.message ?? e.reason}` }));</script>';
  write("src/page.js", `import { parseAmount } from "amount-wrangler";${PLAIN}${TELL}`);
  write("index.html", `<!doctype html><meta charset="utf-8"><body>${LISTEN}<script type="module" src="/src/page.js"></script>`);
  node([join(project, "node_modules/vite/bin/vite.js"), "build", "--logLevel", "error"], project);
  mkdirSync(join(project, "packed"));
  node([join(project, "node_modules/webpack/bin/webpack.js"), "--mode", "production", "--entry", "./src/page.js", "-o", "packed", "--no-performance"], project);
  writeFileSync(join(project, "packed/index.html"), `<!doctype html><meta charset="utf-8"><body>${LISTEN}<script src="main.js"></script>`);
  mkdirSync(join(project, "plain"));
  for (const name of readdirSync(join(project, "node_modules/amount-wrangler/dist"))) {
    writeFileSync(join(project, "plain", name), readFileSync(join(project, "node_modules/amount-wrangler/dist", name)));
  }
  const page = (script) => `<!doctype html><meta charset="utf-8"><body>${LISTEN}<script type="module">${script}</script>`;
  const show = `${PLAIN}${TELL}`;
  writeFileSync(join(project, "plain/index.html"), page(`import { parseAmount } from "./inline.js";${show}`));
  writeFileSync(join(project, "plain/slim.html"), page(`import { init, parseAmount } from "./slim.js"; await init("./amount-wrangler.wasm");${show}`));

  const browser = [
    process.env.CHROME, "/usr/bin/google-chrome", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "C:/Program Files/Google/Chrome/Application/chrome.exe", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  ].find((path) => path && existsSync(path));
  if (browser) {
    const kinds = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
    let told = () => {};
    const server = createServer((request, response) => {
      if (request.method === "POST") {
        let body = "";
        request.on("data", (d) => { body += d; }).on("end", () => { told(body); response.end(); });
        return undefined;
      }
      const path = join(project, decodeURIComponent(new URL(request.url, "http://x").pathname));
      if (!existsSync(path) || !extname(path)) return response.writeHead(404).end();
      response.writeHead(200, { "content-type": kinds[extname(path)] ?? "application/octet-stream" }).end(readFileSync(path));
    });
    await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
    const at = (path) => `http://127.0.0.1:${server.address().port}/${path}`;
    // Vite's page asks for /assets, which stands beside it.
    writeFileSync(join(project, "dist/index.html"), readFileSync(join(project, "dist/index.html"), "utf8").replaceAll('"/assets', '"./assets'));
    for (const [name, path] of [["Vite", "dist/index.html"], ["webpack", "packed/index.html"], ["no bundler", "plain/index.html"], ["slim", "plain/slim.html"]]) {
      const profile = join(place, `profile-${name.replace(" ", "-")}`);
      const args = ["--headless=new", "--disable-gpu", "--no-first-run", "--no-sandbox", `--user-data-dir=${profile}`, at(path)];
      const child = spawn(browser, args, { stdio: "ignore" });
      const shown = await new Promise((resolve) => {
        const timer = setTimeout(() => resolve("no answer in a minute"), 60_000);
        told = (body) => { clearTimeout(timer); resolve(body); };
      });
      const closed = new Promise((resolve) => child.on("close", resolve));
      child.kill();
      await closed;
      check(`browser, ${name}`, () => shown);
    }
    server.close();
  } else {
    console.log("no browser was found: name one in CHROME");
    if (process.env.CI) failed.push("a browser");
  }
} finally {
  rmSync(place, { recursive: true, force: true, maxRetries: 5 });
}
if (failed.length) {
  console.log(`failed: ${failed.join(", ")}`);
  process.exit(1);
}
