// The designs behind the pages, all from the repair bench. One color, taken from the accent theme.
// Every design is painted once on a sheet of 1200 by 700 and shown with <use>, also in the small previews.
const BACKDROPS = (() => {
  const times = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join("");
  const line = (d, wide = 1.4, see = 1) => `<path d="${d}" fill="none" stroke="currentColor" style="stroke-width:calc(${wide}px * var(--wide, 1))" stroke-opacity="${see}" stroke-linecap="round" stroke-linejoin="round"/>`;
  const box = (x, y, w, h, r, wide = 1.4, see = 1) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="none" stroke="currentColor" style="stroke-width:calc(${wide}px * var(--wide, 1))" stroke-opacity="${see}"/>`;
  const ring = (x, y, r, wide = 1.4, see = 1) => `<circle cx="${x}" cy="${y}" r="${r}" fill="none" stroke="currentColor" style="stroke-width:calc(${wide}px * var(--wide, 1))" stroke-opacity="${see}"/>`;
  const dot = (x, y, r, see = 1) => `<circle cx="${x}" cy="${y}" r="${r}" fill="currentColor" fill-opacity="${see}"/>`;
  // The same "random" numbers every time
  const dice = (seed) => () => (seed = seed * 16807 % 2147483647) / 2147483647;

  // The coil of a wireless charger
  const coil = () => times(16, i => ring(1030, 550, 100 + i * 16, 1.4));

  // A chip with its traces fanning out to round pads
  const circuit = () => {
    const side = (n, reach) => times(n, i => {
      const k = i - (n - 1) / 2, y = k * 15, a = 34 + ((n - 1) / 2 - Math.abs(k)) * 15, slope = k * 26, end = a + Math.abs(slope) + reach + (i * 53 % 7) * 34;
      return line(`M-84 ${y}H${-84 - a}l${-Math.abs(slope)} ${slope}H${-84 - end}`, 2) + ring(-84 - end - 6, y + slope, 6, 2) + box(-84, y - 3, 10, 6, 1, 1.4);
    });
    const chip = (x, y, size, n, reach) => `<g transform="translate(${x} ${y}) scale(${size})">${box(-74, -74, 148, 148, 8, 2.2)}${box(-48, -48, 96, 96, 4, 1.2, .6)}${dot(-60, 60, 4)}${[0, 90, 180, 270].map(t => `<g transform="rotate(${t})">${side(n, reach)}</g>`).join("")}</g>`;
    return chip(905, 440, 1, 9, 120) + chip(250, 130, .62, 7, 90);
  };

  // The drawing of an opened phone, with its measurements
  const blueprint = () => {
    const arrow = (x1, y1, x2, y2) => {
      const t = Math.atan2(y2 - y1, x2 - x1) * 180 / Math.PI, tip = (x, y, a) => `<path transform="translate(${x} ${y}) rotate(${a})" d="M0 0l10 3.4v-6.8z" fill="currentColor"/>`;
      return line(`M${x1} ${y1}L${x2} ${y2}`, 1.1) + tip(x1, y1, t) + tip(x2, y2, t + 180);
    };
    const screw = (x, y) => ring(x, y, 5, 1.2) + line(`M${x - 2.6} ${y}h5.2M${x} ${y - 2.6}v5.2`, 1);
    return times(31, i => line(`M${i * 40} 0V700`, .8, i % 5 ? .28 : .55)) + times(18, i => line(`M0 ${i * 40}H1200`, .8, i % 5 ? .28 : .55))
      + box(690, 70, 262, 550, 38, 2.2) + box(699, 79, 244, 532, 30, 1.2)
      + box(716, 98, 92, 122, 20, 1.6) + ring(748, 132, 22, 1.6) + ring(748, 132, 11, 1.2) + ring(748, 186, 22, 1.6) + ring(748, 186, 11, 1.2) + ring(788, 158, 7, 1.2)
      + line("M824 98h92a10 10 0 0 1 10 10v232a10 10 0 0 1-10 10h-32a10 10 0 0 1-10-10V244a10 10 0 0 0-10-10h-40a10 10 0 0 1-10-10V108a10 10 0 0 1 10-10z", 1.6)
      + box(838, 116, 34, 34, 3, 1.3) + box(886, 116, 26, 26, 3, 1.3) + box(886, 160, 26, 58, 3, 1.3) + box(838, 168, 34, 48, 3, 1.3) + box(886, 240, 26, 40, 3, 1.3)
      + box(716, 246, 144, 268, 12, 1.8) + ring(788, 380, 58, 1.2) + ring(788, 380, 48, 1.2) + ring(788, 380, 38, 1.2) + line("M770 246v-12h36v12", 1.4)
      + box(716, 532, 210, 58, 10, 1.6) + box(797, 612, 48, 12, 6, 1.4) + times(5, i => line(`M${734 + i * 9} 552v18M${872 + i * 9} 552v18`, 2.4))
      + screw(712, 236) + screw(870, 362) + screw(930, 362) + screw(712, 524) + screw(930, 524)
      + arrow(690, 652, 952, 652) + line("M690 630v32M952 630v32", .9, .7) + arrow(650, 70, 650, 620) + line("M638 70h42M638 620h42", .9, .7)
      + line("M860 380h190l24-24h70", 1.1) + ring(860, 380, 4, 1.2) + line("M770 132l-60-94H590", 1.1) + ring(770, 132, 4, 1.2) + line("M926 200h120l24 24h84", 1.1) + ring(926, 200, 4, 1.2)
      + line("M88 470h34M105 453v34M300 180h34M317 163v34M430 560h34M447 543v34", 1.2, .8);
  };

  // Charging curves, one after the other
  const waves = () => times(30, i => {
    const y = (x) => 470 + i * 11 - 150 * Math.sin(x / 260 + i * .055) * Math.exp(-(((x - 760) / 520) ** 2)) - 46 * Math.sin(x / 118 - i * .11) * (.35 + x / 1500);
    return line("M" + Array.from({ length: 62 }, (_, k) => `${k * 20 - 10} ${y(k * 20 - 10).toFixed(1)}`).join("L"), 1.5, (1 - Math.abs(i - 9) / 26).toFixed(2));
  });

  // Lines of equal warmth, the way a thermal camera sees a board
  const heat = () => {
    const spots = [[930, 420, 210, 1], [640, 620, 170, .62], [1130, 130, 150, .7], [220, 190, 200, .55], [380, 520, 120, .34], [700, 170, 150, .4]], step = 14, far = 87, deep = 52;
    const warmth = (x, y) => spots.reduce((sum, [sx, sy, wide, much]) => { const dx = x - sx, dy = y - sy; return sum + much * Math.exp(-(dx * dx + dy * dy * 1.3 + dx * dy * .5) / (wide * wide)); }, .05 * Math.sin(x / 84) * Math.cos(y / 70));
    const warm = Array.from({ length: deep }, (_, r) => Array.from({ length: far }, (_, c) => warmth(c * step, r * step)));
    const spot = ([c, r]) => `${(c * step).toFixed(1)} ${(r * step).toFixed(1)}`;
    return times(15, n => {
      const at = .05 + n * .066, mix = (u, v) => (at - u) / (v - u);
      let d = "";
      for (let r = 0; r < deep - 1; r++) for (let c = 0; c < far - 1; c++) {
        const a = warm[r][c], b = warm[r][c + 1], e = warm[r + 1][c + 1], f = warm[r + 1][c], cut = [];
        if ((a > at) !== (b > at)) cut.push([c + mix(a, b), r]);
        if ((b > at) !== (e > at)) cut.push([c + 1, r + mix(b, e)]);
        if ((f > at) !== (e > at)) cut.push([c + mix(f, e), r + 1]);
        if ((a > at) !== (f > at)) cut.push([c, r + mix(a, f)]);
        for (let k = 0; k + 1 < cut.length; k += 2) d += `M${spot(cut[k])}L${spot(cut[k + 1])}`;
      }
      return line(d, n % 4 ? 1.3 : 2.2, n % 4 ? .8 : 1);
    });
  };

  // The solder balls under a chip, larger where the light falls
  const solder = () => times(27 * 46, i => {
    const x = (i % 46) * 26 + 14, y = Math.floor(i / 46) * 26 + 14;
    const light = .62 * Math.exp(-(((x - 960) / 420) ** 2) - ((y - 470) / 300) ** 2) + .15 * (1 + Math.sin(x / 170 + y / 120)) + .08;
    return light < .12 ? "" : dot(x, y, (8.6 * Math.min(1, light)).toFixed(1));
  });

  // Loose screws: cross, five points, six points, three wings
  const screws = () => {
    const any = dice(11);
    const star = (n, out, dent) => "M" + Array.from({ length: n * 2 }, (_, i) => { const a = i * Math.PI / n, r = i % 2 ? dent : out; return `${(r * Math.cos(a)).toFixed(1)} ${(r * Math.sin(a)).toFixed(1)}`; }).join("L") + "z";
    const heads = [line("M-3-11h6v8h8v6h-8v8h-6v-8h-8v-6h8z", 1.6), line(star(5, 11, 6), 1.8), line(star(6, 11.5, 7), 1.8), [0, 120, 240].map(t => `<g transform="rotate(${t})">${line("M0 0V-11", 4)}</g>`).join("")];
    return times(60, i => {
      const r = Math.floor(i / 10), x = (i % 10) * 124 + (r % 2) * 62 - 6 + any() * 40, y = r * 122 + 24 + any() * 44, size = (.7 + any() * .85).toFixed(2), turn = Math.round(any() * 180), kind = Math.floor(any() * 4), lying = any() < .28;
      return `<g transform="translate(${x.toFixed(0)} ${y.toFixed(0)}) rotate(${turn}) scale(${size})">${lying ? line("M-12-19h24v3q0 7-7 7H-5q-7 0-7-7zM-5-9v30l5 7 5-7V-9M-6-3l12 4M-6 4l12 4M-6 11l12 4M-6 18l12 4", 1.6) : ring(0, 0, 20, 1.8) + ring(0, 0, 16.5, 1, .6) + heads[kind]}</g>`;
    });
  };

  // Batteries, each at another charge
  const batteries = () => {
    const any = dice(29);
    return `<g transform="rotate(-14 600 350)">${times(117, i => {
      const row = Math.floor(i / 13), x = (i % 13) * 116 - 150 + (row % 2) * 58, y = row * 96 - 60, full = any();
      return box(x, y, 78, 38, 8, 2) + `<rect x="${x + 80}" y="${y + 12}" width="6" height="14" rx="2.5" fill="currentColor"/><rect x="${x + 6}" y="${y + 6}" width="${(8 + full * 58).toFixed(0)}" height="26" rx="4" fill="currentColor" fill-opacity="${(.28 + full * .4).toFixed(2)}"/>`;
    })}</g>`;
  };

  // Soft light from the corners
  const glow = () => '<radialGradient id="bdGlow"><stop offset="0" stop-color="currentColor" stop-opacity=".95"/><stop offset=".5" stop-color="currentColor" stop-opacity=".34"/><stop offset="1" stop-color="currentColor" stop-opacity="0"/></radialGradient>'
    + '<ellipse cx="1050" cy="640" rx="640" ry="430" fill="url(#bdGlow)"/><ellipse cx="120" cy="500" rx="420" ry="330" fill="url(#bdGlow)" fill-opacity=".45"/><ellipse cx="760" cy="60" rx="520" ry="210" fill="url(#bdGlow)" fill-opacity=".4"/>';

  // Key in the settings file: name on the page, how strong it is, the drawing, the part the preview shows
  return {
    coil: ["Charging coil", .75, coil, "800 330 400 218"],
    circuit: ["Circuit board", 1, circuit, "660 330 400 218"],
    blueprint: ["Blueprint", 1.3, blueprint, "620 60 400 218"],
    waves: ["Charge waves", 1.3, waves, "440 300 640 349"],
    heat: ["Heat map", 1.1, heat, "640 250 560 305"],
    solder: ["Solder balls", .8, solder, "760 340 330 180"],
    screws: ["Loose screws", 1.1, screws, "640 330 520 284"],
    batteries: ["Batteries", .85, batteries, "760 330 330 180"],
    glow: ["Soft glow", 1.6, glow, "0 45 1200 655"],
    plain: ["Plain", 0, () => "", "0 0 1200 655"],
  };
})();

const backdropArt = (key, part = "0 0 1200 700") => `<svg viewBox="${part}" preserveAspectRatio="xMaxYMax slice" aria-hidden="true" style="--strong:${BACKDROPS[key][1]}"><use href="#bd-${key}" width="1200" height="700"/></svg>`;

// Draws a design the first time it is needed
function backdropReady(key) {
  if (document.getElementById("bd-" + key)) return;
  document.body.insertAdjacentHTML("beforeend", `<svg aria-hidden="true" style="position:absolute;width:0;height:0;overflow:hidden;color:var(--accent-bat)"><symbol id="bd-${key}" viewBox="0 0 1200 700">${BACKDROPS[key][2]()}</symbol></svg>`);
}

function applyBackdrop(name) {
  const key = Object.hasOwn(BACKDROPS, name || "") ? name : "coil", layer = document.getElementById("backdrop");
  if (layer.dataset.now !== key) {
    backdropReady(key);
    layer.dataset.now = key;
    layer.innerHTML = backdropArt(key);
  }
  document.querySelectorAll("#backdropGroup button").forEach(b => {
    b.classList.toggle("active", b.dataset.bd === key);
    b.setAttribute("aria-pressed", b.dataset.bd === key);
  });
}

// The small previews, drawn when Settings is opened for the first time
function drawBackdropPicks() {
  const group = document.getElementById("backdropGroup");
  if (group.childElementCount) return;
  Object.keys(BACKDROPS).forEach(backdropReady);
  group.innerHTML = Object.entries(BACKDROPS).map(([key, [name, , , part]]) => `<button class="bd-pick" data-bd="${key}" onclick="saveSet('background', '${key}')"><span class="bd-view">${backdropArt(key, part)}</span>${name}</button>`).join("");
  applyBackdrop(document.getElementById("backdrop").dataset.now);
}
