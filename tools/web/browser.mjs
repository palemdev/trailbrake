// Drives a page in a browser of its own, for tools/web/check: with real keys and clicks, as from a person.
import {spawn} from "node:child_process";
import {mkdtempSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";

export const wait = ms => new Promise(go => setTimeout(go, ms));
const talk = async address => {
  const socket = new WebSocket(address), open = new Map(), heard = [];
  await new Promise((good, bad) => { socket.onopen = good; socket.onerror = () => bad(new Error("the browser doesn't answer")); });
  let last = 0;
  socket.onmessage = ({data}) => {
    const told = JSON.parse(data), asked = open.get(told.id);
    if (!asked) { for (const hear of heard) hear(told); return; }
    open.delete(told.id);
    told.error ? asked.bad(new Error(JSON.stringify(told))) : asked.good(told.result);
  };
  return {
    ask: (method, params = {}, more = {}) => new Promise((good, bad) => { open.set(++last, {good, bad}); socket.send(JSON.stringify({id: last, method, params, ...more})); }),
    hear: how => heard.push(how),
  };
};

const starts = async (program, options, env, told) => {
  const child = spawn(program, options, {env: {...process.env, ...env}, stdio: ["ignore", "ignore", "pipe"]});
  let said = "";
  const address = await new Promise((good, bad) => {
    child.stderr.on("data", part => { said += part; const found = told.exec(said); if (found) good(found[1]); });
    child.on("exit", () => bad(new Error(`${program} ended: ${said.slice(-500)}`)));
    setTimeout(() => bad(new Error(`${program} took over 20 s to start`)), 20000).unref();
  });
  return {child, address};
};
const ends = async (child, folder) => {
  child.kill();
  await new Promise(go => { child.on("exit", go); setTimeout(go, 3000); });
  child.kill("SIGKILL");
  rmSync(folder, {recursive: true, force: true, maxRetries: 5, retryDelay: 200});
};

// [code, key, number]
const KEYS = {KeyW: ["w", 87], KeyA: ["a", 65], KeyD: ["d", 68], KeyS: ["s", 83], Escape: ["Escape", 27], F5: ["F5", 116], Tab: ["Tab", 9], Enter: ["Enter", 13]};

export const chromium = async (program, flags = []) => {
  const folder = mkdtempSync(join(tmpdir(), "drive-chromium-"));
  const {child, address} = await starts(program, [`--user-data-dir=${folder}`, "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check",
    "--ozone-platform=wayland", "--mute-audio", "--disable-sync", "--disable-background-networking", "--window-size=1280,900", ...flags, "about:blank"], {}, /DevTools listening on (ws:\S+)/);
  const {ask, hear} = await talk(address);
  const page = (await ask("Target.getTargets")).targetInfos.find(one => one.type === "page");
  const {sessionId} = await ask("Target.attachToTarget", {targetId: page.targetId, flatten: true});
  const on = (method, params) => ask(method, params, {sessionId});
  const said = [];
  hear(({method, params}) => {
    if (method === "Runtime.consoleAPICalled") said.push(params.args.map(one => one.value ?? one.description).join(" "));
    if (method === "Runtime.exceptionThrown") said.push("error: " + (params.exceptionDetails.exception?.description ?? params.exceptionDetails.text));
    if (method === "Log.entryAdded") said.push(`${params.entry.level}: ${params.entry.text}`);
  });
  await on("Runtime.enable"); await on("Log.enable"); await on("Page.enable");
  const evaluate = async text => {
    const {result, exceptionDetails} = await on("Runtime.evaluate", {expression: text, awaitPromise: true, returnByValue: true});
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };
  return {
    said, evaluate,
    open: url => on("Page.navigate", {url}),
    key: (code, down) => on("Input.dispatchKeyEvent", {type: down ? "keyDown" : "keyUp", code, key: KEYS[code][0], windowsVirtualKeyCode: KEYS[code][1]}),
    click: async (x, y) => { for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) await on("Input.dispatchMouseEvent", {type, x, y, button: type === "mouseMoved" ? "none" : "left", clickCount: 1}); },
    picture: async to => writeFileSync(to, Buffer.from((await on("Page.captureScreenshot", {format: "png"})).data, "base64")),
    end: () => ends(child, folder),
  };
};

const FIREFOX_KEYS = {KeyW: "w", KeyA: "a", KeyD: "d", KeyS: "s", Escape: "\uE00C", F5: "\uE035", Tab: "\uE004", Enter: "\uE007"};
export const firefox = async program => {
  const folder = mkdtempSync(join(tmpdir(), "drive-firefox-"));
  writeFileSync(join(folder, "user.js"), Object.entries({"browser.shell.checkDefaultBrowser": false, "browser.aboutwelcome.enabled": false, "datareporting.policy.dataSubmissionEnabled": false,
    "toolkit.telemetry.enabled": false, "app.update.enabled": false, "app.normandy.enabled": false, "media.volume_scale": "0.0", "browser.startup.homepage_override.mstone": "ignore",
    "termsofuse.bypassNotification": true}).map(([name, value]) => `user_pref(${JSON.stringify(name)}, ${JSON.stringify(value)});\n`).join(""));
  const {child, address} = await starts(program, ["--no-remote", "--profile", folder, "--remote-debugging-port", "0", "--width", "1280", "--height", "900", "about:blank"],
    {PULSE_SERVER: "/nonexistent", PIPEWIRE_REMOTE: "none", MOZ_ENABLE_WAYLAND: "1", MOZ_CRASHREPORTER_DISABLE: "1"}, /WebDriver BiDi listening on (ws:\S+)/);
  const {ask, hear} = await talk(address + "/session");
  await ask("session.new", {capabilities: {}});
  const context = (await ask("browsingContext.getTree")).contexts[0].context;
  const said = [];
  hear(({method, params}) => { if (method === "log.entryAdded") said.push((params.level === "error" ? "error: " : "") + params.text); });
  await ask("session.subscribe", {events: ["log.entryAdded"]});
  const act = (type, id, actions, more = {}) => ask("input.performActions", {context, actions: [{type, id, actions, ...more}]});
  return {
    said,
    evaluate: async text => {
      const {result, exceptionDetails} = await ask("script.evaluate", {expression: `(async () => JSON.stringify(await (${text})))()`, target: {context}, awaitPromise: true});
      if (exceptionDetails) throw new Error(exceptionDetails.text);
      return result.value === undefined ? undefined : JSON.parse(result.value);
    },
    open: url => ask("browsingContext.navigate", {context, url, wait: "complete"}),
    key: (code, down) => act("key", "keys", [{type: down ? "keyDown" : "keyUp", value: FIREFOX_KEYS[code]}]),
    click: (x, y) => act("pointer", "mouse", [{type: "pointerMove", x: Math.round(x), y: Math.round(y)}, {type: "pointerDown", button: 0}, {type: "pointerUp", button: 0}], {parameters: {pointerType: "mouse"}}),
    picture: async to => writeFileSync(to, Buffer.from((await ask("browsingContext.captureScreenshot", {context})).data, "base64")),
    end: () => ends(child, folder),
  };
};
