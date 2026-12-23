// Pictures of phones: own drawings, no photos.
// phonePic(name, look) returns the SVG text for a phone, for example "iPhone 13" or "Galaxy S24 Ultra".
// look.color is a name from PHONE_COLORS, look.os is text such as "iOS 26.2" or "Android 14". Both are optional.

const PHONE_COLORS = {
  "Black": "#474b53 #17191d", "Gray": "#8b9099 #4a4e56", "White": "#fbfbfa #cfd3d8", "Silver": "#e6e9ed #a7adb6",
  "Blue": "#5b8fd0 #22497f", "Light blue": "#c6def0 #86aac8", "Navy": "#465880 #1a2542", "Green": "#5f8470 #28463a",
  "Light green": "#d2e8b9 #8fb573", "Mint": "#cdeadc #8dbda6", "Olive": "#8b8f72 #4b4e38", "Lavender": "#dcd0ee #a390c4",
  "Violet": "#9a80c4 #523c7c", "Pink": "#f7d3d7 #d199a2", "Red": "#d63a42 #7d141d", "Burgundy": "#7f3543 #3f131e",
  "Gold": "#eedcb8 #b89868", "Rose gold": "#efcfc5 #bd8f85", "Orange": "#f39150 #b9541c", "Coral": "#fa8f78 #cc523c",
  "Yellow": "#f8e08a #cda63c", "Cream": "#f4eddc #cbbfa3", "Bronze": "#c9a18a #80583f", "Titanium": "#c2bbb0 #7d766c",
};

