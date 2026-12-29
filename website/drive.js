// The page on which one drives. Nothing of the game loads before somebody presses the button.
const at = id => document.getElementById(id);
const stand = at("stand"), canvas = at("canvas"), cover = at("cover"), start = at("start"), loading = at("loading"), whole = at("whole");
const tell = text => { at("told").textContent = text; };
const has = stand.dataset;

// What this browser lacks for the game, or nothing. WebAssembly.Suspending lets the game wait for the next picture.
const lacks = () => {
  if (typeof WebAssembly === "undefined" || !("Suspending" in WebAssembly)) return "This browser can't run the game: it is too old, or WebAssembly is switched off. The game runs in Chrome or Edge from 137, Firefox from 159 and Safari from 27.";
  const drawn = document.createElement("canvas").getContext("webgl2");
  if (!drawn) return "This browser draws no 3D pictures here (WebGL2). Perhaps its graphics acceleration is switched off.";
  const missing = ["EXT_clip_control", "EXT_texture_compression_bptc"].filter(name => !drawn.getExtension(name));
  drawn.getExtension("WEBGL_lose_context")?.loseContext();
  return missing.length ? `This graphics card or browser can't draw the game (${missing.join(", ")} is missing).` : "";
};

// Waits a little longer before each new try.
const tries = async work => {
  for (let i = 0; ; i++) {
    try { return await work(); } catch (error) {
      if (i === 2 || error.isGone) throw error;
      await new Promise(go => setTimeout(go, 1000 * (i + 1)));
    }
  }
};
const load = (name, bytes, came) => tries(async () => {
  const answer = await fetch(name);
  if (!answer.ok) throw Object.assign(new Error(`${name}: ${answer.status}`), {isGone: answer.status === 404});
  const all = new Uint8Array(bytes), reader = answer.body.getReader();
  let length = 0;
  for (;;) {
    const {done, value} = await reader.read();
    if (done) break;
    if (length + value.length > bytes) throw new Error(`${name} is too long`);
    all.set(value, length);
    length += value.length;
    came(length);
  }
  if (length !== bytes) throw new Error(`${name} ends early`);
  return all;
});
const run = name => tries(() => new Promise((good, bad) => {
  const script = document.createElement("script");
  script.onload = good;
  script.onerror = () => { script.remove(); bad(new Error(`${name} didn't load`)); };
  script.src = name;
  document.body.append(script);
}));

// The first line says which files there are and how long they are.
const unpack = (fs, all) => {
  const line = all.indexOf(10);
  let from = line + 1;
  for (const [path, length] of JSON.parse(new TextDecoder().decode(all.subarray(0, line)))) {
    fs.mkdirTree(path.slice(0, path.lastIndexOf("/")));
    fs.writeFile(path, all.subarray(from, from += length));
  }
};

let runs = false;
const ended = text => {
  if (!runs) return;
  runs = false;
  if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
  canvas.hidden = whole.hidden = loading.hidden = start.hidden = true;
  cover.hidden = false;
  tell(text);
};
const listen = text => {
  console.log(text);
  const lap = /^Lap of ([\d.]+) s, (valid|not valid)/.exec(text);
  if (!lap) return;
  const tenths = Math.floor(lap[1] * 10 + 1e-6);
  const time = `${Math.floor(tenths / 600)}:${String(Math.floor(tenths / 10) % 60).padStart(2, "0")}.${tenths % 10}`;
  at("news").textContent = lap[2] === "valid"
    ? `A lap of ${time}. The whole game has two more tracks, two faster cars, and somebody to race.`
    : `A lap of ${time}, but it doesn't count, since the car left the track or hit something.`;
};

let drives = false;
// What somebody sees who can't drive here.
const film = () => {
  const shown = document.createElement("video");
  Object.assign(shown, {src: "f-ghost.mp4", poster: "roadster.jpg", muted: true, loop: true, playsInline: true});
  shown.setAttribute("aria-label", "A lap behind one's own ghost");
  cover.querySelector("img").replaceWith(shown);
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) shown.play().catch(() => {});
};

