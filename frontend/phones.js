// Pictures of phones: own drawings, no photos.
// phonePic(name) returns the SVG text for a phone, for example "iPhone 13" or "Galaxy S24 Ultra".

// A front and back view of each model: own drawings, no photos. Every row is
// [which names, camera, front, back colours, corner, size]. First match wins.
const PHONE_LOOKS = [
  [/iPhone (5|SE \(1)/, "one", "home", "#e8c9c2 #a98a84", 7, .84],
  [/iPhone 6s? Plus/, "one", "home", "#d9dce1 #8f959e", 9, 1],
  [/iPhone 6/, "one", "home", "#e3d3bb #a8967a", 9, .93],
  [/iPhone 7 Plus/, "two", "home", "#3a3d43 #131518", 9, 1],
  [/iPhone 7/, "one", "home", "#3a3d43 #131518", 9, .93],
  [/iPhone 8 Plus/, "two", "home", "#f0e2d6 #c0a693", 9, 1],
  [/iPhone 8/, "one", "home", "#f0e2d6 #c0a693", 9, .93],
  [/iPhone SE/, "one", "home", "#c5313b #6e131b", 9, .93],
  [/iPhone XR/, "xr", "notch", "#ff7d63 #c4452f", 9, .97],
  [/iPhone XS/, "x", "notch", "#eed3b4 #a98662", 9, .95],
  [/iPhone X/, "x", "notch", "#eceef1 #a3a9b2", 9, .95],
  [/iPhone 11 Pro/, "pro", "notch", "#66786e #2f3b35", 9, .95],
  [/iPhone 11/, "sq2", "notch", "#d5c9ea #9384b5", 9, .97],
  [/iPhone 12 Pro/, "pro", "notch", "#4c6e86 #213a4c", 8, .97],
  [/iPhone 12 mini/, "sq2", "notch", "#bfe3cd #7ba68c", 8, .86],
  [/iPhone 12/, "sq2", "notch", "#2f5f94 #12304f", 8, .96],
  [/iPhone 13 Pro/, "pro", "notch", "#b3cbdd #6c8ba4", 8, .97],
  [/iPhone 13 mini/, "diag", "notch", "#f6d8d6 #c79f9e", 8, .86],
  [/iPhone 13/, "diag", "notch", "#46525f #1b232c", 8, .96],
  [/iPhone 14 Pro/, "pro", "island", "#6e6480 #372f45", 8, .97],
  [/iPhone 14/, "diag", "notch", "#a9c3dc #6484a3", 8, .96],
  [/iPhone 15 Pro/, "pro", "island", "#b9b2a7 #756e64", 9, .97],
  [/iPhone 15/, "diag", "island", "#f5d5d8 #c99ea3", 9, .96],
  [/iPhone 16e/, "xr", "notch", "#f1f2f4 #b3b8bf", 9, .96],
  [/iPhone 16 Pro/, "pro", "island", "#d3b8a0 #8b6f58", 9, .98],
  [/iPhone 16/, "pill2", "island", "#8398ee #4356ad", 9, .96],
  [/iPhone 17 Pro/, "plateau", "island", "#f08a4b #b1501c", 9, .98],
  [/iPhone 17/, "pill2", "island", "#cbbfe6 #8a7bb0", 9, .97],
  [/iPhone Air/, "air", "island", "#cfe3f1 #8fafc6", 9, .98],
  [/iPhone/, "diag", "island", "#5d6b80 #2a3342", 9, .96],

  [/S7/, "s7", "oval", "#3b3f47 #121418", 7, .95],
  [/S8/, "s8", "tall", "#8b8799 #46434f", 7, .97],
  [/S9\+/, "s9p", "tall", "#a48dc4 #594779", 7, 1],
  [/S9/, "s9", "tall", "#a48dc4 #594779", 7, .95],
  [/S10e/, "s10e", "holeR", "#f6d76d #bd9420", 7, .92],
  [/S10\+|S10 5G/, "s10", "pillR", "#e9eef3 #a3afc0", 7, 1],
  [/S10/, "s10", "holeR", "#7fc7b4 #2b7567", 7, .95],
  [/S20 FE/, "s20", "hole", "#c7b3dd #8a73a6", 7, .98],
  [/S20 Ultra/, "u20", "hole", "#7d838b #3b4046", 7, 1],
  [/S20\+/, "s20p", "hole", "#6a7480 #2f363f", 7, .99],
  [/S20/, "s20", "hole", "#a9cbe4 #6287a6", 7, .95],
  [/S21 Ultra/, "contourU", "hole", "#4a4d53 #1b1d21", 7, 1],
  [/S21 FE/, "contour", "hole", "#c5cbb7 #858d74", 7, .97],
  [/S21/, "contour", "hole", "#a798c6 #6a5a8c", 7, .96, "#d8ad8b"],
  [/S22 Ultra/, "ultra", "hole", "#7c3644 #3d141d", 2.5, 1],
  [/S22/, "contour", "hole", "#4f6a5d #22362d", 7, .95],
  [/S23 Ultra/, "ultra", "hole", "#5a6b5e #28342b", 2.5, 1],
  [/S23 FE/, "tri", "hole", "#bfe0d1 #7fa594", 7, .97],
  [/S23/, "tri", "hole", "#dfcfe4 #a28fa9", 7, .95],
  [/S24 Ultra/, "ultra", "hole", "#b6b1a9 #6f6a63", 2.5, 1],
  [/S24 FE/, "tri", "hole", "#a9cfe6 #6791ab", 7, .98],
  [/S24/, "tri", "hole", "#f2d680 #b8953a", 7, .95],
  [/S25 Ultra/, "ultra", "hole", "#b4c3d3 #6d7f92", 5, 1],
  [/S25 Edge/, "pill2", "hole", "#c6d9e8 #859db1", 7, .98],
  [/S25 FE/, "tri", "hole", "#4b5f86 #1f2c47", 7, .98],
  [/S25/, "tri", "hole", "#bcd6ea #7a9cb8", 7, .96],
  [/S\d\d Ultra/, "ultra", "hole", "#8b93a5 #434a5a", 5, 1],
  [/Note ?8/, "n8", "tall", "#2f3f63 #111a30", 4, 1],
  [/Note ?9/, "n9", "tall", "#35538f #142546", 4, 1],
  [/Note ?10/, "n10", "hole", "#dfe4f2 #a59fd0", 3.5, .98],
  [/Note ?20 Ultra/, "u20", "hole", "#c9a08d #84604f", 2.5, 1],
  [/Note ?20/, "s20", "hole", "#a9c0b2 #687f71", 5, .98],

  [/Z Fold ?2/, "s20", "foldR", "#c59d86 #7f5c48", 6, 1],
  [/Z Fold ?7/, "pill3", "foldR", "#51689a #222f52", 5, 1],
  [/Z Fold/, "pill3", "fold", "#8d9890 #465049", 6, 1],
  [/Z Flip ?[34]/, "flip3", "hole", "#c5b3dc #8571a4", 7, 1],
  [/Z Flip ?[5-9]/, "flip5", "hole", "#bfe0d2 #7da593", 7, 1],
  [/Z Flip/, "flip", "hole", "#9a72b8 #4b2c66", 7, 1],

  [/A0[0-9]/, "duo", "drop", "#7f9cb6 #41586e", 7, .98],
  [/A(13|14|23)/, "tri", "drop", "#a9cbe0 #5f86a0", 7, .98],
  [/A(15|16)/, "tri", "drop", "#8ea8d6 #4b6394", 7, .98],
  [/A25/, "tri", "drop", "#d9e36f #98a22f", 7, .98],
  [/A26/, "pill3", "drop", "#bfe0cf #7ba58f", 7, .98],
  [/A32/, "tri", "drop", "#c9b9e6 #8371a8", 7, .98],
  [/A33/, "quad", "drop", "#f3c3a8 #bd8464", 7, .98],
  [/A34/, "tri", "drop", "#d3e07a #93a135", 7, .98],
  [/A[57]1/, "quadL", "hole", "#dfe6f2 #97a6c4", 7, .98],
  [/A[57][23]/, "quad", "hole", "#a8c8ea #6a8db5", 7, .98],
  [/A[35]6/, "pill3", "hole", "#c9b6de #8a769f", 7, .98],
  [/A[35]5/, "tri", "hole", "#a7bfe0 #6780a5", 7, .98],
  [/A54/, "tri", "hole", "#d9e6a2 #9aaa58", 7, .98],

  [/Pixel (9|1\d) Pro Fold/, "p9f", "foldR", "#e6e4da #a4a196", 6, 1],
  [/Pixel Fold/, "p7", "fold", "#4a4d50 #1d1f21", 6, 1],
  [/Pixel 10a|Pixel 9a/, "p9a", "hole", "#b9b7e6 #7674ad", 9, .95],
  [/Pixel 10 Pro/, "p9", "hole", "#a9bfa6 #6a8067", 9, .98],
  [/Pixel 10/, "p9", "hole", "#6d86d8 #37489a", 9, .96],
  [/Pixel 9 Pro/, "p9", "hole", "#e9c9c6 #ab8582", 9, .98],
  [/Pixel 9/, "p9", "hole", "#f07fa0 #b0446a", 9, .96],
  [/Pixel 8 Pro/, "p7p", "hole", "#a3cdee #5f8db3", 8, 1],
  [/Pixel 8a/, "p7", "hole", "#b4d99b #74995c", 9, .94],
  [/Pixel 8/, "p7", "hole", "#eccbc4 #b18c84", 8, .94],
  [/Pixel 7 Pro/, "p7p", "hole", "#a9aa93 #686a53", 7, 1],
  [/Pixel 7a/, "p7", "hole", "#bcd9ee #7c9cb4", 7, .94],
  [/Pixel 7/, "p7", "hole", "#e4e393 #a9a74f", 7, .96],
  [/Pixel 6 Pro/, "p6p", "hole", "#efd9a6 #bfa05c", 6, 1],
  [/Pixel 6a/, "p6", "hole", "#c3cfc3 #86958a", 6, .93],
  [/Pixel 6/, "p6", "hole", "#f2a38c #ba6450", 6, .97],
  [/Pixel (5|4a \(5G)/, "p5", "holeL", "#b9c9ba #76897a", 8, .93],
  [/Pixel 4a/, "p4a", "holeL", "#3c4046 #15171a", 7, .9],
  [/Pixel 4/, "p5", "top", "#f39a78 #b9603f", 7, .95],
  [/Pixel/, "xr", "top", "#eceef0 #a4aab1", 7, .94],
  [/Galaxy/, "tri", "hole", "#8fa3bd #475972", 7, .97],
];
// These cameras sit in the middle or across the back, so the back goes in front
const PHONE_TURNED = /^(s7|s8|s9p?|s10e?|n[89]|p[679]p?|plateau|air|flip[35]?)$/;

const phoneLens = (x, y, r) => `<circle cx="${x}" cy="${y}" r="${r}" fill="#0b0e14" stroke="#aab1bd" stroke-width=".7"/><circle cx="${x}" cy="${y}" r="${r * .62}" fill="url(#ppLens)"/>`;
const phoneFlash = (x, y) => `<circle cx="${x}" cy="${y}" r="1.3" fill="#fff3cf"/>`;
const phoneBox = (x, y, w, h, r, fill = "#fff", see = .16) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" fill-opacity="${see}" stroke="#fff" stroke-opacity=".28" stroke-width=".5"/>`;

function phoneCamera(kind, tone) {
  const L = phoneLens, F = phoneFlash, B = phoneBox, dark = (x, y, w, h, r) => B(x, y, w, h, r, "#0a0c11", 1);
  const three = (x, r = 3.9, y = 12.5, step = 11) => L(x, y, r) + L(x, y + step, r) + L(x, y + 2 * step, r);
  const metal = `<rect x="1.5" y="16.5" width="49" height="13" fill="#d5d9df" fill-opacity=".75"/>`;
  switch (kind) {
    case "one": return L(11.5, 11, 3.4) + F(18.5, 11);
    case "two": return B(5.5, 6, 20, 9, 4.5) + L(10.5, 10.5, 3.1) + L(19, 10.5, 3.1) + F(29, 10.5);
    case "xr": return L(11.5, 12, 4) + F(11.5, 20);
    case "x": return B(5.5, 6, 10, 24, 5) + L(10.5, 11.5, 3.2) + F(10.5, 18) + L(10.5, 24.5, 3.2);
    case "sq2": return B(5.5, 6, 21, 21, 6) + L(11.5, 11.8, 3.7) + L(11.5, 21.2, 3.7) + F(21, 12);
    case "diag": return B(5.5, 6, 21, 21, 6) + L(11.5, 12, 3.7) + L(20.5, 21, 3.7) + F(21, 12);
    case "pro": return B(5.5, 6, 23, 23, 6.5) + L(11.5, 12, 3.9) + L(11.5, 23, 3.9) + L(22, 17.5, 3.9) + F(23.5, 9.5);
    case "pill2": return B(6, 6, 11, 22, 5.5) + L(11.5, 11.7, 3.9) + L(11.5, 22.3, 3.9) + F(21.5, 17);
    case "pill3": return B(5.5, 6, 11, 34, 5.5) + three(11) + F(21.5, 12);
    case "plateau": return B(4, 5, 44, 26, 8) + L(12, 12, 4.2) + L(12, 24, 4.2) + L(23, 18, 4.2) + F(42, 11) + `<rect x="9" y="40" width="34" height="54" rx="6" fill="#fff" fill-opacity=".12"/>`;
    case "air": return B(4, 5, 44, 14, 7) + L(12, 12, 4.8) + F(41, 12);
    case "s7": return B(20.5, 7, 11, 11, 3) + L(26, 12.5, 4) + F(36, 12.5);
    case "s8": return L(26, 13, 4) + F(18.5, 13) + B(32.5, 8.5, 5.5, 9, 2.2, "#000", .35);
    case "s9": return B(20.5, 7, 11, 21, 4, "#000", .3) + L(26, 12.8, 3.8) + B(23, 19, 6, 6.5, 2.2) + F(35.5, 12.8);
    case "s9p": return B(20.5, 7, 11, 31, 4, "#000", .3) + L(26, 12.8, 3.8) + L(26, 22.6, 3.8) + B(23, 29, 6, 6.5, 2.2) + F(35.5, 12.8);
    case "n8": return B(9, 8.5, 34, 11, 3, "#000", .3) + L(15.5, 14, 3.7) + L(25, 14, 3.7) + F(31.5, 14) + B(35, 9.7, 5.5, 8.6, 2);
    case "n9": return B(12, 8, 28, 11, 3, "#000", .3) + L(18.5, 13.5, 3.7) + L(28, 13.5, 3.7) + F(35.5, 13.5) + B(21.5, 22, 9, 4.5, 2);
    case "s10e": return B(12.5, 8, 27, 11, 4.5, "#000", .3) + L(19, 13.5, 3.7) + L(28.5, 13.5, 3.7) + F(35.5, 13.5);
    case "s10": return B(8, 8, 36, 11, 4.5, "#000", .3) + L(14, 13.5, 3.6) + L(23, 13.5, 3.6) + L(32, 13.5, 3.6) + F(39.5, 13.5);
    case "n10": return B(5, 6, 10.5, 33, 5.2, "#000", .3) + three(10.2, 3.7, 12, 10.4) + F(20, 12);
    case "s20": return B(5, 6, 14, 33, 4.5, "#000", .35) + three(10.5, 3.8, 12, 10.4) + F(16.4, 12);
    case "s20p": return B(5, 6, 18, 33, 4.5, "#000", .35) + three(10.8, 3.8, 12, 10.4) + F(19, 12) + L(19, 22.4, 2);
    case "u20": return B(5, 6, 21, 36, 4.5, "#000", .35) + L(12, 13, 4.7) + L(12, 24, 4.7) + `<rect x="8" y="31.5" width="8" height="7" rx="1.5" fill="#0b0e14" stroke="#aab1bd" stroke-width=".7"/><rect x="10" y="33.3" width="4" height="3.4" rx=".8" fill="url(#ppLens)"/>` + F(21, 12);
    case "contour": return B(2.2, 2.2, 15.5, 38, 6.2, tone || "#fff", tone ? .95 : .18) + three(10) + F(22, 12.5);
    case "contourU": return B(2.2, 2.2, 25.5, 40, 6.2, "#fff", .14) + three(10) + L(20.5, 18, 2.9) + L(20.5, 29, 2.9) + F(20.5, 10.5);
    case "ultra": return three(10.5, 4.3) + L(20.8, 18, 3) + L(20.8, 29, 3) + F(20.8, 10.8);
    case "duo": return L(11, 12.5, 4) + L(11, 23.5, 4) + F(19.5, 12.5);
    case "quad": return B(5, 6, 20, 34, 5) + three(11, 3.8) + L(19.5, 18, 2.3) + F(19.5, 28);
    case "quadL": return B(5, 6, 21, 27, 5, "#000", .35) + L(11, 12, 3.6) + L(11, 22, 3.6) + L(20, 17, 3) + L(20, 26.5, 2.2) + F(20, 10);
    case "flip": return dark(5, 6, 40, 11, 3) + L(11.5, 11.5, 3.4) + L(20.5, 11.5, 3.4) + `<rect x="28" y="9" width="14" height="5" rx="1.5" fill="#39507e"/>`;
    case "flip3": return dark(4, 4, 44, 23, 4) + L(11, 10, 3.5) + L(11, 20.5, 3.5) + `<rect x="19" y="7" width="26" height="17" rx="2.5" fill="url(#ppCover)"/>`;
    case "flip5": return dark(4, 4, 44, 45, 5) + `<rect x="5.5" y="5.5" width="41" height="42" rx="4" fill="url(#ppCover)"/>` + L(12.5, 12.5, 4.3) + L(23.5, 12.5, 4.3) + F(31, 12.5);
    case "p4a": return dark(5, 6, 17, 17, 4.5) + L(11, 12, 3.5) + F(17.5, 18.5);
    case "p5": return dark(5, 6, 20, 20, 5) + L(11, 16, 3.5) + L(19.5, 16, 3.5) + F(15.2, 9.8);
    case "p6": return `<rect x="1.5" y="16" width="49" height="13" fill="#0a0c11"/>` + L(11, 22.5, 4) + L(21, 22.5, 4) + F(42, 22.5);
    case "p6p": return `<rect x="1.5" y="16" width="49" height="13" fill="#0a0c11"/>` + L(11, 22.5, 4) + L(20.5, 22.5, 4) + L(30, 22.5, 4) + F(42, 22.5);
    case "p7": return metal + dark(8, 18.5, 21, 9, 4.5) + L(13, 23, 3.5) + L(24, 23, 3.5) + F(38, 23);
    case "p7p": return metal + dark(6.5, 18.5, 21, 9, 4.5) + L(11.5, 23, 3.5) + L(22.5, 23, 3.5) + dark(30, 18.5, 9, 9, 4.5) + L(34.5, 23, 3.5) + F(44, 23);
    case "p9": return B(4.5, 13, 43, 14.5, 7.2, "#e6e9ee", .8) + dark(6.5, 15, 32, 10.5, 5.2) + L(12, 20.2, 3.9) + L(22, 20.2, 3.9) + L(32, 20.2, 3.9) + F(43, 20.2);
    case "p9a": return dark(5.5, 9, 20, 9.5, 4.7) + L(10.7, 13.7, 3.6) + L(20, 13.7, 3.6) + F(30, 13.7);
    case "p9f": return B(4.5, 6, 25, 22, 5, "#e6e9ee", .6) + dark(6.5, 7.8, 21, 8.5, 4.2) + dark(6.5, 17.8, 21, 8.5, 4.2) + L(11.5, 12, 3.2) + L(20, 12, 3.2) + L(11.5, 22, 3.2) + L(20, 22, 3.2);
    default: return L(11, 12.5, 4) + L(11, 23.5, 4) + L(11, 34.5, 4) + F(19.5, 12.5);
  }
}

let phonePicCount = 0;

function phonePic(name) {
  const row = PHONE_LOOKS.find(l => l[0].test(name || "")) || [null, "tri", "hole", "#5c8288 #243d45", 7, .97];
  let [, camera, front, colours, corner, size, tone] = row;
  if (/Plus|Max|XL|\+/.test(name)) size = 1;
  const [light, deep] = colours.split(" "), id = "pp" + (++phonePicCount), fold = front.startsWith("fold");
  const apple = /iPhone/.test(name);
  const body = (w, h, fill) => `<rect x="1.5" y="1.5" width="${w}" height="${h}" rx="${corner}" fill="${fill}" stroke="url(#ppSteel)" stroke-width="1.5"/>`;
  const hinge = camera.startsWith("flip") ? `<path d="M1.5 52h49" stroke="#000" stroke-opacity=".45" stroke-width="1"/>` : "";
  const back = body(fold ? 38 : 49, 101, `url(#${id}b)`) + hinge
    + (fold ? `<g clip-path="url(#ppHalf)">${phoneCamera(camera, tone)}</g>` : phoneCamera(camera, tone));

  const bezel = Math.max(1, corner - 2.3);
  const s = fold ? { x: 4, y: 4, w: 62, h: 74, r: bezel }
    : front === "home" || front === "oval" ? { x: front === "oval" ? 3 : 6, y: 15, w: front === "oval" ? 46 : 40, h: 74, r: 1 }
    : front === "tall" ? { x: 2.6, y: 8.5, w: 46.8, h: 87, r: 4 }
    : front === "top" ? { x: 4.2, y: 10, w: 43.6, h: 86, r: 3 }
    : apple ? { x: 5.2, y: 5.2, w: 41.6, h: 93.6, r: bezel }
    : { x: 4.2, y: 4.2, w: 43.6, h: front === "drop" ? 93 : 95.6, r: bezel };
  const dot = (x, y) => `<circle cx="${x}" cy="${y}" r="1.7" fill="#000"/>`;
  const slot = `<rect x="22" y="8.6" width="8" height="1.3" rx=".6" fill="#4a505b"/>`;
  const top = {
    home: slot + `<circle cx="26" cy="95.5" r="4" fill="#0b0d12" stroke="#7d8490" stroke-width=".7"/>`,
    oval: slot + `<rect x="19.5" y="93" width="13" height="5" rx="2.5" fill="#0b0d12" stroke="#7d8490" stroke-width=".7"/>`,
    notch: `<path d="M15 5h22c-1.2 0-1.6.8-1.6 1.8 0 1.7-1.2 2.7-2.8 2.7H19.4c-1.6 0-2.8-1-2.8-2.7 0-1-.4-1.8-1.6-1.8z" fill="#07090d"/>`,
    island: `<rect x="19.5" y="8" width="13" height="3.8" rx="1.9" fill="#000"/>`,
    drop: `<path d="M21.5 4h9c-2 0-2.2 4.2-4.5 4.2S23.5 4 21.5 4z" fill="#07090d"/>`,
    hole: dot(26, 9.5), holeR: dot(42, 9.5), holeL: dot(10, 9.5),
    pillR: `<rect x="35" y="7.8" width="9.5" height="3.6" rx="1.8" fill="#000"/>`,
    foldR: dot(51, 9), tall: slot.replace("8.6", "4.6"), top: slot.replace("8.6", "5.3"),
  }[front] || "";
  const { x, y, w, h, r } = s;
  const bar = front === "home" || front === "oval" ? "" : `<rect x="${x + w / 2 - 7.5}" y="${y + h - 3.5}" width="15" height="1.2" rx=".6" fill="#fff" fill-opacity=".8"/>`;
  const screen = body(fold ? 67 : 49, fold ? 79 : 101, "#07090d")
    + `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="url(#${id}s)"/>`
    + `<path d="M${x} ${y + h * .72}c${w * .3}-12 ${w * .55} 9 ${w} -7v${h * .28 + 7 - r}a${r} ${r} 0 0 1-${r} ${r}h-${w - 2 * r}a${r} ${r} 0 0 1-${r}-${r}z" fill="#fff" fill-opacity=".14"/>`
    + `<path d="M${x + r} ${y}h${w * .62}L${x} ${y + h * .62}V${y + r}a${r} ${r} 0 0 1 ${r}-${r}z" fill="url(#ppGlare)"/>`
    + (fold ? `<path d="M35 4v74" stroke="#000" stroke-opacity=".3" stroke-width="1.2"/>` : "") + top + bar;

  const turned = PHONE_TURNED.test(camera) && !fold;
  const place = fold ? `<g>${back}</g><g transform="translate(14 30) ">${screen}</g>`
    : `<g>${turned ? screen : back}</g><g transform="translate(31 8)">${turned ? back : screen}</g>`;
  const wall = apple ? ["#1b2a63", "#6a3fa8", "#f08a5d"] : /Pixel/.test(name) ? ["#24324f", "#4f7fc0", "#f3c987"] : ["#0b2f4a", "#117a8b", "#7fd8a6"];
  return `<svg class="phone-pic" viewBox="0 0 84 114" aria-hidden="true"><defs>`
    + `<linearGradient id="${id}b" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${light}"/><stop offset="1" stop-color="${deep}"/></linearGradient>`
    + `<linearGradient id="${id}s" x1="0" y1="0" x2=".6" y2="1"><stop offset="0" stop-color="${wall[0]}"/><stop offset=".52" stop-color="${wall[1]}"/><stop offset="1" stop-color="${wall[2]}"/></linearGradient></defs>`
    + `<g transform="translate(${42 * (1 - size)} ${57 * (1 - size)}) scale(${size})">${place}</g></svg>`;
}

// Every phone the program knows by name, drawn when the Guide is first opened
const PHONE_FAMILIES = {
  "iPhone": "5s,6,6 Plus,6s,6s Plus,SE (1st gen),7,7 Plus,8,8 Plus,X,XR,XS,XS Max,11,11 Pro,11 Pro Max,SE (2nd gen),12 mini,12,12 Pro,12 Pro Max,13 mini,13,13 Pro,13 Pro Max,SE (3rd gen),14,14 Plus,14 Pro,14 Pro Max,15,15 Plus,15 Pro,15 Pro Max,16e,16,16 Plus,16 Pro,16 Pro Max,17,17 Pro,17 Pro Max,Air",
  "Galaxy S": "S7,S7 edge,S8,S8+,S9,S9+,S10e,S10,S10+,S10 5G,S20 FE,S20,S20+,S20 Ultra 5G,S21 FE 5G,S21 5G,S21+ 5G,S21 Ultra 5G,S22,S22+,S22 Ultra,S23 FE,S23,S23+,S23 Ultra,S24 FE,S24,S24+,S24 Ultra,S25 FE,S25,S25+,S25 Edge,S25 Ultra",
  "Galaxy Note": "Note8,Note9,Note10,Note10+,Note20,Note20 Ultra",
  "Galaxy Z": "Z Flip,Z Flip3,Z Flip4,Z Flip5,Z Flip6,Z Flip7,Z Fold2,Z Fold3,Z Fold4,Z Fold5,Z Fold6,Z Fold7",
  "Galaxy A": "A05,A06,A13,A14,A15,A16,A23,A25 5G,A26 5G,A32 5G,A33 5G,A34 5G,A35 5G,A36 5G,A51,A52 5G,A53 5G,A54 5G,A55 5G,A56 5G,A71,A72,A73 5G",
  "Pixel": "4a,4a (5G),5,5a,6a,6,6 Pro,7a,7,7 Pro,8a,8,8 Pro,9a,9,9 Pro,9 Pro XL,10,10 Pro,10 Pro XL,Fold,9 Pro Fold,10 Pro Fold",
};