// Every row is [which names, camera, front and border in mm, colour, size and corner in mm, frame, first OS, camera colour].
// First match wins. All sizes are close to the real phone.
const PHONE_LOOKS = [
  [/iPhone SE \(1/, "i5", "home 3.6", "Rose gold", [58.6, 123.8, 8], "matte body", 9],
  [/iPhone 5/, "i5", "home 3.6", "Silver", [58.6, 123.8, 8], "matte silver", 9],
  [/iPhone 6s Plus/, "i6", "home 4.2", "Rose gold", [77.9, 158.2, 11], "matte body", 9],
  [/iPhone 6s/, "i6", "home 3.6", "Rose gold", [67.1, 138.3, 10], "matte body", 9],
  [/iPhone 6 Plus/, "i6", "home 4.2", "Gray", [77.8, 158.1, 11], "matte body", 8],
  [/iPhone 6/, "i6", "home 3.6", "Gold", [67, 138.1, 10], "matte body", 8],
  [/iPhone 7 Plus/, "i7p", "home 4.2", "Black", [77.9, 158.2, 11], "matte body", 10],
  [/iPhone 7/, "i7", "home 3.6", "Black", [67.1, 138.3, 10], "matte body", 10],
  [/iPhone 8 Plus/, "i8p", "home 4.2", "#f5e3d6 #cfae99", [78.1, 158.4, 11], "matte body", 11],
  [/iPhone 8/, "i8", "home 3.6", "#f5e3d6 #cfae99", [67.3, 138.4, 10], "matte body", 11],
  [/iPhone SE \(2/, "i8", "home 3.6", "White", [67.3, 138.4, 10], "matte silver", 13],
  [/iPhone SE/, "i8", "home 3.6", "Red", [67.3, 138.4, 10], "matte body", 15],
  [/iPhone XR/, "xr", "notch 4.8", "Coral", [75.7, 150.9, 12], "matte body", 12],
  [/iPhone XS Max/, "x", "notch 3.6", "Gold", [77.4, 157.5, 12], "shiny gold", 12],
  [/iPhone XS/, "x", "notch 3.6", "Gold", [70.9, 143.6, 12], "shiny gold", 12],
  [/iPhone X/, "x", "notch 3.6", "Silver", [70.9, 143.6, 12], "shiny silver", 11],
  [/iPhone 11 Pro Max/, "pro 28 5.7", "notch 3.6", "#6f8278 #37473f", [77.8, 158, 12], "shiny body frost", 13],
  [/iPhone 11 Pro/, "pro 28 5.7", "notch 3.6", "#6f8278 #37473f", [71.4, 144, 12], "shiny body frost", 13],
  [/iPhone 11/, "sq2", "notch 4.8", "Lavender", [75.7, 150.9, 12], "matte body", 13],
  [/iPhone 12 Pro Max/, "pro 30 6", "notch 3", "#4c6e86 #213a4c", [78.1, 160.8, 12], "shiny gold frost", 14],
  [/iPhone 12 Pro/, "pro 30 6", "notch 3", "#4c6e86 #213a4c", [71.5, 146.7, 11], "shiny silver frost", 14],
  [/iPhone 12 mini/, "sq2", "notch 3", "Mint", [64.2, 131.5, 10.5], "matte body", 14],
  [/iPhone 12/, "sq2", "notch 3", "#2f629c #12325a", [71.5, 146.7, 11], "matte body", 14],
  [/iPhone 13 Pro Max/, "pro 36 7.5", "notch 2.8", "#b3cbdd #6c8ba4", [78.1, 160.8, 12], "shiny body frost", 15],
  [/iPhone 13 Pro/, "pro 36 7.5", "notch 2.8", "#b3cbdd #6c8ba4", [71.5, 146.7, 11], "shiny body frost", 15],
  [/iPhone 13 mini/, "diag", "notch 3", "Pink", [64.2, 131.5, 10.5], "matte body", 15],
  [/iPhone 13/, "diag", "notch 3", "#4a5866 #1c2630", [71.5, 146.7, 11], "matte body", 15],
  [/iPhone 14 Pro Max/, "pro 38 7.8", "island 2.4", "#716682 #3b334a", [77.6, 160.7, 12], "shiny body frost", 16],
  [/iPhone 14 Pro/, "pro 38 7.8", "island 2.4", "#716682 #3b334a", [71.5, 147.5, 11.5], "shiny body frost", 16],
  [/iPhone 14 Plus/, "diag", "notch 3", "Yellow", [78.1, 160.8, 12], "matte body", 16],
  [/iPhone 14/, "diag", "notch 3", "#b4cde3 #7493b0", [71.5, 146.7, 11], "matte body", 16],
  [/iPhone 15 Pro Max/, "pro 38 7.8", "island 1.9", "Titanium", [76.7, 159.9, 13], "matte body frost", 17],
  [/iPhone 15 Pro/, "pro 38 7.8", "island 1.9", "#5b6577 #2b3342", [70.6, 146.6, 12.5], "matte body frost", 17],
  [/iPhone 15 Plus/, "diag", "island 2.4", "#dfe8cf #adbd96", [77.8, 160.9, 13], "matte body frost", 17],
  [/iPhone 15/, "diag", "island 2.4", "Pink", [71.6, 147.6, 12.5], "matte body frost", 17],
  [/iPhone 1[67]e/, "i16e", "notch 2.8", "White", [71.5, 146.7, 11], "matte silver frost", 18],
  [/iPhone 16 Pro Max/, "pro 38 7.8", "island 1.5", "#d9bfa8 #a07f66", [77.6, 163, 13.5], "matte body frost", 18],
  [/iPhone 16 Pro/, "pro 38 7.8", "island 1.5", "#e4e1da #a9a59c", [71.5, 149.6, 13], "matte body frost", 18],
  [/iPhone 16 Plus/, "ipill", "island 2.4", "#a9d8d3 #5f9e98", [77.8, 160.9, 13], "matte body frost", 18],
  [/iPhone 16/, "ipill", "island 2.4", "#8b9ff0 #4659b4", [71.6, 147.6, 12.5], "matte body frost", 18],
  [/iPhone 17 Pro Max/, "plateau", "island 1.5", "#4a5a7a #1c2740", [78, 163.4, 13.5], "matte body frost", 26],
  [/iPhone 1\d Pro/, "plateau", "island 1.5", "Orange", [71.9, 150, 13], "matte body frost", 26],
  [/iPhone 17/, "ipill", "island 1.5", "Lavender", [71.5, 149.6, 13], "matte body frost", 26],
  [/iPhone Air/, "air", "island 1.5", "#d9eaf5 #a3c0d4", [74.7, 156.2, 13], "shiny silver frost", 26],
  [/iPhone/, "diag", "island 2.4", "#66758b #2f3a4c", [71.5, 147, 12], "matte body", 26],

  [/\bS7 edge/, "s7", "oval .4", "Gold", [72.6, 150.9, 9], "shiny body", 6],
  [/\bS7\b/, "s7", "oval 1.8", "Black", [69.6, 142.4, 9], "shiny body", 6],
  [/\bS8\+/, "s8", "tall .5", "Black", [73.4, 159.5, 9], "shiny body", 7],
  [/\bS8\b/, "s8", "tall .5", "#a7a4b8 #5d5a6d", [68.1, 148.9, 9], "shiny body", 7],
  [/\bS9\+/, "s9p", "tall .5", "#5d87c4 #27477c", [73.8, 158.1, 9], "shiny body", 8],
  [/\bS9\b/, "s9", "tall .5", "#a78fcb #57457a", [68.7, 147.7, 9], "shiny body", 8],
  [/\bS10e/, "s10e", "holeR 2.4", "#fbe07a #d4a52a", [69.9, 142.2, 9], "shiny body", 9],
  [/\bS10 5G/, "s10 tof", "pillR .7", "Silver", [77.1, 162.6, 8], "shiny silver", 9],
  [/\bS10\+/, "s10", "pillR .7", "#f7f7f5 #c5cad1", [74.1, 157.6, 8], "shiny silver", 9],
  [/\bS10/, "s10", "holeR .7", "#8fd3c4 #3f8c80", [70.4, 149.9, 8], "shiny body", 9],
  [/\bS20 FE/, "s20 big", "hole 2.4", "Lavender", [74.5, 159.8, 9], "matte body frost", 10],
  [/\bS20 Ultra/, "u20", "hole .9", "#8d929a #4a4f57", [76, 166.9, 9], "shiny body", 10],
  [/\bS20\+/, "s20 tof", "hole .9", "#59616c #23282f", [73.7, 161.9, 9], "shiny body", 10],
  [/\bS20/, "s20", "hole .9", "#b9d6ea #7d9fbb", [69.1, 151.7, 9], "shiny body", 10],
  [/\bS21 Ultra/, "contourU", "hole .8", "Black", [75.6, 165.1, 8], "shiny body frost", 11],
  [/\bS21 FE/, "contour", "hole 1.9", "#dbe2cc #a5b08d", [74.5, 155.7, 9], "matte body frost", 12],
  [/\bS21\+/, "contour", "hole 1.7", "Silver", [75.6, 161.5, 9], "shiny silver frost", 11],
  [/\bS21/, "contour", "hole 1.7", "#ad9dcd #75649a", [71.2, 151.7, 9], "shiny gold frost", 11, "#e2b795"],
  [/\bS22 Ultra/, "ultra", "hole .8", "Burgundy", [77.9, 163.3, 3], "shiny body frost pen", 12],
  [/\bS22\+/, "contour", "hole 1.6", "#f4cfc6 #cd9c92", [75.8, 157.4, 9], "shiny body", 12],
  [/\bS22/, "contour", "hole 1.6", "Green", [70.6, 146, 9], "shiny body", 12],
  [/\bS23 Ultra/, "ultra", "hole .9", "#6f7f70 #36443a", [78.1, 163.4, 2.6], "shiny body frost pen", 13],
  [/\bS23 FE/, "trio", "hole 2.6", "Mint", [76.5, 158, 9], "matte body", 13],
  [/\bS23\+/, "trio", "hole 1.6", "Cream", [76.2, 157.8, 9.5], "shiny body", 13],
  [/\bS23/, "trio", "hole 1.6", "#e3d5e8 #b29fbb", [70.9, 146.3, 9.5], "shiny body", 13],
  [/\bS24 Ultra/, "ultra", "hole 1.5", "#c9c3b9 #8a8379", [79, 162.3, 2.6], "matte body frost pen", 14],
  [/\bS24 FE/, "trio", "hole 2.4", "#b5d7ea #7ba3bd", [77.3, 162, 10], "matte body", 14],
  [/\bS24\+/, "trio", "hole 1.3", "#8a86a0 #4d4a63", [75.9, 158.5, 10], "matte body frost", 14],
  [/\bS24/, "trio", "hole 1.3", "#f7e2a0 #cfae5c", [70.6, 147, 10], "matte body frost", 14],
  [/\bS25 Ultra/, "ultra thick", "hole 1.2", "#c3cfdb #8595a6", [77.6, 162.8, 7], "matte body frost pen", 15],
  [/\bS25 Edge/, "edge", "hole 1.3", "#d3e2ee #98afc3", [75.6, 158.2, 10], "matte silver frost", 15],
  [/\bS25 FE/, "trio thick", "hole 2", "Black", [76.6, 161.3, 10], "matte body", 16],
  [/\bS25\+/, "trio thick", "hole 1.3", "Navy", [75.8, 158.4, 10], "matte body frost", 15],
  [/\bS25/, "trio thick", "hole 1.3", "#cfe2f0 #92b0c9", [70.5, 146.9, 10], "matte body frost", 15],
  [/\bS\d\d Ultra/, "ultra26 thick", "hole 1.2", "#8f86a8 #524a6c", [78.1, 163.6, 10], "matte body frost pen", 16],
  [/\bS2[6-9]/, "pill thick", "hole 1.3", "#b9c6e6 #7c8cb8", [71.7, 149.6, 10.5], "matte body frost", 16],
  [/Note ?8/, "n8", "tall .5", "#2f3f63 #111a30", [74.8, 162.5, 5], "shiny body pen", 7],
  [/Note ?9/, "n9", "tall .5", "#34548f #142546", [76.4, 161.9, 5], "shiny body pen", 8],
  [/Note ?10\+/, "n10 tof", "hole .8", "#a5c6ee #c79fd2", [77.2, 162.3, 4], "shiny silver pen", 9],
  [/Note ?10/, "n10", "hole .8", "#f2c3d8 #a98fd6", [71.8, 151, 4], "shiny silver pen", 9],
  [/Note ?20 Ultra/, "u20n", "hole .8", "#d8b29f #9b7360", [77.2, 164.8, 3], "shiny body frost pen", 10],
  [/Note ?20/, "s20", "hole 2", "#bfd3c6 #82998c", [75.2, 161.6, 7], "shiny body frost pen", 10],

  [/Z Fold ?2/, "s20 big", "fold 128.2 R", "#cfa68e #8d654f", [68, 159.2, 8], "shiny body frost", 10],
  [/Z Fold ?3/, "pill slim", "fold 128.1", "#66756b #323e37", [67.1, 158.2, 8], "matte body frost", 11],
  [/Z Fold ?4/, "pill slim", "fold 130.1", "#ece2d0 #bdaf98", [67.1, 155.1, 8], "shiny gold frost", 12],
  [/Z Fold ?5/, "pill", "fold 129.9", "#cfe0ef #94aec6", [67.1, 154.9, 8], "shiny body frost", 13],
  [/Z Fold ?6/, "pill thick", "fold 132.6", "#b9c0ca #777f8c", [68.1, 153.5, 4], "matte body frost", 14],
  [/Z Fold/, "pill thick", "fold 143.2 R", "#4f67a0 #202e55", [72.8, 158.4, 4.5], "matte body frost", 16],
  [/Z Flip ?3/, "flip3", "hole 2.4", "#f4ecd6 #cdbf9d", [72.2, 166, 9], "matte silver", 11],
  [/Z Flip ?4/, "flip3", "hole 2.4", "#c9b3e0 #8f77b0", [71.9, 165.2, 9], "shiny body frost", 12],
  [/Z Flip ?5/, "flip5", "hole 2.4", "Mint", [71.9, 165.1, 9], "shiny body", 13],
  [/Z Flip ?6/, "flip5 thick", "hole 2.4", "#b9d6ec #7ba0bf", [71.9, 165.1, 9], "matte body frost", 14],
  [/Z Flip ?\d/, "flip7", "hole 1.6", "#d9574f #8e2520", [75.2, 166.7, 10], "matte body frost", 16],
  [/Z Flip/, "flip", "hole 2.6", "#a57fc8 #4b2c66", [73.6, 167.3, 9], "shiny body", 10],

  [/\bA05/, "duo ribs", "drop 2.8", "Light green", [78.2, 168.8, 8], "matte body", 13],
  [/\bA06/, "duo lines", "drop 2.8", "Gold", [77.3, 167.3, 8], "matte body key", 14],
  [/\bA0\d/, "duo", "drop 2.8", "#8fabc4 #4d667e", [77, 166, 8], "matte body", 13],
  [/\bA13/, "quadOpen", "drop 2.8", "#f6cdb6 #d49a7c", [76.4, 165.1, 9], "matte body", 12],
  [/\bA14/, "trio", "drop 2.8", "#8c3745 #4c1622", [78, 167.7, 9], "matte body", 13],
  [/\bA15/, "trio haze", "drop 2.6", "#fbeaa0 #dcbc5c", [76.8, 160.1, 9], "matte body key", 14],
  [/\bA16/, "trio thick haze", "drop 2.6", "#c3c9cf #868e97", [77.9, 164.4, 9], "matte body key", 14],
  [/\bA17/, "pillDark", "drop 2.6", "#9fb8d8 #6079a0", [77.9, 164.4, 9], "matte body key", 15],
  [/\bA2[34]/, "quadOpen", "drop 2.8", "#eef0f1 #bfc5cc", [76.9, 165.4, 9], "matte silver", 12],
  [/\bA25/, "trio haze", "drop 2.6", "#4d6fa8 #1f3563", [76.5, 161, 9], "matte body key", 14],
  [/\bA26/, "pillDark", "drop 2.6", "Mint", [77.5, 164, 9], "matte body key", 15],
  [/\bA32/, "quadOpen", "drop 2.6", "#c7b6e6 #8f7bb8", [76.1, 164.2, 9], "shiny body", 11],
  [/\bA33/, "quad blend", "drop 2.6", "#a9cdec #6d99c2", [74, 159.7, 9], "matte body frost", 12],
  [/\bA34/, "trio haze", "drop 2.6", "#dcea9c #a3b558", [78.1, 161.3, 10], "matte silver", 13],
  [/\bA35/, "trio", "hole 2.4", "#dccfee #ab98cc", [78, 161.7, 10], "matte body key", 14],
  [/\bA3[67]/, "pillDark haze", "hole 2.2", "#d9cdf0 #a79bd0", [78.2, 162.9, 10], "matte body key", 15],
  [/\bA51/, "quadL facets", "hole 2.4", "#7db4ea #356aa8", [73.6, 158.5, 9], "matte body", 10],
  [/\bA71/, "quadL facets", "hole 2.4", "#f4c5d2 #c98a9f", [76, 163.6, 9], "matte body", 10],
  [/\bA52/, "quad", "hole 2.4", "#c9b9ea #9380bd", [75.1, 159.9, 9.5], "shiny silver frost", 11],
  [/\bA72/, "quad", "hole 2.4", "#9ecbf2 #5f93c2", [77.4, 165, 9.5], "shiny silver frost", 11],
  [/\bA53/, "quad blend", "hole 2.4", "#fad2bd #dba489", [74.8, 159.6, 9], "matte body frost", 12],
  [/\bA73/, "quad blend", "hole 2.2", "#cfe6dc #93b8a8", [76.1, 163.7, 9], "matte body frost", 12],
  [/\bA54/, "trio", "hole 2.6", "#c6b2e8 #8a74b4", [76.7, 158.2, 10], "matte body", 13],
  [/\bA55/, "trio", "hole 2.4", "#4a5f8c #1f2c4c", [77.4, 161.1, 10], "matte silver key", 14],
  [/\bA5[67]/, "pillDark", "hole 2.2", "#aeb596 #6f775a", [77.5, 162.2, 10], "matte silver key", 15],

  [/Pixel 1\d Pro Fold/, "p9f", "fold 155.2 R", "#c9d2b4 #8f9b78", [77.1, 150.4, 9], "matte gold frost", 16],
  [/Pixel 9 Pro Fold/, "p9f", "fold 155.2 R", "#eae7dd #b9b5a8", [77.1, 150.2, 9], "matte body frost", 15],
  [/Pixel Fold/, "pf", "fold 158.7", "#5a5d5f #2a2c2e", [79.5, 139.7, 9], "shiny silver frost", 13],
  [/Pixel 10a/, "p9a", "hole 3", "#8f8cf0 #5a57ba", [73, 153.9, 13], "matte body frost", 16],
  [/Pixel 9a/, "p9a", "hole 3.2", "#c6c3f2 #8b88c4", [73.3, 154.7, 13], "matte body frost", 15],
  [/Pixel 1\d Pro XL/, "p10p", "hole 1.6", "#cfd3cf #969c98", [76.6, 162.8, 13], "shiny body frost", 16],
  [/Pixel 1\d Pro/, "p10p", "hole 1.6", "#b8c9b0 #7a8f74", [72, 152.8, 13], "shiny gold frost", 16],
  [/Pixel 1\d/, "p10", "hole 2", "#6f88dc #38499c", [72, 152.8, 13], "matte body", 16],
  [/Pixel 9 Pro XL/, "p9p", "hole 1.6", "#4a4e50 #1f2223", [76.6, 162.8, 13], "shiny body frost", 14],
  [/Pixel 9 Pro/, "p9p", "hole 1.6", "#f0d6d3 #c2a09c", [72, 152.8, 13], "shiny body frost", 14],
  [/Pixel 9/, "p9", "hole 2", "#f28bab #c0547c", [72, 152.8, 13], "matte body", 14],
  [/Pixel 8 Pro/, "p8p", "hole 1.6", "#acd3f0 #6d9bc0", [76.5, 162.6, 11], "shiny silver frost", 14],
  [/Pixel 8a/, "p7a", "hole 3.4", "#c3e6aa #84ad68", [72.7, 152.1, 13], "matte body frost", 14],
  [/Pixel 8/, "p7", "hole 2.4", "#efd2cb #c3a097", [70.8, 150.5, 11.5], "matte body", 14],
  [/Pixel 7 Pro/, "p7p", "hole .9", "#b1b29b #77795f", [76.6, 162.9, 8], "shiny gold", 13],
  [/Pixel 7a/, "p7a", "hole 3.4", "#c3dff2 #8cb0cb", [72.9, 152, 9], "matte body", 13],
  [/Pixel 7/, "p7", "hole 2.4", "#eceaa5 #bdba66", [73.2, 155.6, 9], "matte gold", 13],
  [/Pixel 6 Pro/, "p6p", "hole .9", "#f0d9a4 #cba963", [75.9, 163.9, 8], "shiny gold", 12],
  [/Pixel 6a/, "p6a", "hole 3", "#c6d3c5 #90a190", [71.8, 152.2, 8], "matte black", 12],
  [/Pixel 6/, "p6", "hole 2.6", "#f0a48f #c4705a", [74.8, 158.6, 8], "matte black", 12, "#f6b487"],
  [/Pixel 5a/, "p5", "holeL 2.8", "#4a5250 #22292a", [73.2, 154.9, 10], "matte body frost", 11],
  [/Pixel 5/, "p5", "holeL 2.4", "#c3d3c4 #8a9d8d", [70.4, 144.7, 11], "matte body frost", 11],
  [/Pixel 4a \(5G/, "p5", "holeL 3", "#f2f3f2 #c4c9cc", [74, 153.9, 10], "matte body frost", 11],
  [/Pixel 4a/, "p4a", "holeL 3", "#454952 #1b1d22", [69.4, 144, 10], "matte body frost", 10],
  [/Pixel 4/, "p4", "top 2.6", "#f9ab8c #cc7253", [68.8, 147.1, 10], "matte black", 10],
  [/Pixel( [23]a?)?( XL)?( +\||$)/, "p3", "top 3.4", "White", [68.2, 145.6, 9], "matte silver", 9],
  [/Pixel/, "p10", "hole 2", "#6f88dc #38499c", [72, 152.8, 13], "matte body", 16],
  [/Galaxy/, "trio", "hole 2", "#9bafc8 #52667f", [74, 158, 9.5], "matte body", 14],
];
// These cameras sit in the middle or across the back, so the back goes in front
const PHONE_TURNED = /^(s7|s8|s9p?|s10e?|n[89]|p[36-9]p?|p[67]a|p10p?|plateau|air|flip\d?)$/;

// Mix two hex colours: 0 is all a, 1 is all b
const phoneMix = (a, b, t) => "#" + [1, 3, 5].map(i => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - t) + parseInt(b.slice(i, i + 2), 16) * t).toString(16).padStart(2, "0")).join("");
// Short numbers keep the pictures small
const phoneNum = n => String(Math.round(n * 100) / 100);
const phoneRect = (x, y, w, h, r, fill, more = "") => `<rect x="${phoneNum(x)}" y="${phoneNum(y)}" width="${phoneNum(w)}" height="${phoneNum(h)}"${r ? ` rx="${phoneNum(r)}"` : ""} fill="${fill}"${more}/>`;

// Everything on the back except the body itself, in mm from its top left corner
function phoneCamera(kind, c) {
  const [name, ...extra] = kind.split(" "), has = word => extra.includes(word), N = phoneNum, R = phoneRect;
  const { w, h, r, id, light, deep } = c, mid = w / 2, dark = "#0c0e13", white = "#ffffff";
  const tint = t => phoneMix(light, white, t), rim = (col, width = .5) => ` stroke="${col}" stroke-width="${width}"`;
  const O = (x, y, size, fill, more = "") => `<circle cx="${N(x)}" cy="${N(y)}" r="${N(size)}" fill="${fill}"${more}/>`;
  const L = (x, y, size) => `<use href="#${id}l" transform="translate(${N(x)} ${N(y)}) scale(${N(size / 10)})"/>`;
  const F = (x, y, size = 2) => O(x, y, size, "#fff3d2", rim("#8d8672"));
  const D = (x, y, size = 1.8) => O(x, y, size, "#14171d");
  // A raised part: a soft shadow, the part, and a bright rim
  const B = (x, y, bw, bh, br, fill = tint(.2)) => R(x + .5, y + 1.2, bw, bh, br, "#000", ` fill-opacity=".22"`) + R(x, y, bw, bh, br, fill, rim(fill === dark ? "#565c67" : tint(.65), .7));
  const black = (x, y, bw, bh, br) => R(x, y, bw, bh, br, dark, rim("#565c67"));
  const sensor = (x, y, bw, bh) => R(x, y, bw, bh, 2, "#262a33", rim("#8d94a0", .6));
  const three = (x, y, size, step) => L(x, y, size) + L(x, y + step, size) + L(x, y + 2 * step, size);
  const topPart = (ph, fill) => `<path d="M1 ${ph}V${r}a${r - 1} ${r - 1} 0 0 1 ${r - 1}-${r - 1}h${N(w - 2 * r)}a${r - 1} ${r - 1} 0 0 1 ${r - 1} ${r - 1}V${ph}z" fill="${fill}"/>`;
  const line = (d, width, col) => `<path d="${d}" fill="none"${rim(col, width)}/>`;
  const finger = y => O(mid, y, 6.2, phoneMix(light, deep, .45), rim(tint(.3), .6));
  const hinge = () => R(0, h / 2 - .8, w, 1.6, 0, "#000", ` fill-opacity=".5"`) + R(0, h / 2 + .8, w, .7, 0, "#fff", ` fill-opacity=".4"`);
  // Samsung corner camera that runs into the frame
  const corner = (cw, ch) => `<path d="M${r} .4H${cw}V${ch - 8}a8 8 0 0 1-8 8H.4V${r}A${r - .4} ${r - .4} 0 0 1 ${r} .4z" fill="${c.tone || phoneMix(light, deep, .35)}"${rim(phoneMix(c.tone || light, white, .55), .8)}/>`;
  // Pixel bar from side to side, black glass or metal
  const metal = phoneMix(c.metal, white, .15);
  const bar = (y, bh, fill) => R(0, y + bh, w, 1.5, 0, "#000", ` fill-opacity=".22"`) + R(-.4, y, w + .8, bh, .8, fill) + R(-.4, y, w + .8, .8, 0, "#fff", ` fill-opacity=".55"`);
  const oval = () => B(5.6, 16.6, w - 11.2, 24, 12, metal);
  // Antenna line of the iPhone 7, along the round ends
  const band = () => line([0, 1].map(e => { const y = v => N(e ? h - v : v); return `M1 ${y(14)}Q1.6 ${y(3)} 13 ${y(2.6)}H${N(w - 13)}Q${N(w - 1.6)} ${y(3)} ${N(w - 1)} ${y(14)}`; }).join(""), 1.2, tint(.16));

  // Finishes of the Galaxy A backs
  const finish = has("facets") ? `<path d="M1 74L${w - 1} 34V78L1 122z" fill="#fff" fill-opacity=".22"/><path d="M1 122L${w - 1} 78V${h - 14}L${mid} 100z" fill="#000" fill-opacity=".12"/>`
    : has("haze") ? `<path d="M1 ${N(h * .5)}Q${mid} ${N(h * .4)} ${w - 1} ${N(h * .66)}V${N(h * .9)}Q${mid} ${N(h * .6)} 1 ${N(h * .72)}z" fill="#ffb8ea" fill-opacity=".3"/><path d="M1 ${N(h * .72)}Q${mid} ${N(h * .6)} ${w - 1} ${N(h * .9)}V${h - 12}Q${mid} ${N(h * .8)} 1 ${N(h * .88)}z" fill="#9cecff" fill-opacity=".32"/>`
    : has("ribs") || has("lines") ? line(Array.from({ length: has("ribs") ? 6 : 12 }, (_, i) => `M${N(w * (i + 1) / (has("ribs") ? 7 : 13))} 2V${N(h - 2)}`).join(""), .7, has("ribs") ? tint(.45) : phoneMix(light, deep, .4)) : "";

  const draw = {
    i5: () => topPart(14, tint(.6)) + `<g transform="rotate(180 ${mid} ${h / 2})">${topPart(12, tint(.4))}</g>` + L(9.5, 8, 3.9) + D(15.6, 8, .8) + R(18.4, 5.6, 3, 4.8, 1.5, "#fff3d2", rim("#8d8672")),
    i6: () => line(`M1 15.5H${w - 1}M1 ${N(h - 15.5)}H${w - 1}`, 1.5, tint(.5)) + L(10.5, 8.5, 4.5) + D(16.8, 8.5, .8) + F(21, 8.5),
    i7: () => band() + draw.i8(),
    i8: () => L(12, 12, 5.8) + D(20, 12, .8) + F(24.6, 12),
    i7p: () => band() + draw.i8p(),
    i8p: () => B(5.5, 5.8, 27, 12.4, 6.2) + L(12, 12, 5) + L(26, 12, 5) + F(38.5, 12),
    xr: () => L(13, 13.5, 6.8) + D(13, 23.4, .8) + F(13, 27.6),
    x: () => B(5.6, 6, 12.6, 28.6, 6.3) + L(11.9, 12.4, 5.1) + F(11.9, 20.3, 1.8) + L(11.9, 28.2, 5.1),
    sq2: () => B(4.8, 4.8, 28.5, 28.5, 8) + L(12.6, 12.4, 6) + L(12.6, 25.8, 6) + F(26.4, 19, 2.2) + D(26.4, 11.5, .8),
    diag: () => B(4.8, 4.8, 29.5, 29.5, 8) + L(12.9, 12.9, 6.4) + L(26, 26, 6.4) + F(26.6, 12.4, 2.2) + D(12.4, 26.6, .8),
    pro: () => { const s = +extra[0], q = +extra[1], at = t => 5 + s * t; return B(5, 5, s, s, s * .27) + L(at(.28), at(.28), q) + L(at(.28), at(.72), q) + L(at(.73), at(.5), q) + F(at(.76), at(.15), s * .055) + D(at(.76), at(.86), s * .055); },
    i16e: () => L(13.5, 13.5, 7.2) + D(23.6, 13.5, .8) + F(28.4, 13.5, 2.2),
    ipill: () => B(5.6, 5.6, 17.4, 34.4, 8.7) + L(14.3, 14.3, 7) + L(14.3, 31.3, 7) + F(29.5, 22.8, 2.2) + D(29.5, 17, .8),
    plateau: () => R(7, 49, w - 14, h - 60, 8, tint(.14), rim(deep, .4)) + B(3, 3, w - 6, 39, 11, tint(.1)) + L(14.5, 13, 7.6) + L(14.5, 31.6, 7.6) + L(31, 22.3, 7.6) + F(w - 12, 12, 2.4) + D(w - 12, 33, 2.4) + D(w - 12, 22.4, .8),
    air: () => B(3, 3.4, w - 6, 22, 11) + L(15, 14.4, 8) + F(w - 14, 14.4, 2.3) + D(w - 21, 14.4, .8),

    s7: () => B(mid - 8, 9, 16, 16, 4, phoneMix(light, "#000000", .35)) + L(mid, 17, 6.4) + F(mid + 14, 14.6) + D(mid + 14, 19.8, 1.6),
    s8: () => B(mid - 16, 12, 33, 13.5, 3.2, dark) + F(mid - 11.5, 16.4) + L(mid, 18.7, 5.8) + sensor(mid + 8, 13.4, 7.2, 10.8),
    s9: () => B(mid - 6.8, 11, 13.6, 25.6, 4, dark) + L(mid, 18, 5.6) + sensor(mid - 4.6, 26.2, 9.2, 8.2) + F(mid + 12, 15.8) + D(mid + 12, 20.8, 1.6),
    s9p: () => B(mid - 6.8, 11, 13.6, 38.4, 4, dark) + L(mid, 18, 5.6) + L(mid, 30.4, 5.6) + sensor(mid - 4.6, 38.6, 9.2, 8.4) + F(mid + 12, 15.8) + D(mid + 12, 20.8, 1.6),
    n8: () => B(mid - 25, 13, 50, 14, 3, dark) + L(mid - 17.5, 20, 5.7) + L(mid - 4, 20, 5.7) + F(mid + 6.4, 18) + sensor(mid + 13, 14.6, 8, 10.8),
    n9: () => B(mid - 20, 12, 40, 14, 3, dark) + L(mid - 12.5, 19, 5.7) + L(mid + 1, 19, 5.7) + F(mid + 12.4, 17) + sensor(mid - 6.5, 29, 13, 6),
    s10e: () => B(mid - 18.5, 11.5, 37, 14, 6, dark) + L(mid - 10.8, 18.5, 5.6) + L(mid + 2, 18.5, 5.6) + F(mid + 12.8, 18.5),
    s10: () => B(mid - 25, 11.5, 50, 14, 6, dark) + L(mid - 17.4, 18.5, 5.4) + L(mid - 5.3, 18.5, 5.4) + L(mid + 6.8, 18.5, 5.4) + F(mid + 18, 16) + (has("tof") ? O(mid + 18, 21.4, 2.2, "#3a4152") : ""),
    n10: () => black(5.5, 6, 15, 43, 7.5) + three(13, 13.6, 5.7, 13.8) + F(26.4, 13) + (has("tof") ? D(26.4, 20.5, 2.2) + D(26.4, 27, 2.2) : ""),
    s20: () => (has("big") ? B(6, 6, 22, 44, 7) + three(14.4, 14.2, 6, 13.8) + F(24, 12.4) : B(6, 6, 20.5, 39, 6.5, dark) + three(13.4, 13.4, 5.2, 12.2) + F(22.3, 12.4)) + (has("tof") ? O(22.3, 25.6, 2.2, "#3a4152") : ""),
    u20: () => B(6, 6, 31, 53, 7.5, dark) + L(15.8, 16, 7.4) + L(15.8, 33, 7.4) + sensor(9.8, 44.2, 12, 10.4) + R(12.6, 46.6, 6.4, 5.6, 1.2, "url(#ppLens)") + F(30.4, 14) + O(30.4, 24.6, 2.8, "#3a4152"),
    u20n: () => B(5, 5.5, 33, 58, 5, phoneMix(light, deep, .25)) + three(15, 16, 7.8, 18.3) + F(30.6, 16) + D(30.6, 25.4, 2.6) + D(30.6, 52.6, 1.6),
    contour: () => corner(24, 51) + three(12.8, 12.6, 5.6, 14.4) + F(30.4, 13),
    contourU: () => corner(38, 55) + three(13, 13.4, 6.4, 15.6) + D(29.4, 11) + L(29.4, 21, 4.8) + L(29.4, 35.4, 4.8) + F(29.4, 46),
    trio: () => three(13.4, 14.4, has("haze") ? 6.1 : 6.6, 17) + F(27.4, 14.4),
    ultra: () => three(13.8, 15, 7.5, 18.4) + F(31, 13.6) + L(31, 24, 5.1) + D(31, 33.4) + L(31, 42.8, 5.1),
    ultra26: () => B(4.6, 5, 18.6, 56, 9.3) + three(13.9, 14.4, 7.1, 18.6) + F(31, 13.6) + L(31, 24, 5.1) + D(31, 33.4) + L(31, 42.8, 5.1),
    edge: () => B(5.4, 5.6, 16.6, 35, 8.3) + L(13.7, 14, 6.3) + L(13.7, 32.2, 6.3) + F(28, 14),
    pill: () => { const s = has("slim") ? 12.4 : 15.6; return B(5.6, 6, s, s * 2.95, s / 2) + three(5.6 + s / 2, 6 + s * .53, s * .4, s * .945) + F(s + 11, 13.4); },
    pillDark: () => black(6, 6.4, 16.4, 47, 8.2) + three(14.2, 14.6, 5.9, 15.3) + F(28.4, 14.6),
    duo: () => L(13.4, 15, 6.6) + L(13.4, 32, 6.6) + F(27.4, 15),
    quadOpen: () => three(13.2, 14.4, 6, 15.4) + L(27, 29.8, 3.6) + F(27, 14.4),
    quad: () => { const flat = has("blend"); return B(5.4, 5.6, 30, 45, 7.5, flat ? tint(.05) : tint(.25)) + (flat ? three(14, 14, 5.4, 14) + L(28, 24.4, 3.4) : L(14, 13, 4.7) + L(14, 27, 6.4) + L(14, 41.8, 4.7)) + L(28, 36, 3.4) + F(28, 14); },
    quadL: () => black(6, 6, 31, 41, 7) + L(14.4, 14, 5.4) + L(14.4, 26.6, 5.4) + L(14.4, 39.2, 4.4) + L(28.6, 39.2, 4) + F(28.6, 13.6),

    flip: () => hinge() + black(6, 7, 39, 12.6, 3.4) + L(12.6, 13.3, 4.9) + L(24.2, 13.3, 4.9) + F(32, 13.3, 1.6) + R(35.8, 9.6, 7.2, 7.4, 1.2, "url(#ppCover)"),
    flip3: () => topPart(40, dark) + hinge() + L(11.6, 13, 5.5) + L(11.6, 27, 5.5) + F(20.6, 20, 1.6) + R(25.6, 8.6, w - 32, 23.6, 2.6, `url(#${id}s)`),
    flip5: () => hinge() + `<path d="M12 5h${N(w - 24)}a6 6 0 0 1 6 6V68a6 6 0 0 1-6 6H38q-3 0-4.8-2.2T28.400 70H12a6 6 0 0 1-6-6V11a6 6 0 0 1 6-6z" fill="url(#${id}s)" stroke="${dark}" stroke-width="2.4"/>` + L(15.4, 14.8, 6.3) + L(31, 14.8, 6.3) + F(41, 14.8, 1.8),
    flip7: () => hinge() + R(2.6, 2.6, w - 5.2, 77, 7.6, `url(#${id}s)`, rim(dark, 2)) + L(14.4, 14.4, 6.8) + L(31.4, 14.4, 6.8) + F(42, 14.4, 1.8),

    p3: () => topPart(37, tint(.7)) + R(1, 37, w - 2, .7, 0, "#000", ` fill-opacity=".14"`) + L(12.6, 11.4, 5) + F(22.4, 11.4) + finger(48),
    p4: () => black(5.4, 5.4, 26, 26, 7) + L(11.8, 18.4, 4.7) + L(25, 18.4, 4.7) + O(18.4, 10.8, 1.5, "#3a4152") + F(18.4, 26, 1.8),
    p4a: () => black(5.6, 5.6, 19.6, 19.6, 6) + L(12.2, 12.2, 4.6) + F(20, 20) + finger(41),
    p5: () => black(5.6, 5.6, 24.6, 24.6, 7) + L(12.2, 20, 4.7) + L(23.6, 20, 4.7) + F(17.9, 11) + finger(45),
    p6: () => topPart(24, c.tone || tint(.35)) + bar(23, 20, dark) + L(14, 33, 5.2) + L(28, 33, 5.2) + F(w - 13, 33),
    p6p: () => topPart(24, tint(.4)) + bar(23, 20, dark) + L(14, 33, 5.2) + L(27.4, 33, 5.2) + sensor(35.6, 28.6, 11.4, 8.8) + R(38.2, 30.4, 6.2, 5.2, 1.4, "url(#ppLens)") + F(w - 12, 33),
    p6a: () => topPart(22, tint(.4)) + bar(21, 14, dark) + L(13.4, 28, 4.6) + L(25.4, 28, 4.6) + F(w - 13, 28),
    p7: () => bar(20.5, 18, metal) + black(9.6, 23.4, 29, 12.2, 6.1) + L(16.2, 29.5, 4.8) + L(32, 29.5, 4.8) + F(w - 14, 29.5),
    p7a: () => bar(20.5, 14.6, tint(.2)) + black(10, 22.4, 25.6, 10.8, 5.4) + L(15.8, 27.8, 4.3) + L(29.8, 27.8, 4.3) + F(w - 14, 27.8),
    p7p: () => bar(20.5, 19, metal) + black(8, 23.7, 28, 12.6, 6.3) + L(14.6, 30, 5) + L(29.4, 30, 5) + black(40.4, 23.7, 12.6, 12.6, 6.3) + L(46.7, 30, 5) + F(w - 12.5, 30),
    p8p: () => bar(20.5, 20, metal) + black(7.6, 23.9, 45, 13.2, 6.6) + L(14.6, 30.5, 5.3) + L(30, 30.5, 5.3) + L(45.4, 30.5, 5.3) + F(w - 12.5, 26.8) + D(w - 12.5, 34, 2.2),
    // The oval of the Pixel 9 and newer: a metal rim round black glass
    p9: () => oval() + black(8.4, 19.4, 37, 18.4, 9.2) + L(18, 28.6, 6.5) + L(35.8, 28.6, 6.5) + F(w - 17, 28.6, 2.2),
    p9p: () => oval() + black(8.4, 19.4, w - 28, 18.4, 9.2) + L(17.4, 28.6, 6) + L((w - 11.2) / 2, 28.6, 6) + L(w - 28.6, 28.6, 6) + F(w - 13.4, 25) + D(w - 13.4, 32.4, 2),
    p10: () => oval() + black(7.4, 18.4, w - 14.8, 20.4, 10.2) + L(17.4, 28.6, 6.3) + L(33, 28.6, 5.4) + L(46.4, 28.6, 4.4) + F(w - 15.2, 28.6),
    p10p: () => oval() + black(7.4, 18.4, w - 14.8, 20.4, 10.2) + L(17.4, 28.6, 6.5) + L(32.8, 28.6, 6.5) + L(48.2, 28.6, 6.5) + F(w - 13.4, 25.6, 1.8) + O(w - 13.4, 32, 1.8, "#3a4152"),
    p9a: () => black(7, 14.5, 30, 14, 7) + L(14.2, 21.5, 5.3) + L(29.8, 21.5, 5.3) + F(43.4, 21.5),
    p9f: () => B(5.6, 6, 38, 31, 8, tint(.25)) + [14.5, 28.5].map(y => black(8.2, y - 6.1, 32.8, 12.2, 6.1) + L(14.8, y, 4.7) + L(27.6, y, 4.7)).join("") + F(36.6, 14.5, 1.7) + O(36.6, 28.5, 1.6, "#3a4152"),
    pf: () => B(4, 14, w - 8, 19, 7, metal) + black(8, 17, 45, 13, 6.5) + L(15, 23.5, 5) + L(29.6, 23.5, 5) + L(45, 23.5, 5) + F(w - 14, 23.5),
  };
  return finish + draw[name]();
}

// Wallpapers by main version: own abstract shapes in the mood of that version, on a 100 x 216 sheet.
// Each is [background colours from top to bottom, then colour, strength and path of every shape].
const PHONE_WALLS = {
  iOS: {
    11: ["#0c2350 #2a74ba #a5dce8", "#fff .16 M0 128Q32 100 62 128T100 118V216H0z", "#fff .2 M0 160Q30 136 58 160T100 148V216H0z"],
    12: ["#0e1322 #1f2647 #0b0e19", "#ff8a3c .9 M-10 120Q30 50 110 60V92Q40 88-10 160z", "#e6386d .85 M-10 150Q36 86 110 92V124Q46 116-10 192z", "#23b5c8 .85 M-10 190Q44 116 110 124V160Q54 150-10 226z"],
    13: ["#070a18 #14234f #05060d", "#2d62f0 .85 M0 40Q60 70 40 128T100 216H64Q-10 170 8 120T0 74z", "#ee3f52 .85 M100 20Q40 60 62 112T30 216H62Q104 160 88 112T100 66z"],
    14: ["#f5b28c #dd5b52 #2a3c86", "#ffd9a8 .75 M0 0H100V36Q50 40 0 92z", "#35a0dc .9 M100 78Q40 100 0 170V216H34Q50 140 100 122z", "#1d2a6a .8 M100 122Q50 140 34 216H100z"],
    15: ["#cfe8f8 #5f93e6 #2b3d9e", "#ff9fb5 .85 M0 60Q50 40 100 84V122Q50 84 0 104z", "#ffd08a .8 M0 104Q50 84 100 122V146Q50 118 0 130z", "#1f2f8a .75 M0 168Q50 132 100 178V216H0z"],
    16: ["#fbdc74 #f39c52 #d9573f", "#3a69d6 .95 M100 70A62 62 0 0 0 38 132Q38 180 74 216H100z", "#8fc4f7 .9 M100 100A40 40 0 0 0 62 142Q64 172 100 190z", "#fff .3 M0 0H64Q20 30 0 84z"],
    17: ["#fbd0c4 #ea7fa8 #6a45b0", "#fff .3 M-10 70Q50 20 110 62V96Q50 58-10 108z", "#ff9d6c .75 M-10 108Q50 58 110 96V134Q50 98-10 148z", "#8a4fd0 .75 M-10 148Q50 98 110 134V220H-10z"],
    18: ["#fdeb9c #f49ab8 #7a55e6", "#fff .4 M-10 216A60 150 0 0 1 110 216z", "#ffb35c .75 M8 216A42 112 0 0 1 92 216z", "#6d4df0 .85 M26 216A24 72 0 0 1 74 216z"],
    26: ["#dff1fd #69b0f2 #1c50c2", "#fff .38 M-10 96C30 40 60 130 110 60V104C64 160 30 84-10 140z", "#0f3fb4 .45 M-10 140C30 84 64 160 110 104V150C64 196 30 130-10 184z", "#bfe6ff .5 M-10 184C30 130 64 196 110 150V162C64 206 30 142-10 196z"],
    27: ["#f7e6bd #dba860 #8a5a2e", "#fff1cf .7 M0 216Q-4 120 70 60 74 150 0 216z", "#c9863a .75 M0 216Q30 120 104 92 92 176 0 216z", "#4a7f80 .8 M0 216Q50 150 110 140V216z"],
  },
  Android: {
    7: ["#0d4a5e #1d95a0 #f3bd70", "#0b3b4c .75 M0 150L34 104 60 140 78 118 100 146V216H0z", "#08293a .8 M0 184L26 156 58 186 82 164 100 180V216H0z"],
    8: ["#101c4c #3f58b4 #f29a78", "#fff .9 M70 52a11 11 0 1 0 .1 0z", "#1c2a68 .8 M0 146Q30 120 56 146T100 136V216H0z", "#0d1642 .85 M0 180Q34 156 64 178T100 172V216H0z"],
    9: ["#fbdfe6 #cdbbf2 #86a9f5", "#fff .35 M50 28a80 80 0 1 0 .1 0z", "#ff9db0 .5 M50 56a52 52 0 1 0 .1 0z", "#5b7df0 .75 M50 82a26 26 0 1 0 .1 0z"],
    10: ["#0f1418 #17343a #0e1a1f", "#2fae9c .9 M0 120Q40 76 100 116V150Q46 112 0 160z", "#f2a45e .9 M0 160Q46 112 100 150V178Q50 146 0 194z", "#e9e2d0 .85 M0 194Q50 146 100 178V216H0z"],
    11: ["#10243c #1f5464 #3a8d86", "#f08c68 .95 M100 58A50 50 0 0 0 100 158z", "#f6d7a0 .9 M0 132A40 40 0 0 1 0 212z", "#0c1a30 .55 M0 0H60Q50 60 0 80z"],
    12: ["#e6ebfd #c0ccf6 #95a5ea", "#6f83dc .85 M70 34C92 20 116 50 100 72 122 90 96 120 74 106 56 128 24 106 38 82 18 62 48 26 70 34z", "#f6c9b4 .95 M22 134C40 122 60 142 50 160 64 176 44 198 24 186 6 200-16 180-6 162-18 142 6 122 22 134z"],
    13: ["#e2f4ea #9ad0bb #3d8580", "#1f6468 .85 M100 40A44 44 0 0 0 100 128z", "#f4dc8c .9 M0 96H34A32 32 0 0 1 34 160H0z", "#fff .4 M60 150a28 28 0 1 0 .1 0z"],
    14: ["#130f33 #46379a #c793f2", "#f7d3a6 .95 M66 56a19 19 0 1 0 .1 0z", "#2a2070 .8 M0 140Q50 96 100 140V216H0z", "#0f0b2e .75 M0 180Q50 140 100 180V216H0z"],
    15: ["#07181f #14504f #2f8f78", "#c4e86e .9 M0 74Q58 74 72 150 14 146 0 74z", "#6fc79a .8 M100 104Q44 112 34 188 92 176 100 104z", "#0b2b33 .8 M0 172Q50 148 100 188V216H0z"],
    16: ["#f8d3e8 #c07cec #4a30b0", "#ff8f6b .85 M-10 60C30 30 40 110 74 84S110 60 110 60V104C80 140 40 150-10 104z", "#2f1e8c .7 M-10 150C24 116 50 190 110 142V216H-10z"],
    17: ["#0c2a24 #2c7a5e #d8efb4", "#f3f7d4 .85 M100 30A74 74 0 0 0 26 104H100z", "#57c08f .8 M26 104A74 74 0 0 0 100 178V104z", "#0a2320 .7 M0 130A86 86 0 0 1 86 216H0z"],
  },
};

let phonePicCount = 0;

function phonePic(name, look = {}) {
  name = String(name || ""); look = look || {};
  const row = PHONE_LOOKS.find(l => l[0].test(name)) || [null, "trio", "hole 2", "#7fa3a9 #3d5f67", [74, 158, 9.5], "matte body", 14];
  const [, camera, front, own, [w, h, r], frame, firstOs, tone] = row, N = phoneNum, R = phoneRect, mix = phoneMix, white = "#ffffff", ink = "#000000";
  const [kind, border, side] = front.split(" "), fold = kind === "fold", flip = camera.startsWith("flip"), thick = camera.includes("thick");
  const apple = /iPhone/.test(name), id = "pp" + (++phonePicCount), is = word => frame.split(" ").includes(word), frost = is("frost");
  const chosen = Object.keys(PHONE_COLORS).includes(look.color) ? look.color : "";
  const [light, deep] = (PHONE_COLORS[chosen || own] || own).split(" ");
  const metal = is("silver") ? "#c3c8d0" : is("gold") ? (chosen ? mix(light, "#d8c3a0", .4) : "#d9bd94") : is("black") ? "#4a4e57" : mix(light, deep, .3);
  const stops = list => list.map((c, i) => `<stop offset="${N(i / (list.length - 1))}" stop-color="${c}"/>`).join("");
  const steel = is("shiny") ? [mix(metal, white, .75), mix(metal, ink, .3), mix(metal, white, .6), mix(metal, ink, .25), mix(metal, white, .7)]
    : [mix(metal, white, .45), mix(metal, ink, .12), mix(metal, white, .25)];

  // Buttons on the front view as [right side?, top, length]. The back shows them the other way round
  const old = /^(oval|tall)$|R$/.test(kind), bump = is("key") ? 1 : 0, at = h / 155;
  const keys = apple ? [[0, 26, 6], [0, 37, 11], [0, 51, 11], [1, 40, 17]] : /Pixel/.test(name) ? [[1, 44, 11], [1, 61, 21]] : old ? [[0, 32, 22], [0, 60, 10], [1, 46, 13]] : [[1, 37, 23], [1, 66, 13]];
  const shell = (bw, back) => (bump ? R(back ? -1.1 : bw - 2, 32 * at, 3.1, 52 * at, 1.5, `url(#${id}f)`) : "")
    + keys.map(([right, y, len]) => R(!!right === back ? -1 - bump : bw - 1 + bump, y * at, 2, len, .8, mix(metal, ink, .25))).join("") + R(0, 0, bw, h, r, `url(#${id}f)`);

  const e = 1.1, inner = (fill, more) => R(e, e, w - 2 * e, h - 2 * e, r - e, fill, more);
  const back = shell(w, true) + inner(`url(#${id}b)`, ` stroke="${mix(light, white, frost ? .3 : .65)}" stroke-width=".5"`) + inner(`url(#${id}g)`)
    + phoneCamera(camera, { w, h, r, id, light, deep, metal, tone: chosen ? "" : tone });

  // The front: border widths, then what is cut out of the screen
  const fw = fold ? +border : w, b = fold ? 2.6 : +border + e, plain = Math.max(b, 2.2), mid = fw / 2, button = kind === "home" || kind === "oval";
  const top = { home: h * .127, oval: h * .103, tall: 7.6, top: 9.5 }[kind] || plain;
  const foot = button ? top : { tall: 7.4, top: 6, drop: 6.4 }[kind] || (/\bA\d\d/.test(name) ? b + 1.4 : plain);
  const sw = fw - 2 * b, sh = h - top - foot, sr = button ? .6 : kind === "tall" ? 4 : Math.max(1.2, r - b + .3);
  const hole = (x, q = 2.1) => `<circle cx="${N(x)}" cy="${N(top + 4.6)}" r="${q}" fill="#050609"/>`;
  // Light iPhones up to the 8 had a white front
  const pale = /^i[5-8]/.test(camera) && !/SE \([23]/.test(name) && parseInt(light.slice(3, 5), 16) > 185;
  const speaker = y => R(mid - 5.5, y, 11, 1.6, .8, pale ? "#9aa0aa" : "#474d58"), nw = /iPhone 1[3-7]/.test(name) ? 13 : 17;
  const cut = {
    home: () => speaker(top / 2) + `<circle cx="${mid}" cy="${N(h - foot / 2)}" r="5.3" fill="${pale ? "#f4f5f6" : "#0b0d12"}" stroke="${pale ? metal : "#8d94a0"}" stroke-width=".9"/>`,
    oval: () => speaker(top / 2) + R(mid - 9, h - foot / 2 - 3, 18, 6, 3, "#15181e", ` stroke="#8d94a0" stroke-width=".8"`),
    tall: () => speaker(3.3), top: () => speaker(4.4),
    notch: () => `<path d="M${N(mid - nw - 2)} ${N(top - .5)}h${2 * nw + 4}q-2 .2-2 2.2 0 3.8-3.6 3.8H${N(mid - nw + 3.6)}q-3.6 0-3.6-3.8 0-2-2-2.2z" fill="#07090d"/>`,
    island: () => R(mid - 10, top + 2.6, 20, 5.8, 2.9, "#050609"),
    drop: () => `<path d="M${N(mid - 6)} ${N(top - .3)}h12q-2.8.2-3.4 2.8-.6 2.6-2.6 2.6t-2.6-2.6q-.6-2.6-3.4-2.8z" fill="#07090d"/>`,
    hole: () => hole(mid), holeR: () => hole(fw - b - 6.5, 2.4), holeL: () => hole(b + 6.5, 2.4),
    pillR: () => R(fw - b - 16, top + 2, 13, 5.2, 2.6, "#050609"),
    fold: () => side ? hole(fw * .75) : "",
  }[kind]();

  // Wallpaper: the version on the phone, or the one the model came with
  const os = String(look.os || ""), walls = PHONE_WALLS[/ios/i.test(os) || apple && !/android/i.test(os) ? "iOS" : "Android"];
  const version = +(/\d+/.exec(os) || [firstOs])[0], known = Object.keys(walls).map(Number);
  const [tones, ...shapes] = walls[known.filter(v => v <= version).pop() || known[0]], fit = Math.max(sw / 100, sh / 216);
  const wall = `<g clip-path="url(#${id}c)">${R(b, top, sw, sh, 0, `url(#${id}s)`)}<g transform="translate(${N(b + (sw - 100 * fit) / 2)} ${N(top + (sh - 216 * fit) / 2)}) scale(${N(fit)})">`
    + shapes.map(s => { const [fill, see, ...d] = s.split(" "); return `<path fill="${fill}" fill-opacity="${see}" d="${d.join(" ")}"/>`; }).join("") + `</g></g>`;
  const sheen = `<path d="M${N(b + sr)} ${N(top)}h${N(sw * .5)}L${N(b)} ${N(top + sh * .5)}V${N(top + sr)}a${N(sr)} ${N(sr)} 0 0 1 ${N(sr)}-${N(sr)}z" fill="url(#ppGlare)"/>`;
  const crease = fold ? R(mid - 9, top, 18, sh, 0, `url(#${id}h)`) + [0, h - e].map(y => R(mid - 5, y, 10, e, 0, "#000", ` fill-opacity=".55"`)).join("")
    : flip ? R(b, h / 2 - .5, sw, 1, 0, "#000", ` fill-opacity=".22"`) + R(b, h / 2 + .5, sw, .7, 0, "#fff", ` fill-opacity=".25"`) : "";
  const homeBar = button || kind === "tall" ? "" : R(mid - 11, h - foot - 4, 22, 1.3, .6, "#fff", ` fill-opacity=".85"`);
  const face = shell(fw, false) + R(.9, .9, fw - 1.8, h - 1.8, r - .9, pale ? "#f7f8f9" : "#07090d") + wall + crease + sheen + cut + homeBar;

  // S Pen of the Note and the newer Ultras, standing in front of the back
  const turned = PHONE_TURNED.test(camera.split(" ")[0]);
  const ptone = /Note ?9/.test(name) && !chosen ? "#f2cf45" : mix(metal, deep, .8);
  const pen = is("pen") ? `<g transform="translate(${N(w * (turned ? .72 : .47))} ${N(h - 98)})">` + R(-1, 1, 8.2, 100, 2, "#000", ` fill-opacity=".25"`) + R(1.3, -3, 3.6, 5, 1, mix(ptone, white, .3))
    + R(0, 0, 6.2, 94, 1.6, ptone, ` stroke="${mix(ptone, white, .45)}" stroke-width=".6"`) + R(1.2, 2, 1.3, 88, .6, "#fff", ` fill-opacity=".4"`) + R(1.9, 66, 2.4, 11, 1.2, mix(ptone, ink, .35))
    + `<path d="M.8 94h4.6L3.7 101H2.5z" fill="${mix(ptone, ink, .3)}"/></g>` : "";

  // Place both views on the 84 x 114 sheet. Small phones are drawn a little larger than true size
  const dx = fold ? 27 : w * .68, dy = fold ? 34 : 12, wide = dx + fw;
  const scale = Math.min((flip ? .645 : .612) * Math.pow(165 / h, .4), 82 / wide);
  const shade = bw => R(-2.2, 1.5, bw + 2, h, r, "#000", ` fill-opacity=".28"`);
  const behind = turned ? face : back + pen, before = turned ? shade(w) + back + pen : shade(fw) + face;
  const grad = (part, to, inside) => `<linearGradient id="${id}${part}" x1="0" y1="0" ${to}>${inside}</linearGradient>`;
  const fade = (tint, list) => list.map(([o, see]) => `<stop offset="${o}" stop-color="${tint}" stop-opacity="${see}"/>`).join("");
  // Glass gets a clear band of light, matte backs only a soft one
  const gloss = frost ? [[0, .4], [.45, 0], [1, .06]] : [[0, .5], [.26, .12], [.27, 0], [.5, 0], [.51, .26], [.68, .08], [.69, 0], [1, .1]];
  return `<svg class="phone-pic" viewBox="0 0 84 114" aria-hidden="true"><defs>`
    + grad("b", `x2=".8" y2="1"`, stops([light, deep])) + grad("f", `x2="1" y2="1"`, stops(steel)) + grad("s", `x2=".25" y2="1"`, stops(tones.split(" "))) + grad("g", `x2="1" y2=".7"`, fade("#fff", gloss))
    + (fold ? grad("h", `x2="1" y2="0"`, fade("#000", [[0, 0], [.49, .38]]) + fade("#fff", [[.51, .32], [1, 0]])) : "")
    + `<clipPath id="${id}c">${R(b, top, sw, sh, sr, "#000")}</clipPath>`
    + `<g id="${id}l"><circle r="10" fill="${thick ? "#23262d" : mix(metal, white, .5)}" stroke="#000" stroke-opacity=".35" stroke-width=".6"/><circle r="${thick ? 7.4 : 8.3}" fill="#07090d"/><circle r="4.8" fill="url(#ppLens)"/><circle cx="-2.6" cy="-3" r="1.3" fill="#fff" fill-opacity=".8"/></g></defs>`
    + `<g transform="translate(${N(42 - wide * scale / 2)} ${N(57 - (dy + h) * scale / 2)}) scale(${scale.toFixed(4)})"><g>${behind}</g><g transform="translate(${N(dx)} ${dy})">${before}</g></g></svg>`;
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