const drive = async () => {
  if (drives) return;
  drives = true;
  start.hidden = true;
  loading.hidden = false;
  const came = {wasm: 0, files: 0}, wasmBytes = +has.wasmBytes, filesBytes = +has.filesBytes;
  const show = () => {
    loading.value = (came.wasm + came.files) / (wasmBytes + filesBytes);
    tell(`Loading ${(has.packed / 1e6).toFixed(1)} MB: ${Math.floor(loading.value * 100)}%`);
  };
  show();
  try {
    const [program, files] = await Promise.all([
      load(has.wasm, wasmBytes, bytes => { came.wasm = bytes; show(); }),
      load(has.files, filesBytes, bytes => { came.files = bytes; show(); }),
    ]);
    tell("Starting");
    await new Promise((good, bad) => {
      window.Module = {canvas, noInitialRun: true, print: listen, printErr: listen, onRuntimeInitialized: good,
        instantiateWasm: (needs, made) => { WebAssembly.instantiate(program, needs).then(all => made(all.instance, all.module)).catch(bad); },
        onAbort: why => { bad(new Error(why)); ended("The game stopped. Load the page again to go on."); }};
      run(has.js).catch(bad);
    });
    unpack(Module.FS, files);
  } catch (error) {
    console.error(error);
    loading.hidden = true;
    // Without the program, one may try once more. With it, only a new page starts afresh.
    const again = !window.Module && !error.isGone;
    drives = false;
    start.hidden = !again;
    start.textContent = "Try again";
    tell(error.isGone ? "There is a newer version of this page. Load it again to drive." : again ? "It couldn't be loaded. Is the internet there?" : "The game couldn't start. Load the page again to try once more.");
    return;
  }
  runs = true;
  canvas.hidden = false;
  cover.hidden = true;
  whole.hidden = !document.fullscreenEnabled;
  canvas.focus({preventScroll: true});
  const over = Module.callMain(["--demo", "--content", "/content", "--data", "/player"]);
  // The canvas is as large as the page lets it be, also when only the page changes.
  new ResizeObserver(() => dispatchEvent(new Event("resize"))).observe(canvas);
  try {
    const code = await over;
    ended(code ? "The game had to stop, perhaps because the graphics card was needed elsewhere. Load the page again to go on."
      : "That was the demo. Load the page again to drive once more.");
  } catch (error) {
    console.error(error);
    ended("The game stopped. Load the page again to go on.");
  }
};

// The browser's own keys stay the browser's: to reload, for the full screen and its tools, to leave the canvas, and all with Ctrl or Alt.
const theirs = new Set(["Tab", "F5", "F11", "F12"]);
for (const kind of ["keydown", "keypress"]) {
  addEventListener(kind, event => {
    if (theirs.has(event.code) || event.ctrlKey || event.metaKey || event.altKey) event.stopImmediatePropagation();
  }, true);
}
// The page scrolls also over the game, unless somebody is in it.
canvas.addEventListener("wheel", event => { if (document.activeElement !== canvas) event.stopImmediatePropagation(); }, true);
// The game pauses when somebody goes on elsewhere on the page, as it does when they leave the window.
canvas.addEventListener("blur", () => dispatchEvent(new Event("blur")));
canvas.addEventListener("focus", () => dispatchEvent(new Event("focus")));
canvas.addEventListener("pointerdown", () => canvas.focus({preventScroll: true}));

// The keys stay with the game.
whole.onmousedown = event => event.preventDefault();
whole.onclick = () => {
  stand.requestFullscreen({navigationUI: "hide"}).then(() => canvas.focus({preventScroll: true})).catch(() => { whole.hidden = true; });
};
// Escape leaves the full screen without the game hearing of it, so it pauses here.
document.addEventListener("fullscreenchange", () => {
  if (document.fullscreenElement || !runs) return;
  dispatchEvent(new Event("blur"));
  dispatchEvent(new Event("focus"));
});

if (matchMedia("(hover: none) and (pointer: coarse)").matches) {
  tell("This needs a computer, with a keyboard or a gamepad.");
  film();
} else {
  const why = lacks();
  start.hidden = !!why;
  if (why) film();
  tell(why || `${(has.packed / 1e6).toFixed(1)} MB, with sound.`);
}
start.onclick = drive;
