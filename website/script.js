// The film at the top: it plays without a sound, and stands still for whoever asked their system for less motion.
const film = document.getElementById("film");
const button = document.getElementById("stop");
if (film && button) {
  button.hidden = false;
  film.onplay = film.onpause = () => { button.textContent = film.paused ? "Play film" : "Pause film"; };
  button.onclick = () => film.paused ? film.play() : film.pause();
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) film.play().catch(() => {});
}

// The button names the visitor's own system, and the line beside it the others. On a phone, or without this, it says just
// "Download" beside all three. An iPad calls itself a Mac, but has a touchscreen.
const about = navigator.userAgent;
const mine = /Windows NT/.test(about) ? "Windows" : /Macintosh/.test(about) && navigator.maxTouchPoints < 2 ? "Mac"
  : /Linux/.test(about) && !/Android/.test(about) ? "Linux" : null;
for (const line of mine ? document.querySelectorAll(".systems") : []) {
  const own = [...line.children].find(system => system.lastChild.textContent === mine);
  const button = line.previousElementSibling.querySelector(".btn"), also = document.createElement("span");
  button.replaceChildren(own.querySelector(".logo"), `Download for ${mine}`);
  button.href = own.href;
  also.textContent = "Also for";
  own.remove();
  line.prepend(also);
}

// The page with the downloads, as "download.html?windows": the download starts by itself, and the page says what to do next.
// Not on a phone, which can't run the game, and not again if somebody comes back or loads the page anew.
const chosen = mine && ["windows", "mac", "linux"].find(system => location.search === `?${system}`);
const section = chosen && document.querySelector(`.systems-to-get #${chosen}`);
if (section) {
  section.classList.add("mine");
  if (performance.getEntriesByType("navigation")[0]?.type === "navigate") {
    const link = section.querySelector(".btn");
    document.getElementById("title").textContent = "Your download has started.";
    document.getElementById("told").textContent = "It has about 280 MB. Here is what to do once it is there.";
    link.textContent = "Nothing happens? Start it again";
    link.classList.add("two");
    location.href = link.href;
  }
}
// Who came from the page for ads gets its own invitation to Discord, which is how we see whether an ad works.
const invitation = document.getElementById("discord");
if (invitation && /\/start\.html$/.test(document.referrer.split("?")[0])) invitation.href = invitation.dataset.fromAds;

// Who opens a link in a new tab gets that.
const elsewhere = event => event.ctrlKey || event.metaKey || event.shiftKey;
// A picture with a film in it turns into the film.
const small = (source, label) => {
  const made = document.createElement("video");
  Object.assign(made, {src: source, muted: true, loop: true, playsInline: true, controls: true});
  made.setAttribute("aria-label", label);
  return made;
};
for (const link of document.querySelectorAll("a.film")) {
  link.onclick = event => {
    if (elsewhere(event)) return;
    event.preventDefault();
    const made = small(link.getAttribute("href"), link.querySelector("img").alt);
    link.replaceWith(made);
    made.focus();
    made.play().catch(() => {});
  };
}

// The screen beside the features plays the one that is chosen. On a narrow page it moves below that one.
const stage = document.getElementById("stage");
if (stage) {
  const home = stage.parentNode, screen = stage.querySelector("video");
  const links = [...home.querySelectorAll("li a")];
  const narrow = () => home.closest(".tb").clientWidth < 940;
  const place = () => {
    const chosen = links.find(link => link.getAttribute("aria-current"));
    if (narrow() && chosen) chosen.parentNode.append(stage); else home.prepend(stage);
  };
  let was = narrow();
  addEventListener("resize", () => { if (was !== narrow()) { was = narrow(); place(); } });
  for (const link of links) {
    link.onclick = event => {
      if (elsewhere(event)) return;
      event.preventDefault();
      for (const other of links) other.removeAttribute("aria-current");
      link.setAttribute("aria-current", "true");
      place();
      screen.removeAttribute("poster");
      screen.src = link.getAttribute("href");
      screen.setAttribute("aria-label", link.querySelector("b").textContent);
      screen.play().catch(() => {});
    };
  }
}
