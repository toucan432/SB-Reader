// Pictures of phones: own drawings, no photos.
// phonePic(name, look) returns the SVG text for a phone, for example "iPhone 13" or "Galaxy S24 Ultra".
// look.color is a color of that phone ("Sierra Blue") or a plain name from PHONE_COLORS. look.os, for example "iOS 18.1" or "Android 15", picks the
// background on the screen: every system version has its own, so an old one can be told from a new one.
// Everything is drawn in real millimetres, from the measurements of each phone.

// Plain color names, as the program reads them from the phone
const PHONE_COLORS = {
  Black: "#26282c", Gray: "#7b7f86", White: "#f1f1ee", Silver: "#d3d6da", Blue: "#4a7fc0", "Light blue": "#b5d3ea",
  Navy: "#2b3a5c", Green: "#5f8a73", "Light green": "#c3dfc9", Mint: "#bfe3d2", Olive: "#7f8566", Lavender: "#cdbfe3", Violet: "#7a659f",
  Pink: "#f0c6cf", Red: "#b8202f", Burgundy: "#5e1f2f", Gold: "#ecd3b0", "Rose gold": "#e6c3bb", Orange: "#ee7c35",
  Yellow: "#f1d975", Cream: "#efe7d5", Bronze: "#b98a72", Titanium: "#b3ada3", Coral: "#ff7a64",
};

// The colors every model was sold in, by their own names. First match wins, so "S23 Ultra" is before "S23".
// Behind the color code: the plain color the phone itself may report for it, where that can only mean this one.
const PHONE_MODEL_COLORS = [
  ["iPhone 5", "Space Gray #8e8f94 Gray, Silver #e3e4e5 Silver, Gold #d9c4a3 Gold"],
  ["iPhone SE \\(1|iPhone 6s", "Space Gray #afafaf Gray, Silver #e4e4e4 Silver, Rose Gold #e6c7c2 Rose gold, Gold #f5ddc5 Gold"],
  ["iPhone 6", "Space Gray #a9abb0 Gray, Silver #dfe0e2 Silver, Gold #e4d0b4 Gold"],
  ["iPhone 7", "Black #2b2c30 Black, Jet Black #0c0c0e, Silver #dfe0e2 White, Gold #ecd5bb, Rose Gold #e6c3bb, Product Red #b0142a Red"],
  ["iPhone 8", "Space Gray #3a3b3f Black, Silver #ecebe8 White, Gold #f0dccd, Product Red #a8101f Red"],
  ["iPhone SE \\(2", "White #fafafa White, Black #3c4042 Black, Product Red #bf0013 Red"],
  ["iPhone SE \\(3", "Midnight #232a31 Black, Starlight #faf6f2 White, Product Red #bf0013 Red"],
  ["iPhone XR", "Black #2a2b2e Black, White #f3f3f1 White, Blue #4fa3d1 Blue, Yellow #f9d045 Yellow, Coral #ff6e5a Coral, Product Red #b41325 Red"],
  ["iPhone XS", "Space Gray #3b3b3d Black, Silver #ecebe7 White, Gold #f4d3b4"],
  ["iPhone X", "Silver #f2f1eb White, Space Gray #262529 Black"],
  ["iPhone 11 Pro", "Midnight Green #4e5851, Space Gray #535150 Black, Silver #ebebe3 White, Gold #fad7bd"],
  ["iPhone 11", "Purple #d1cdda, Yellow #ffe681, Green #aee1cd, Black #1f2020 Black, White #f9f6ef White, Product Red #ba0c2e Red"],
  ["iPhone 12 Pro", "Pacific Blue #2e4755, Graphite #52514d Black, Silver #e3e4df White, Gold #fae7cf"],
  ["iPhone 12", "Black #25212b Black, White #fbf7f4 White, Blue #023b63, Green #d8efd5, Purple #b7afe6, Product Red #d82e2e Red"],
  ["iPhone 13 Pro", "Sierra Blue #a7c1d9, Graphite #54524f Black, Gold #fae7cf, Silver #f1f2ed White, Alpine Green #576856"],
  ["iPhone 13", "Midnight #232a31 Black, Starlight #faf6f2 White, Blue #276787, Pink #faddd7, Green #394c38, Product Red #bf0013 Red"],
  ["iPhone 14 Pro", "Deep Purple #594f63, Space Black #403e3d Black, Silver #f0f2f2 White, Gold #f4e8ce"],
  ["iPhone 14", "Midnight #31353b Black, Starlight #f0ece6 White, Blue #bfcede, Purple #e7d6e9, Yellow #f5e488, Product Red #e11b2b Red"],
  ["iPhone 15 Pro", "Natural Titanium #bab4a9, Blue Titanium #3d4555, White Titanium #f2f1eb White, Black Titanium #3f4042 Black"],
  ["iPhone 15", "Black #3c4042 Black, Blue #d5dde0, Green #cfd9c9, Yellow #ece6c6, Pink #ebd0d2"],
  ["iPhone 16e", "Black #3c4042 Black, White #fafafa White"],
  ["iPhone 16 Pro", "Desert Titanium #bfa48f, Natural Titanium #c2bcb2, White Titanium #f2f1ed White, Black Titanium #3c3c3d Black"],
  ["iPhone 16", "Ultramarine #9aadf6, Teal #b0d4d2, Pink #f2adda, White #fafafa White, Black #3c4042 Black"],
  ["iPhone 17e", "Soft Pink #fce7e6, White #fafafa White, Black #494d50 Black"],
  ["iPhone 17 Pro", "Cosmic Orange #f77e2d, Deep Blue #32374a, Silver #dcdddd White"],
  ["iPhone 17", "Lavender #dfceea, Sage #a9b689, Mist Blue #96aed1, White #fafafa White, Black #2b2c2e Black"],
  ["iPhone Air", "Sky Blue #d3e9f7, Light Gold #fffaf4, Cloud White #fefefe White, Space Black #262631 Black"],
  ["iPhone 18 Pro", "Burgundy #4d1821, Glacier #e8f2ff, Silver #f7f7f7 White, Black #3c3c3c Black"],
  ["iPhone Duo", "Star White #fafafa White, Night Sky #3c4042 Black"],

  ["S7", "Black Onyx #2a2d33 Black, Gold Platinum #cbb58f Gold, White Pearl #f0efec White, Silver Titanium #b9bcc2 Silver, Pink Gold #e6c0b6 Pink, Blue Coral #8fb4d6 Blue"],
  ["S8", "Midnight Black #202226 Black, Orchid Gray #85829a Violet/Lavender/Gray, Arctic Silver #c5c8cd Silver, Coral Blue #5f86ab Blue, Maple Gold #c9b79c Gold, Rose Pink #e3b9b8 Pink, Burgundy Red #5a2030 Red/Burgundy"],
  ["S9", "Lilac Purple #8f7fb8 Violet/Lavender, Midnight Black #202226 Black, Titanium Gray #6b6f76 Gray, Coral Blue #3f7fb5 Blue, Sunrise Gold #cfa98f Gold, Burgundy Red #5a2030 Red/Burgundy, Ice Blue #b9d3e6 Light blue, Polaris Blue #2f4f8a Navy"],
  ["S10 5G", "Crown Silver #b9c2cf Silver, Majestic Black #26282c Black, Royal Gold #d9bf94 Gold"],
  ["S10e", "Prism Black #26282c Black, Prism White #eef1f3 White, Prism Blue #3f6fb0 Blue, Prism Green #3f7f74 Green, Canary Yellow #f0d048 Yellow, Flamingo Pink #ee8f8a Pink"],
  ["S10\\+", "Prism Black #26282c Black, Prism White #eef1f3 White, Prism Blue #3f6fb0 Blue, Prism Green #3f7f74 Green, Prism Silver #c5ccd6 Silver, Flamingo Pink #ee8f8a Pink, Cardinal Red #b52234 Red, Ceramic Black #1a1b1d, Ceramic White #f4f4f2"],
  ["S10", "Prism Black #26282c Black, Prism White #eef1f3 White, Prism Blue #3f6fb0 Blue, Prism Green #3f7f74 Green, Prism Silver #c5ccd6 Silver, Flamingo Pink #ee8f8a Pink, Cardinal Red #b52234 Red, Smoke Blue #7f93a8"],
  ["S20 FE", "Cloud Navy #485167 Navy/Blue, Cloud Lavender #dfcce7 Lavender/Violet, Cloud Mint #b6cfcf Green/Light green, Cloud Red #b73438 Red, Cloud Orange #f4c19b Orange, Cloud White #f0f0f1 White"],
  ["S20 Ultra", "Cosmic Gray #5e6366 Gray, Cosmic Black #2d2926 Black, Cloud White #fcfcff White"],
  ["S20\\+", "Cosmic Gray #5e6366 Gray, Cosmic Black #2d2926 Black, Cloud Blue #a4c8e1 Light blue, Aura Blue #03257e Navy/Blue, Aura Red #f00c2d Red, Cloud White #fcfcff White"],
  ["S20", "Cosmic Gray #5e6366 Gray, Cloud Blue #a4c8e1 Blue/Light blue, Cloud Pink #dbabba Pink, Cloud White #fcfcff White, Aura Red #f00c2d Red"],
  ["S21 FE", "Graphite #666971 Gray/Black, White #fcfcff White, Lavender #ccccee Lavender/Violet, Olive #bab86c Olive/Green/Light green"],
  ["S21 Ultra", "Phantom Black #111111 Black, Phantom Silver #ccccdd Silver, Phantom Titanium #808080 Titanium/Gray, Phantom Navy #222255 Navy/Blue, Phantom Brown #663333 Bronze"],
  ["S21\\+", "Phantom Violet #9d91bd Violet/Lavender, Phantom Black #111111 Black, Phantom Silver #ccccdd Silver, Phantom Gold #eeccaa Gold, Phantom Red #ee0107 Red"],
  ["S21", "Phantom Violet #9d91bd Violet/Lavender, Phantom Gray #666971 Gray, Phantom White #fcfcff White, Phantom Pink #ffccdd Pink"],
  ["S22 Ultra", "Burgundy #5e2a38 Burgundy/Red, Phantom Black #24211d Black, Phantom White #e9e9e7 White, Green #4a5f56 Green/Olive, Graphite #6d7073 Gray, Sky Blue #b8c9e1 Light blue/Blue, Red #cc5853"],
  ["S22", "Green #4c6562 Green/Olive, Phantom Black #24211d Black, Phantom White #e9e9e7 White, Pink Gold #e3d2cf Pink/Gold, Bora Purple #b4b5df Violet/Lavender, Graphite #6d7073 Gray, Sky Blue #b8c9e1 Light blue/Blue, Cream #ece1bd Cream"],
  ["S23 FE", "Mint #d9e5d1 Green/Light green, Graphite #3e3e3e Gray/Black, Cream #f9f3e7 Cream/White, Purple #615c7a Violet/Lavender, Indigo #7f93ac Blue/Navy, Tangerine #dc9c6e Orange"],
  ["S23 Ultra", "Green #595e57 Green/Olive, Phantom Black #232426 Black, Cream #f9f3e7 Cream/White, Lavender #eadee8 Lavender/Pink, Graphite #6b6c70 Gray, Lime #e3eabe Light green, Sky Blue #afbfd8 Light blue/Blue, Red #af4841 Red"],
  ["S23", "Lavender #eadee8 Lavender/Pink, Phantom Black #232426 Black, Cream #f9f3e7 Cream/White, Green #595e57 Green/Olive, Graphite #6b6c70 Gray, Lime #e3eabe Light green"],
  ["S24 Ultra", "Titanium Gray #c7c5c6 Gray/Titanium, Titanium Black #3e3e3e Black, Titanium Violet #615c7a Violet, Titanium Yellow #f4e9cb Yellow, Titanium Blue #cbd1df Blue/Light blue, Titanium Green #d9e5d1 Green/Light green, Titanium Orange #dc9c6e Orange"],
  ["S24 FE", "Blue #d4e2f2 Blue/Light blue, Graphite #454545 Black, Gray #c7c5c6 Gray, Mint #d7ece3 Green/Light green, Yellow #f4e9cb Yellow"],
  ["S24", "Amber Yellow #f4e9cb Yellow, Onyx Black #3e3e3e Black, Marble Gray #c7c5c6 Gray, Cobalt Violet #615c7a Violet, Jade Green #d9e5d1 Green/Light green, Sapphire Blue #cbd1df Blue/Light blue, Sandstone Orange #dc9c6e Orange"],
  ["S25 Ultra", "Titanium Silverblue #8d9fbb Blue/Light blue, Titanium Gray #b3ac9e Gray/Titanium, Titanium Black #4b4a4c Black, Titanium Whitesilver #d9d9d7 Silver/White, Titanium Jetblack #343434, Titanium Jadegreen #a3ac9b Green/Light green, Titanium Pinkgold #ead2c6 Pink/Gold"],
  ["S25 Edge", "Titanium Icyblue #c4d6e6 Light blue/Blue, Titanium Silver #d7d7d8 Silver, Titanium Jetblack #343434 Black"],
  ["S25 FE", "Navy #3c5b8a Navy/Blue, Icyblue #c8d3df Light blue, Jetblack #343434 Black, White #e9e9e7 White"],
  ["S25", "Icyblue #c8d3df Light blue, Mint #d3e8dd Green/Light green, Navy #3c5b8a Navy, Silver Shadow #a3a5a6 Silver/Gray, Blueblack #4c525c Black, Pinkgold #ead2c6 Pink/Gold, Coralred #ee6779 Red"],
  ["S26 FE", "Pistachio #bdcfce Green/Light green, Blueberry #666e91 Blue/Navy, Graphite #494d53 Black/Gray, White #f3f5f7 White"],
  ["S26", "Cobalt Violet #686883 Violet, Sky Blue #b2cbd9 Light blue/Blue, Black #4a4d53 Black, White #f3f5f7 White, Silver Shadow #c7c9ca Silver/Gray, Pink Gold #e9d2c5 Pink/Gold"],

  ["Note ?8", "Midnight Black #202226 Black, Deep Sea Blue #2a3a5e Blue/Navy, Orchid Gray #85829a Violet/Lavender/Gray, Maple Gold #c9b79c Gold, Star Pink #e6bdbd Pink"],
  ["Note ?9", "Ocean Blue #34508c Blue/Navy, Lavender Purple #a294bd Violet/Lavender, Metallic Copper #b98a72 Bronze/Gold, Midnight Black #202226 Black, Cloud Silver #c5c8cd Silver, Alpine White #f1f1ee White"],
  ["Note ?10\\+", "Aura Glow #cfd8e6 Silver, Aura Black #1d1e22 Black, Aura White #f1f1ee White, Aura Blue #2f5fc0 Blue/Navy"],
  ["Note ?10", "Aura Glow #cfd8e6 Silver, Aura Black #1d1e22 Black, Aura White #f1f1ee White, Aura Pink #e2a9b8 Pink, Aura Red #b5202f Red"],
  ["Note ?20 Ultra", "Mystic Bronze #c69c87 Bronze/Gold, Mystic Black #26272a Black, Mystic White #f1efec White"],
  ["Note ?20", "Mystic Green #b3c9ba Green/Light green, Mystic Bronze #c69c87 Bronze/Gold, Mystic Gray #7c7f85 Gray"],

  ["Z Fold ?2", "Mystic Bronze #c69c87 Bronze/Gold, Mystic Black #26272a Black"],
  ["Z Fold ?3", "Phantom Green #4d584f Green/Olive, Phantom Black #232426 Black, Phantom Silver #ccccd2 Silver"],
  ["Z Fold ?4", "Graygreen #4d5a62 Green/Olive/Gray, Phantom Black #313131 Black, Beige #d5cdc0 Cream/Gold, Burgundy #997179 Burgundy/Red"],
  ["Z Fold ?5", "Icy Blue #a9aec1 Light blue, Phantom Black #0f0e0c Black, Cream #f2eee3 Cream/White, Gray #d9d9d9 Gray, Blue #7b8ca5 Blue/Navy"],
  ["Z Fold ?6", "Navy #3a4058 Navy/Blue, Silver Shadow #a3a5a6 Silver/Gray, Pink #ead6d8 Pink, Crafted Black #373737 Black, White #f4f4f4 White"],
  ["Z Fold ?7", "Blue Shadow #3c5b8a Blue/Navy, Jet Black #4a4a4d Black, Silver Shadow #b0b7b9 Silver/Gray, Mint #c8dddd Green/Light green"],
  ["Z Fold ?8 Ultra", "Violet Shadow #544b5b Violet, Graphite #5e6265 Black/Gray, Cream #ededeb Cream/White, Green Shadow #3a4e47 Green/Olive"],
  ["Z Fold ?8", "Pistachio #abc5c1 Green/Light green, Lavender #bcb6ca Lavender/Violet, Graphite #5e6265 Black/Gray, Cream #ededeb Cream/White"],
  ["Z TriFold", "Crafted Black #2d2e30 Black"],
  ["Z Flip ?3", "Lavender #cbbbe0 Lavender/Violet, Cream #efe7d5 Cream, Green #4d584f Green/Olive, Phantom Black #232426 Black, Gray #9a9da3 Gray, White #f3f3f1 White, Pink #f0c6cf Pink"],
  ["Z Flip ?4", "Bora Purple #d7d0e4 Violet/Lavender, Graphite #41424c Gray/Black, Pink Gold #dea193 Pink/Gold, Blue #abbcd5 Blue/Light blue"],
  ["Z Flip ?5(?!G)", "Mint #cad9d3 Light green, Graphite #53565a Black, Cream #f0eae0 Cream/White, Lavender #d4c7d9 Lavender/Violet, Gray #c7c8ca Gray, Blue #6f8aad Blue/Navy, Green #749d8c Green, Yellow #f7d887 Yellow"],
  ["Z Flip ?6", "Blue #cbdcee Blue/Light blue, Silver Shadow #a3a5a6 Silver/Gray, Yellow #f9e197 Yellow, Mint #c7e5d9 Green/Light green, Crafted Black #373737 Black, White #f4f4f4 White, Peach #fdae8f Orange"],
  ["Z Flip ?7 FE", "Black #2b2c2e Black, White #f1f1ee White"],
  ["Z Flip ?7", "Blue Shadow #2a3c68 Blue/Navy, Jet Black #1c1c1e Black, Coral Red #e66c6c Red, Mint #c3e7e3 Green/Light green"],
  ["Z Flip ?8", "Pink #efc2e1 Pink, Graphite #5f6367 Black/Gray, Cream #f1f1ee Cream/White, Mint #e7efe7 Green/Light green"],
  ["Z Flip 5G", "Mystic Bronze #c69c87 Bronze/Gold, Mystic Gray #7c7f85 Gray, Mystic White #f1efec White"],
  ["Z Flip", "Mirror Purple #6c4a94 Violet/Lavender, Mirror Black #1d1e22 Black, Mirror Gold #d3b48c Gold"],

  ["A05", "Light Green #c1d1a6 Light green/Green, Black #3b3d3f Black, Silver #dad9db Silver"],
  ["A06 5G", "Black #161824 Black, Gray #8b8e8d Gray, Light Green #cad9d3 Light green/Green"],
  ["A06", "Blue Black #161824 Black, Light Blue #d3dfe9 Light blue/Blue, Gold #dfcd9b Gold"],
  ["A07", "Light Violet #b8bce6 Lavender/Violet, Black #252933 Black, Dark Green #093433 Green, Light Green #72b0bd Light green"],
  ["A13", "Blue #c1ddec Blue/Light blue, Black #161824 Black, White #edeeec White, Peach #febe90 Orange/Pink"],
  ["A14", "Dark Red #874f60 Burgundy/Red, Black #1c1c1e Black, Silver #c0c0c0 Silver, Light Green #c9dda2 Light green/Green"],
  ["A15", "Blue Black #161824 Black, Blue #9aa9c7 Blue, Light Blue #edeeec Light blue, Yellow #f4f5b3 Yellow"],
  ["A16", "Light Green #c2d5cf Light green/Green, Blue Black #161824 Black, Gold #e9e4c5 Gold, Light Gray #edeeec Gray"],
  ["A17", "Blue #304561 Navy/Blue, Black #212721 Black, Gray #707071 Gray, Light Blue #afc7d3 Light blue"],
  ["A23", "Blue #c1ddec Light blue/Blue, Black #161824 Black, White #edeeec White, Peach #febe90 Orange/Pink"],
  ["A25", "Yellow #f4f5b3 Yellow, Blue Black #161824 Black, Blue #9aa9c7 Blue, Light Blue #edeeec Light blue"],
  ["A26", "Mint #bae2d4 Light green/Green, Black #171717 Black, White #dee0df White, Peach Pink #f9b8a6 Pink/Orange"],
  ["A27", "Light Pink #ffb6c1 Pink, Black #171717 Black, Blue #3c5b8a Blue/Navy, Light Green #c5e9ea Light green/Green"],
  ["A32|A72", "Awesome Violet #b7b9d6 Violet/Lavender, Awesome Black #444e56 Black, Awesome White #edece5 White, Awesome Blue #68b8df Blue/Light blue"],
  ["A52", "Awesome Violet #b7b9d6 Violet/Lavender, Awesome Black #444e56 Black, Awesome White #edece5 White, Awesome Blue #68b8df Blue/Light blue, Awesome Mint #c2d5cf Light green/Green"],
  ["A33|A53", "Awesome Blue #c1ddec Light blue/Blue, Awesome Black #161824 Black, Awesome White #edeeec White, Awesome Peach #febe90 Orange/Pink"],
  ["A34", "Awesome Lime #dcf1a6 Light green/Green, Awesome Graphite #202425 Black/Gray, Awesome Violet #8d8ad1 Violet/Lavender, Awesome Silver #c0c0c0 Silver"],
  ["A54", "Awesome Lime #dcf1a6 Light green/Green, Awesome Graphite #202425 Black/Gray, Awesome Violet #8d8ad1 Violet/Lavender, Awesome White #ffffff White"],
  ["A35|A55", "Awesome Iceblue #cbd9e7 Light blue/Blue, Awesome Navy #3e424b Navy/Black, Awesome Lilac #d4c7d9 Lavender/Violet/Pink, Awesome Lemon #e7e9a5 Yellow"],
  ["A36", "Awesome Lavender #c6cce7 Lavender/Violet, Awesome Black #404145 Black, Awesome White #dad9db White, Awesome Lime #dfefdb Light green/Green"],
  ["A37", "Awesome Lavender #c4bad8 Lavender/Violet, Awesome Charcoal #4a4a4a Black/Gray, Awesome Graygreen #2d3a35 Green/Olive, Awesome White #fafafa White"],
  ["A51", "Prism Crush Blue #46c3df Blue/Light blue, Prism Crush Black #161824 Black, Prism Crush White #edeeec White, Prism Crush Pink #e27386 Pink"],
  ["A71", "Prism Crush Silver #bbb9bc Silver, Prism Crush Black #161824 Black, Prism Crush Blue #46c3df Blue/Light blue, Prism Crush Pink #e27386 Pink"],
  ["A73", "Awesome Mint #cfe6da Light green/Green, Awesome Gray #808080 Gray, Awesome White #ffffff White"],
  ["A56", "Awesome Olive #9eada4 Olive/Green, Awesome Graphite #555557 Black, Awesome Light Gray #cfd1d1 Gray/Silver, Awesome Pink #eddee5 Pink"],
  ["A57", "Awesome Icyblue #afc7d3 Light blue, Awesome Lilac #b8bce6 Lavender/Violet, Awesome Navy #304561 Navy/Blue, Awesome Gray #59565d Gray/Black"],

  ["Pixel 10 Pro Fold", "Moonstone #7e8291 Gray/Blue, Jade #dde8ca Green"],
  ["Pixel 9 Pro Fold|Pixel Fold", "Porcelain #ebe6df White, Obsidian #353938 Black"],
  ["Pixel 11 Pro Fold", "Olive #8c9178 Green, Obsidian #2b2b2b Black"],
  ["Pixel 11 Pro", "Canyon #f6a593 Orange/Pink, Olive #8c9178 Green, Fog #e9f3f0 White, Obsidian #2b2b2b Black"],
  ["Pixel 11", "Hibiscus #d2186d Pink, Frost #babbd0 Blue, Pistachio #aba978 Green, Obsidian #2b2b2b Black"],
  ["Pixel 10a", "Lavender #c9d1f8 Blue, Berry #f34656 Pink, Fog #e7efee White, Obsidian #2b2b2b Black"],
  ["Pixel 10 Pro", "Jade #dde8ca Green, Moonstone #7e8291 Gray/Blue, Porcelain #eeeae3 White, Obsidian #2b2b2b Black"],
  ["Pixel 10", "Indigo #5570ca Blue, Frost #d4daed White, Lemongrass #ddf09e Green, Obsidian #2b2b2b Black"],
  ["Pixel 9a", "Iris #b3bcdf Blue, Peony #ff9ca9 Pink, Porcelain #eee9e8 White, Obsidian #343434 Black"],
  ["Pixel 9 Pro", "Rose Quartz #f4ddec Pink, Hazel #949997 Gray/Green, Porcelain #f5f1ec White, Obsidian #343434 Black"],
  ["Pixel 9", "Peony #ff9ca9 Pink, Wintergreen #d7ead7 Green, Porcelain #efebe8 White, Obsidian #343434 Black"],
  ["Pixel 8 Pro", "Bay #9cccfa Blue, Obsidian #191919 Black, Porcelain #f7f7f7 White, Mint #cbf0ed Green"],
  ["Pixel 8a", "Aloe #aefdc0 Green, Bay #a7d1fa Blue, Porcelain #e3ded9 White, Obsidian #3c4043 Black"],
  ["Pixel 8", "Rose #f1ddd2 Pink, Hazel #8b8d8b Gray/Green, Obsidian #191919 Black, Mint #cbf0ed"],
  ["Pixel 7a", "Sea #dceffb Blue, Charcoal #565656 Black/Gray, Snow #ededed White, Coral #fd7661 Orange"],
  ["Pixel 7 Pro", "Hazel #898c8a Gray/Green, Snow #e7e7e7 White, Obsidian #252525 Black"],
  ["Pixel 7", "Lemongrass #dfe3c4 Green, Snow #e7e7e7 White, Obsidian #252525 Black"],
  ["Pixel 6 Pro", "Sorta Sunny #f5ecc8, Cloudy White #e1d6cc White, Stormy Black #323334 Black"],
  ["Pixel 6a", "Sage #b9c6bb Green, Chalk #ececea White, Charcoal #4e4f51 Black/Gray"],
  ["Pixel 6", "Kinda Coral #fde4d2 Orange/Pink, Sorta Seafoam #cce0de Green, Stormy Black #4e4f51 Black"],
  ["Pixel 5a", "Mostly Black #3a4040 Black"],
  ["Pixel 5", "Sorta Sage #b5c4b8 Green, Just Black #2b2c2e Black"],
  ["Pixel 4a \\(5G", "Just Black #26282c Black, Clearly White #f1f1ee White"],
  ["Pixel 4a", "Just Black #26282c Black, Barely Blue #a9c3dc Blue"],
  ["Pixel 4", "Just Black #1f2022 Black, Clearly White #f2f2ef White, Oh So Orange #f4876b Orange"],
  ["Pixel 3a", "Just Black #2b2c2e Black, Clearly White #f4f3f0 White, Purple-ish #e0daed"],
  ["Pixel 3", "Just Black #2c2d30 Black, Clearly White #f3f3f1 White, Not Pink #ecd6cd Pink"],
  ["Pixel 2 XL", "Just Black #2a2b2d Black, Black and White #f2f1ed White"],
  ["Pixel 2", "Just Black #2a2b2d Black, Clearly White #f0f0ee White, Kinda Blue #a9bccb Blue"],
  ["Pixel( XL)?$", "Quite Black #2f3033 Black, Very Silver #dcdee1 White, Really Blue #2f6fd0 Blue"],

  ["OnePlus 8T", "Aquamarine Green #7fb8ae, Lunar Silver #c3c7cc"],
  ["OnePlus 8", "Glacial Green #5c9f92, Onyx Black #1d1e22, Interstellar Glow #b98fae"],
  ["OnePlus 9 Pro", "Morning Mist #b4b8bd, Pine Green #3f5b50, Stellar Black #232427"],
  ["OnePlus 9", "Winter Mist #b9a9d3, Arctic Sky #a9c4dc, Astral Black #26282c"],
  ["OnePlus 10", "Emerald Forest #3f5b50, Volcanic Black #26282c, Panda White #f1f1ee"],
  ["OnePlus 11", "Eternal Green #2f4a40, Titan Black #26282c"],
  ["OnePlus 12", "Flowy Emerald #4f7568, Silky Black #232427"],
  ["OnePlus 13", "Midnight Ocean #2f4368, Black Eclipse #232427, Arctic Dawn #eceae5"],
  ["OnePlus 15", "Sand Storm #c9b9a8, Infinite Black #232427, Ultra Violet #a79fc4"],
  ["OnePlus Nord N30", "Chromatic Gray #5b6470"],
].map(([names, list]) => [new RegExp("(?:" + names + ")(?!\\d)", "i"), list.split(", ").map(c => { const [, name, hex, plain] = /^(.+) (#\w{6}) ?(.*)$/.exec(c); return { name, hex, plain: plain ? plain.split("/") : [] }; })]);

// The colors of a phone, for the list to pick from. Empty when they are not known.
// A "Tab S9" is not an S9.
const colorsOfPhone = (name) => (!/\bTab\b/.test(name || "") && PHONE_MODEL_COLORS.find(row => row[0].test(name || "")) || [0, []])[1];
// One color of a phone: by its own name ("Midnight") or by the plain one the phone reports ("Black").
// A plain color this model was not sold in stays what it is, nothing is guessed.
function colorOfPhone(name, color) {
  if (!color) return null;
  const list = colorsOfPhone(name), like = list.filter(c => c.name.endsWith(" " + color));
  const own = list.find(c => c.name === color) || list.find(c => c.plain.includes(color)) || (like.length === 1 ? like[0] : null);
  return own || (Object.hasOwn(PHONE_COLORS, color) ? { name: color, hex: PHONE_COLORS[color], plain: [] } : null);
}
// The color a phone is drawn in when its own is not known: the one of its colors nearest to the usual picture
function usualColor(name, usual) {
  const far = (c) => [1, 3, 5].reduce((sum, i) => sum + (parseInt(c.hex.slice(i, i + 2), 16) - parseInt(usual.slice(i, i + 2), 16)) ** 2, 0);
  return colorsOfPhone(name).reduce((best, c) => (!best || far(c) < far(best) ? c : best), null) || { name: "", hex: usual, plain: [] };
}
const galleryColor = (name) => usualColor(name, PHONE_ROWS.find(row => row[0].test(name || ""))[8]).name;

// Every row: which names, width, height, corner, camera, front, back finish, frame, color, first system,
// and for phones that open like a book the width when open. First match wins.
//   front:  kind of front, border at the sides, border at the bottom
//   finish: gloss and curve are shiny glass, frost is matte glass, shine is glossy plastic, matte is matte plastic,
//           lines is glossy plastic with fine stripes, prism has facets, aura shifts color, metal, unibody, hide is vegan leather
//   system: i is iOS, a is Android on a Galaxy, p is Android on a Pixel or a Motorola, o is Android on a OnePlus
const PHONE_ROWS = [
  ["iPhone SE \\(1", 58.6, 123.8, 8.5, "one5", "home 4.35 17.6", "metal", "alu", "#e2c4bd", "i9"],
  ["iPhone 5", 58.6, 123.8, 8.5, "one5", "home 4.35 17.6", "metal", "alu", "#a9abb0", "i7"],
  ["iPhone 6s Plus", 77.9, 158.2, 11, "one", "home 4.7 18.3", "metal", "alu", "#c9cbd0", "i9"],
  ["iPhone 6s", 67.1, 138.3, 10, "one", "home 4.3 17.2", "metal", "alu", "#e6c3bb", "i9"],
  ["iPhone 6 Plus", 77.8, 158.1, 11, "one", "home 4.7 18.3", "metal", "alu", "#a9abb0", "i8"],
  ["iPhone 6", 67, 138.1, 10, "one", "home 4.3 17.1", "metal", "alu", "#e4d0b4", "i8"],
  ["iPhone 7 Plus", 77.9, 158.2, 11, "two", "home 4.7 18.3", "metal", "alu", "#2b2c30", "i10"],
  ["iPhone 7", 67.1, 138.3, 10, "one", "home 4.3 17.2", "metal", "alu", "#2b2c30", "i10"],
  ["iPhone 8 Plus", 78.1, 158.4, 11, "two", "home 4.7 18.3", "gloss", "alu", "#f0dccd", "i11"],
  ["iPhone 8", 67.3, 138.4, 10, "one", "home 4.3 17.2", "gloss", "alu", "#f0dccd", "i11"],
  ["iPhone SE \\(3", 67.3, 138.4, 10, "one", "home 4.3 17.2", "gloss", "alu", "#232a31", "i15"],
  ["iPhone SE", 67.3, 138.4, 10, "one", "home 4.3 17.2", "gloss", "alu", "#bf0013", "i13"],
  ["iPhone XR", 75.7, 150.9, 11.5, "xr", "notch 5.4", "gloss", "alu", "#ff6e5a", "i12"],
  ["iPhone XS Max", 77.4, 157.5, 11, "x", "notch 4.1", "gloss", "steel", "#f4d3b4", "i12"],
  ["iPhone XS", 70.9, 143.6, 11, "x", "notch 4.1", "gloss", "steel", "#f4d3b4", "i12"],
  ["iPhone X", 70.9, 143.6, 11, "x", "notch 4.1", "gloss", "steel", "#e4e4e2", "i11"],
  ["iPhone 11 Pro Max", 77.8, 158, 11, "pro11", "notch 4.1", "frost", "steel", "#56625a", "i13"],
  ["iPhone 11 Pro", 71.4, 144, 11, "pro11", "notch 4.1", "frost", "steel", "#56625a", "i13"],
  ["iPhone 11", 75.7, 150.9, 11.5, "sq2", "notch 5.4", "gloss", "alu", "#d1cdda", "i13"],
  ["iPhone 12 Pro Max", 78.1, 160.8, 11, "pro12", "notch 3.4", "frost", "steel", "#2e4755", "i14"],
  ["iPhone 12 Pro", 71.5, 146.7, 11, "pro12", "notch 3.4", "frost", "steel", "#2e4755", "i14"],
  ["iPhone 12 mini", 64.2, 131.5, 10.5, "sq2", "notch 3.4", "gloss", "alu", "#d8efd5", "i14"],
  ["iPhone 12", 71.5, 146.7, 11, "sq2", "notch 3.4", "gloss", "alu", "#b7afe6", "i14"],
  ["iPhone 13 Pro Max", 78.1, 160.8, 11, "pro13", "notch 3.4", "frost", "steel", "#a7c1d9", "i15"],
  ["iPhone 13 Pro", 71.5, 146.7, 11, "pro13", "notch 3.4", "frost", "steel", "#a7c1d9", "i15"],
  ["iPhone 13 mini", 64.2, 131.5, 10.5, "diag", "notch 3.4", "gloss", "alu", "#faddd7", "i15"],
  ["iPhone 13", 71.5, 146.7, 11, "diag", "notch 3.4", "gloss", "alu", "#276787", "i15"],
  ["iPhone 14 Pro Max", 77.6, 160.7, 11.5, "pro14", "island 2.5", "frost", "steel", "#594f63", "i16"],
  ["iPhone 14 Pro", 71.5, 147.5, 11.5, "pro14", "island 2.5", "frost", "steel", "#594f63", "i16"],
  ["iPhone 14 Plus", 78.1, 160.8, 11, "diag", "notch 3.4", "gloss", "alu", "#f9e479", "i16"],
  ["iPhone 14", 71.5, 146.7, 11, "diag", "notch 3.4", "gloss", "alu", "#a0b4c7", "i16"],
  ["iPhone 15 Pro Max", 76.7, 159.9, 12.5, "pro14", "island 2", "frost", "ti", "#bab4a9", "i17"],
  ["iPhone 15 Pro", 70.6, 146.6, 12.5, "pro14", "island 2", "frost", "ti", "#bab4a9", "i17"],
  ["iPhone 15 Plus", 77.8, 160.9, 12.5, "diag", "island 2.7", "frost", "alu", "#cfd9c9", "i17"],
  ["iPhone 15", 71.6, 147.6, 12.5, "diag", "island 2.7", "frost", "alu", "#ebd0d2", "i17"],
  ["iPhone 16e", 71.5, 146.7, 11, "xr", "notch 3.6", "frost", "alu", "#fafafa", "i18"],
  ["iPhone 16 Pro Max", 77.6, 163, 13.5, "pro14", "island 1.5", "frost", "ti", "#bfa48f", "i18"],
  ["iPhone 16 Pro", 71.5, 149.6, 13.5, "pro14", "island 1.5", "frost", "ti", "#bfa48f", "i18"],
  ["iPhone 16 Plus", 77.8, 160.9, 12.5, "pill16", "island 2.7", "frost", "alu", "#b0d4d2", "i18"],
  ["iPhone 16", 71.6, 147.6, 12.5, "pill16", "island 2.7", "frost", "alu", "#9aadf6", "i18"],
  ["iPhone 17e", 71.5, 146.7, 11, "xr", "notch 3.6", "frost", "alu", "#fce7e6", "i26"],
  ["iPhone 17 Pro Max", 78, 163.4, 13.5, "plateau", "island 1.5", "unibody", "alu", "#f77e2d", "i26"],
  ["iPhone 17 Pro", 71.9, 150, 13.5, "plateau", "island 1.5", "unibody", "alu", "#f77e2d", "i26"],
  ["iPhone 17", 71.5, 149.6, 13.5, "pill16", "island 1.6", "frost", "alu", "#dfceea", "i26"],
  ["iPhone Air", 74.7, 156.2, 13.5, "air", "island 1.6", "frost", "steel", "#d3e9f7", "i26"],
  ["iPhone 18 Pro Max", 78, 163.4, 13.5, "plateau", "islet 1.5", "unibody", "alu", "#5a2230", "i27"],
  ["iPhone 18 Pro", 71.9, 150, 13.5, "plateau", "islet 1.5", "unibody", "alu", "#cfe0f2", "i27"],
  ["iPhone Duo", 84.1, 117.8, 11, "duo", "book 3.4", "frost", "ti", "#f4f3f0", "i27", 164.6],
  ["iPhone", 71.6, 147.6, 12.5, "diag", "island 2.7", "frost", "alu", "#6c7889", "i18"],

  ["S7 edge", 72.6, 150.9, 9.5, "s7", "oval 1.9 14.6", "curve", "alu", "#cbb58f", "a6"],
  ["S7", 69.6, 142.4, 9.5, "s7", "oval 3.1 15", "curve", "alu", "#2a2d33", "a6"],
  ["S8\\+", 73.4, 159.5, 9.5, "s8", "tall 1.3 7", "curve", "alu", "#5f86ab", "a7"],
  ["S8", 68.1, 148.9, 9.5, "s8", "tall 1.3 7", "curve", "alu", "#85829a", "a7"],
  ["S9\\+", 73.8, 158.1, 9.5, "s9p", "tall 1.3 6.5", "curve", "alu", "#3f7fb5", "a8"],
  ["S9", 68.7, 147.7, 9.5, "s9", "tall 1.3 6.5", "curve", "alu", "#8f7fb8", "a8"],
  ["S10e", 69.9, 142.2, 9.5, "s10e", "holeR 2.9 4.6", "gloss", "alu", "#f0d048", "a9"],
  ["S10\\+", 74.1, 157.6, 6.8, "s10", "pillR 1.2 4", "curve", "alu", "#eef1f3", "a9"],
  ["S10 5G", 77.1, 162.6, 6.8, "s10", "pillR 1.2 4", "curve", "alu", "#b9c2cf", "a9"],
  ["S10", 70.4, 149.9, 6.8, "s10", "holeR 1.2 4", "curve", "alu", "#26282c", "a9"],
  ["S20 FE", 74.5, 159.8, 8.5, "s20fe", "hole 2.9 3.8", "matte", "alu", "#c9b8dc", "a10"],
  ["S20 Ultra", 76, 166.9, 8.5, "u20", "hole 1.7 3", "curve", "alu", "#6d7178", "a10"],
  ["S20\\+", 73.7, 161.9, 8.5, "s20p", "hole 1.6 3", "curve", "alu", "#2f3238", "a10"],
  ["S20", 69.1, 151.7, 8.5, "s20", "hole 1.6 3", "curve", "alu", "#a9cbe4", "a10"],
  ["S21 Ultra", 75.6, 165.1, 8.5, "contourU", "hole 1.7 2.7", "frost", "alu", "#2b2c30", "a11"],
  ["S21 FE", 74.5, 155.7, 8.5, "contour", "hole 2.4 3.2", "matte", "alu", "#c9d3bd", "a12"],
  ["S21\\+", 75.6, 161.5, 8.5, "contour", "hole 2.1 2.9", "frost", "alu", "#8f7fae", "a11", 0, "#d9ae8c"],
  ["S21", 71.2, 151.7, 8.5, "contour", "hole 2.1 2.9", "matte", "alu", "#9a8bb8", "a11", 0, "#d9ae8c"],
  ["S22 Ultra", 77.9, 163.3, 2.6, "ultra", "hole 1.6 2.4", "curve", "steel", "#5e2331", "a12"],
  ["S22\\+", 75.8, 157.4, 9, "contour", "hole 2.1 2.6", "gloss", "alu", "#e7c4b8", "a12"],
  ["S22", 70.6, 146, 9, "contour", "hole 2.1 2.6", "gloss", "alu", "#3f5348", "a12"],
  ["S23 Ultra", 78.1, 163.4, 2.6, "ultra", "hole 1.6 2.4", "frost", "steel", "#4d5a50", "a13"],
  ["S23 FE", 76.5, 158, 9.5, "tri", "hole 3.2 4.4", "gloss", "alu", "#cde6d8", "a13"],
  ["S23\\+", 76.2, 157.8, 9.5, "tri", "hole 2 2.5", "gloss", "alu", "#f1eadb", "a13"],
  ["S23", 70.9, 146.3, 9.5, "tri", "hole 2 2.5", "gloss", "alu", "#ddcfe4", "a13"],
  ["S24 Ultra", 79, 162.3, 2.8, "ultra", "hole 1.5 1.7", "frost", "ti", "#b1aca4", "a14"],
  ["S24 FE", 77.3, 162, 11, "tri", "hole 2.8 3.4", "gloss", "alu", "#b9d6ea", "a14"],
  ["S24\\+", 75.9, 158.5, 11.5, "tri", "hole 1.7 1.8", "frost", "alu", "#4a4d58", "a14"],
  ["S24", 70.6, 147, 11.5, "tri", "hole 1.7 1.8", "frost", "alu", "#f0d993", "a14"],
  ["S25 Ultra", 77.6, 162.8, 6.5, "ultra", "hole 1.4 1.5", "frost", "ti", "#a9b7c6", "a15"],
  ["S25 Edge", 75.6, 158.2, 11.5, "edge2", "hole 1.7 1.8", "frost", "ti", "#cddbe6", "a15"],
  ["S25 FE", 76.6, 161.3, 11.5, "tri", "hole 2.2 2.6", "gloss", "alu", "#3c5b8a", "a16"],
  ["S25\\+", 75.8, 158.4, 11.5, "tri", "hole 1.7 1.8", "frost", "alu", "#d4ecdf", "a15"],
  ["S25", 70.5, 146.9, 11.5, "tri", "hole 1.7 1.8", "frost", "alu", "#c1dbee", "a15"],
  ["S26 Ultra", 78.1, 163.6, 9.5, "ultraPill", "hole 1.4 1.5", "frost", "alu", "#686883", "a16"],
  ["S26 FE", 76.9, 161.6, 11.5, "pill3", "hole 2.2 2.6", "gloss", "alu", "#bdcfce", "a17"],
  ["S26\\+", 75.8, 158.4, 11.5, "pill3", "hole 1.6 1.7", "frost", "alu", "#e9d2c5", "a16"],
  ["S26", 71.7, 149.6, 11.5, "pill3", "hole 1.6 1.7", "frost", "alu", "#b2cbd9", "a16"],

  ["Note ?8", 74.8, 162.5, 4.5, "n8", "tall 1.3 7", "curve", "alu", "#2a3a5e", "a7"],
  ["Note ?9", 76.4, 161.9, 4.5, "n9", "tall 1.3 6.5", "curve", "alu", "#34508c", "a8"],
  ["Note ?10\\+", 77.2, 162.3, 3, "n10p", "hole 1.2 2.6", "aura", "steel", "#cfd8e6", "a9"],
  ["Note ?10", 71.8, 151, 3, "n10", "hole 1.2 2.6", "aura", "steel", "#cfd8e6", "a9"],
  ["Note ?20 Ultra", 77.2, 164.8, 2.6, "n20u", "hole 1.5 2.4", "frost", "steel", "#c69c87", "a10"],
  ["Note ?20", 75.2, 161.6, 7, "n20", "hole 2.3 3", "matte", "alu", "#b3c9ba", "a10"],

  ["Z Fold ?2", 68, 159.2, 7, "fold2", "bookR 3.6", "frost", "alu", "#c9a18a", "a10", 128.2],
  ["Z Fold ?3", 67.1, 158.2, 7, "fold3", "book 3.6", "frost", "alu", "#4d584f", "a11", 128.1],
  ["Z Fold ?4", 67.1, 155.1, 7, "fold3", "book 3.4", "frost", "alu", "#a9aea6", "a12", 130.1],
  ["Z Fold ?5", 67.1, 154.9, 7, "fold3", "book 3.3", "frost", "alu", "#b9cfe2", "a13", 129.9],
  ["Z Fold ?6", 68.1, 153.5, 4, "fold6", "book 3.1", "frost", "alu", "#2e3850", "a14", 132.6],
  ["Z Fold ?7", 72.8, 158.4, 4, "fold6", "bookR 2.4", "frost", "alu", "#3c5b8a", "a16", 143.2],
  ["Z Fold ?8 Ultra", 72.8, 158.4, 4, "fold6", "bookR 2.4", "frost", "alu", "#544b5b", "a17", 143.2],
  ["Z Fold ?8", 81.9, 123.9, 5, "fold8", "bookR 2.6", "frost", "alu", "#abc5c1", "a17", 161.4],
  ["Z TriFold", 75, 159.2, 4, "fold6", "bookR 2.6", "matte", "alu", "#26282c", "a16", 160],
  ["Z Flip ?3", 72.2, 166, 8.5, "flip3", "hole 2.7 2.7", "frost", "alu", "#cbbbe0", "a11"],
  ["Z Flip ?4", 71.9, 165.2, 8.5, "flip3", "hole 2.4 2.4", "frost", "alu", "#b3a5d0", "a12"],
  ["Z Flip ?5(?!G)", 71.9, 165.1, 8.5, "flip5", "hole 2.2 2.2", "gloss", "alu", "#cfe6da", "a13"],
  ["Z Flip ?6", 71.9, 165.1, 9, "flip5", "hole 2.2 2.2", "frost", "alu", "#c4d6ea", "a14"],
  ["Z Flip ?7", 75.2, 166.7, 9.5, "flip7", "hole 1.6 1.6", "frost", "alu", "#3a5287", "a16"],
  ["Z Flip ?8", 75.4, 166.9, 9.5, "flip7", "hole 1.6 1.6", "frost", "alu", "#efc2e1", "a17"],
  ["Z Flip", 73.6, 167.3, 8.5, "flip", "hole 2.7 2.7", "gloss", "alu", "#6c4a94", "a10"],

  ["A05", 78.2, 168.8, 9, "duo2", "drop 2.6 6.5", "lines", "pl", "#c5d8cf", "a13"],
  ["A06", 77.3, 167.3, 9, "duo2", "drop 2.6 6.5", "lines", "pl", "#57708f", "a14"],
  ["A07", 77.4, 167.4, 9, "pillA2", "drop 2.6 6", "matte", "pl", "#b8bce6", "a15"],
  ["A13 5G", 76.5, 164.5, 9, "tri", "drop 2.6 6.5", "matte", "pl", "#26282c", "a11"],
  ["A13", 76.5, 165.1, 9, "quad0", "dropU 2.6 5.5", "shine", "pl", "#b5d3ea", "a12"],
  ["A14", 78, 167.7, 9, "tri", "drop 2.6 6.5", "lines", "pl", "#874f60", "a13"],
  ["A15", 76.8, 160.1, 9, "tri", "dropU 2.6 5.5", "shine", "pl", "#2f3850", "a14"],
  ["A16", 77.9, 164.4, 9, "triSlab", "dropU 2.4 5", "shine", "pl", "#bcd9c9", "a14"],
  ["A17", 77.9, 164.4, 9, "pillA", "dropU 2.4 5", "matte", "pl", "#304561", "a15"],
  ["A23", 76.9, 165.4, 9, "quad", "drop 2.6 6", "shine", "pl", "#b9cfe6", "a12"],
  ["A25", 76.5, 161, 9, "tri", "dropU 2.4 5", "shine", "pl", "#e6e39a", "a14"],
  ["A26", 77.5, 164, 9.5, "pillA", "dropU 2.4 4.6", "gloss", "pl", "#bfe0d8", "a15"],
  ["A27", 77.7, 164.2, 9.5, "pillA", "hole 2.4 4.2", "gloss", "pl", "#ffc3cb", "a16"],
  ["A32", 76.1, 164.2, 9, "tri32", "drop 2.6 6", "shine", "pl", "#cdbfe3", "a11"],
  ["A33", 74, 159.7, 9, "quad", "dropU 2.4 4.6", "matte", "pl", "#f3c9b0", "a12"],
  ["A34", 78.1, 161.3, 9, "tri", "dropU 2.4 4.4", "shine", "pl", "#e4ea9b", "a13"],
  ["A35", 78, 161.7, 9.5, "tri", "hole 2.4 3.8", "gloss", "pl", "#2f3b57", "a14"],
  ["A36", 78.2, 162.9, 9.5, "pillA", "hole 2.4 3.6", "gloss", "pl", "#cfc1e6", "a15"],
  ["A37", 78.2, 162.9, 9.5, "pillA", "hole 2.4 3.6", "gloss", "pl", "#c4bad8", "a16"],
  ["A51", 73.6, 158.5, 8.5, "quadL", "hole 1.9 4", "prism", "pl", "#5b8fd0", "a10"],
  ["A71", 76, 163.6, 8.5, "quadL", "hole 1.9 4", "prism", "pl", "#d3d6da", "a10"],
  ["A52", 75.1, 159.9, 9, "quad", "hole 2.2 4", "matte", "pl", "#c2b5e2", "a11"],
  ["A72", 77.4, 165, 9, "quad", "hole 2.2 4", "matte", "pl", "#a9c9ec", "a11"],
  ["A53", 74.8, 159.6, 9, "quad", "hole 2.2 4", "matte", "pl", "#aecbe8", "a12"],
  ["A73", 76.1, 163.7, 9, "quad", "hole 2.2 3.6", "matte", "pl", "#dfe6e6", "a12"],
  ["A54", 76.7, 158.2, 9, "tri", "hole 2.7 4.2", "gloss", "pl", "#e0eab5", "a13"],
  ["A55", 77.4, 161.1, 9.5, "tri", "hole 2.4 3.8", "gloss", "alu", "#c5dbea", "a14"],
  ["A56", 77.5, 162.2, 9.5, "pillA", "hole 2.2 3.2", "gloss", "alu", "#9eada4", "a15"],
  ["A57", 76.8, 161.5, 9.5, "pillA", "hole 1.9 2.6", "gloss", "alu", "#afc7d3", "a16"],

  ["Pixel 9 Pro Fold", 77.1, 155.2, 9, "p9f", "bookR 3.6", "frost", "alu", "#ebe6df", "p14", 150.2],
  ["Pixel 10 Pro Fold", 76.3, 155.2, 9, "p9f", "bookR 3.6", "frost", "alu", "#a3a9b8", "p16", 150.4],
  ["Pixel 11 Pro Fold", 76, 155.2, 9, "p11f", "bookR 3.6", "frost", "alu", "#8c9178", "p17", 150.4],
  ["Pixel Fold", 79.5, 139.7, 9, "pf", "book 5.5", "frost", "alu", "#ebe6df", "p13", 158.7],
  ["Pixel 11 Pro XL", 76.6, 162.8, 14, "p11", "hole 1.9", "frost", "steel", "#8a8d72", "p17"],
  ["Pixel 11 Pro", 72, 152.8, 14, "p11", "hole 1.9", "frost", "steel", "#d98b78", "p17"],
  ["Pixel 11", 72, 152.8, 14, "p11", "hole 2.4", "gloss", "alu", "#a81c58", "p17"],
  ["Pixel 10a", 73, 153.9, 14, "p10a", "hole 3.6", "matte", "alu", "#7d92cf", "p16"],
  ["Pixel 10 Pro XL", 76.6, 162.8, 14, "p9pro", "hole 1.9", "frost", "steel", "#a3a9b8", "p16"],
  ["Pixel 10 Pro", 72, 152.8, 14, "p9pro", "hole 1.9", "frost", "steel", "#dcebd3", "p16"],
  ["Pixel 10", 72, 152.8, 14, "p10", "hole 2.4", "gloss", "alu", "#4c62a8", "p16"],
  ["Pixel 9a", 73.3, 154.7, 14, "p9a", "hole 3.8", "matte", "alu", "#a4a9cc", "p15"],
  ["Pixel 9 Pro XL", 76.6, 162.8, 14, "p9pro", "hole 1.9", "frost", "steel", "#949997", "p14"],
  ["Pixel 9 Pro", 72, 152.8, 14, "p9pro", "hole 1.9", "frost", "steel", "#f4ddec", "p14"],
  ["Pixel 9", 72, 152.8, 14, "p9", "hole 2.4", "gloss", "alu", "#df8c9d", "p14"],
  ["Pixel 8 Pro", 76.5, 162.6, 11.5, "p8p", "hole 2.4", "frost", "steel", "#93bbdf", "p14"],
  ["Pixel 8a", 72.7, 152.1, 12, "p8", "hole 4.2", "matte", "alu", "#b4dabd", "p14"],
  ["Pixel 8", 70.8, 150.5, 11.5, "p8", "hole 2.7", "gloss", "alu", "#f1ddd2", "p14"],
  ["Pixel 7 Pro", 76.6, 162.9, 7.5, "p7p", "hole 1.8 3", "gloss", "steel", "#898c8a", "p13"],
  ["Pixel 7a", 72.9, 152, 9, "p7", "hole 4 5", "gloss", "alu", "#dceffb", "p13"],
  ["Pixel 7", 73.2, 155.6, 8, "p7", "hole 3.1 4", "gloss", "alu", "#dfe3c4", "p13"],
  ["Pixel 6 Pro", 75.9, 163.9, 6.5, "p6p", "hole 1.7 3", "gloss", "steel", "#f5ecc8", "p12"],
  ["Pixel 6a", 71.8, 152.2, 8, "p6", "hole 3.7 4.6", "gloss", "alu", "#b9c6bb", "p12"],
  ["Pixel 6", 74.8, 158.6, 7.5, "p6", "hole 3 3.8", "gloss", "alu", "#fde4d2", "p12"],
  ["Pixel 5a", 73.7, 154.9, 9.5, "p5", "holeL 3.6 4.6", "matte", "pl", "#3a4040", "p11"],
  ["Pixel 5", 70.4, 144.7, 10.5, "p5", "holeL 3.2", "matte", "pl", "#b5c4b8", "p11"],
  ["Pixel 4a \\(5G", 74, 153.9, 9.5, "p5", "holeL 3.6 4.6", "matte", "pl", "#26282c", "p11"],
  ["Pixel 4a", 69.4, 144, 9.5, "p4a", "holeL 3.6 4.6", "matte", "pl", "#26282c", "p10"],
  ["Pixel 4 XL", 75.1, 160.4, 9.5, "p4", "tall 3 5", "frost", "ink", "#f2f2ef", "p10"],
  ["Pixel 4", 68.8, 147.1, 9.5, "p4", "tall 3 5", "frost", "ink", "#f4876b", "p10"],
  ["Pixel 3a XL", 76.1, 160.1, 9.5, "p3", "plainR 4 11.9", "matte", "pl", "#2b2c2e", "p10"],
  ["Pixel 3a", 70.1, 151.3, 9.5, "p3", "plainR 4 11.7", "matte", "pl", "#e0daed", "p10"],
  ["Pixel 3 XL", 76.7, 158, 9.5, "p3", "deep 3.3 8.5", "frost", "alu", "#f3f3f1", "p10"],
  ["Pixel 3", 68.2, 145.6, 9.5, "p3", "plainRS 2.9 10.3", "frost", "alu", "#ecd6cd", "p10"],
  ["Pixel 2 XL", 76.7, 157.9, 9.5, "p2", "plainRS 4.2 10.8", "unibody", "alu", "#f2f1ed", "p10"],
  ["Pixel 2(?!\\d)", 69.7, 145.7, 8.5, "p2", "plainS 3.7 17.5", "unibody", "alu", "#a9bccb", "p10"],
  ["Pixel XL$", 75.7, 154.7, 9.5, "p1", "plain 3.6 16.5", "unibody", "alu", "#2f3033", "p10"],
  ["Pixel$", 69.5, 143.8, 9.5, "p1", "plain 3.6 16.5", "unibody", "alu", "#dcdee1", "p10"],
  ["Pixel", 72, 152.8, 14, "p10", "hole 2.4", "gloss", "alu", "#7b8794", "p15"],

  ["razr\\+|razr (plus|ultra|60 ultra|50 ultra)", 74, 171.4, 10, "razrBig", "hole 2 2.4", "hide", "alu", "#3c4a6b", "p15"],
  ["razr", 74, 171.3, 10, "razr", "hole 2.4 3", "hide", "alu", "#e98f6f", "p15"],
  ["[Ee]dge", 73, 159.6, 9, "moto4", "hole 1.6 2.4", "hide", "alu", "#3a4660", "p14"],
  ["[Mm]oto ?g.*[Ss]tylus", 74.8, 162.4, 9.5, "moto4", "hole 2 3.4", "hide", "pl", "#c98b62", "p14"],
  ["[Mm]oto ?g.*[Pp]ower", 76.9, 167, 9.5, "moto4", "hole 2.4 4.6", "hide", "pl", "#6d7fa8", "p14"],
  ["[Mm]oto ?g.*[Pp]lay", 75, 163.8, 9.5, "moto2", "hole 2.6 5.5", "matte", "pl", "#2f3f63", "p13"],
  ["[Mm]oto", 75.5, 166, 9.5, "moto2", "hole 2.4 5", "matte", "pl", "#a9c0b2", "p15"],
  ["OnePlus 8T", 74.1, 160.7, 9, "op8t", "holeL 2.2 3.4", "frost", "alu", "#7fb8ae", "o11"],
  ["OnePlus 8", 72.9, 160.2, 9, "op8", "holeL 1.6 3", "frost", "alu", "#5c9f92", "o10"],
  ["OnePlus 9", 73.9, 161.5, 9, "op9", "holeL 1.9 3", "gloss", "alu", "#b9a9d3", "o11"],
  ["OnePlus 10", 73.9, 163, 9, "op10", "holeL 1.6 2.8", "frost", "alu", "#3f5b50", "o12"],
  ["OnePlus 11", 74.1, 163.1, 9, "op11", "holeL 1.6 2.6", "gloss", "alu", "#2f4a40", "o13"],
  ["OnePlus 12", 75.8, 164.3, 9, "op11", "hole 1.6 2.2", "frost", "alu", "#4f7568", "o14"],
  ["OnePlus 13", 76.5, 162.9, 10, "op13", "hole 1.6 1.9", "hide", "alu", "#2f4368", "o15"],
  ["OnePlus 15", 76.7, 161.4, 12, "op15", "hole 1.3 1.4", "frost", "alu", "#c9b9a8", "o16"],
  ["OnePlus Nord", 76, 165.5, 9, "nord", "hole 2.2 4.4", "shine", "pl", "#5b6470", "o13"],
  ["OnePlus", 75.8, 164.3, 9, "op11", "hole 1.6 2.2", "frost", "alu", "#3f4a55", "o14"],
  ["", 75, 160, 9.5, "tri", "hole 2.3 3.2", "frost", "alu", "#7f93a6", "p15"],
].map(([names, ...rest]) => [new RegExp(names, "i"), ...rest]);

// Cameras that reach across the whole back: the back goes in front of the screen
const PHONE_TURNED = /^(p6p?|p7p?|p8p?|p9|p9pro|p10|p11|plateau|air|flip\d?|razr|razrBig|op8)$/;

// Small drawing helpers. Every number is a millimetre.
const phMix = (a, b, t) => "#" + [1, 3, 5].map(i => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - t) + parseInt(b.slice(i, i + 2), 16) * t).toString(16).padStart(2, "0")).join("");
const phBright = (c) => (parseInt(c.slice(1, 3), 16) * .3 + parseInt(c.slice(3, 5), 16) * .59 + parseInt(c.slice(5, 7), 16) * .11) / 255;
const phStops = (list) => list.map(([at, color, see]) => `<stop offset="${at}" stop-color="${color}"${see === undefined ? "" : ` stop-opacity="${see}"`}/>`).join("");
const phLine = (id, x1, y1, x2, y2, ...list) => `<linearGradient id="${id}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${phStops(list)}</linearGradient>`;
const phGlow = (id, ...list) => `<radialGradient id="${id}">${phStops(list)}</radialGradient>`;
const phBox = (x, y, w, h, r, fill, more = "") => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" ${more}/>`;
const phDot = (x, y, r, fill, more = "") => `<circle cx="${x}" cy="${y}" r="${r}" fill="${fill}" ${more}/>`;
const phOval = (x, y, rx, ry, fill, more = "") => `<ellipse cx="${x}" cy="${y}" rx="${rx}" ry="${ry}" fill="${fill}" ${more}/>`;
const phTimes = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join("");

// The screen backgrounds, painted on a sheet of 100 by 216: one for each system version.
// They bring back the look of that time without copying the original pictures.
const PHONE_WALLS = (() => {
  const L = phLine, G = phGlow, B = phBox, D = phDot, O = phOval, N = phTimes;
  const full = (fill) => `<path d="M0 0h100v216H0z" fill="${fill}"/>`;
  const sheet = (id, defs, art) => `${defs}<symbol id="phw-${id}" viewBox="0 0 100 216" preserveAspectRatio="xMidYMid slice">${art}</symbol>`;
  const bg = (id, ...list) => L(id, 0, 0, .25, 1, ...list);
  const curve = (d, color, wide, see) => `<path d="${d}" fill="none" stroke="${color}" stroke-width="${wide}" stroke-opacity="${see}" stroke-linecap="round"/>`;
  // A closed fan of thin wedges, the way light turns around a folded sheet of paper
  const fan = (x, y, from, to, colors) => N(90, i => {
    const a = from + (to - from) * i / 90, b = from + (to - from) * Math.min(90, i + 2.5) / 90, t = i / 89 * (colors.length - 1), k = Math.min(colors.length - 2, Math.floor(t));
    const p = (v) => `${(x + 260 * Math.cos(v)).toFixed(1)} ${(y + 260 * Math.sin(v)).toFixed(1)}`;
    return `<path d="M${x} ${y}L${p(a)}L${p(b)}z" fill="${phMix(colors[k], colors[k + 1], t - k)}"/>`;
  });
  const silk = (a, b, n, colors, wide = 4) => N(n, i => {
    const t = i / (n - 1), p = a.map((v, k) => (v + (b[k] - v) * t).toFixed(1)), c = t * (colors.length - 1), k = Math.min(colors.length - 2, Math.floor(c));
    return `<path d="M${p[0]} ${p[1]}C${p.slice(2, 8).join(" ")}S${p.slice(8, 12).join(" ")}" fill="none" stroke="${phMix(colors[k], colors[k + 1], c - k)}" stroke-width="${wide}"/>`;
  });
  // OnePlus: every version has the same two sheets of cloth, in its own colors and direction
  const cloth = (v, turn, back, one, two) => sheet("o" + v, bg("wo" + v, [0, back[0]], [1, back[1]]), full(`url(#wo${v})`) + `<g transform="rotate(${turn} 50 108)">`
    + silk([-70, 20, -10, 90, 30, -20, 70, 50, 120, 150, 170, 70], [-70, 150, 0, 200, 25, 70, 60, 118, 110, 210, 170, 170], 84, one, 3) + silk([-70, 190, -10, 230, 30, 110, 75, 152, 120, 200, 170, 140], [-70, 290, 0, 300, 40, 220, 80, 250, 120, 300, 170, 260], 64, two, 3) + "</g>");
  const hill = (id, d, crest) => `<path d="${d}V216H0z" fill="url(#${id})"/>` + curve(d, crest, .5, .55);
  return [
    // iOS 7: soft blur with drifting circles
    sheet("i7", bg("wi7", [0, "#1fb5c9"], [.5, "#5b7fd6"], [1, "#b04fb0"]), full("url(#wi7)")
      + [[20, 40, 17], [70, 62, 25], [38, 112, 21], [84, 140, 15], [22, 172, 26], [66, 190, 18]].map(([x, y, r]) => D(x, y, r, "#fff", 'fill-opacity=".13"')).join("")),
    // iOS 8: a snowy mountain under the stars
    sheet("i8", bg("wi8", [0, "#070b26"], [.45, "#2b2f72"], [.75, "#8a5a9c"], [1, "#d98f8f"]) + G("wi8g", [0, "#cbb8ff", .55], [1, "#cbb8ff", 0]), full("url(#wi8)")
      + `<g transform="rotate(-52 50 60)">${O(50, 60, 95, 15, "url(#wi8g)")}${O(40, 58, 60, 7, "url(#wi8g)")}</g>`
      + N(46, i => D((i * 37.7) % 100, (i * 23.3) % 118, .3 + (i % 4) * .17, "#fff", `fill-opacity="${.5 + (i % 5) * .1}"`))
      + '<path d="M0 170l20-24 14 14 22-34 20 28 10-9 14 15v56H0z" fill="#3b3c6b"/><path d="M56 126l20 28-9-3-6 7-6-9-8 7-5-3z" fill="#eef0ff" fill-opacity=".85"/><path d="M20 146l14 14-8-1-5 5-9-4z" fill="#eef0ff" fill-opacity=".7"/><path d="M0 192l28-18 30 16 42-20v46H0z" fill="#15183a"/>'),
    // iOS 9: a colored plume on black
    sheet("i9", bg("wi9", [0, "#050507"], [1, "#101018"]) + L("wi9s", 0, 1, 1, 0, [0, "#2458d8"], [.35, "#8a3fd0"], [.65, "#f0486e"], [1, "#ffb64a"]), full("url(#wi9)")
      + N(30, i => curve(`M${46 + i * .3} 216C${20 + i * 1.2} ${170 - i} ${-8 + i * 4.2} ${120 - i * 1.3} ${2 + i * 3.4} ${52 + Math.abs(i - 13) * 2.6}`, "url(#wi9s)", 2.6, .34))),
    // iOS 10: a breaking wave
    sheet("i10", bg("wi10", [0, "#d5eef2"], [.35, "#7fc6d6"], [.6, "#1b8fa9"], [1, "#063f5c"]) + L("wi10w", 0, 0, 0, 1, [0, "#e9fbfb"], [.3, "#4fc0cb"], [1, "#0b5f7d"]), full("url(#wi10)")
      + '<path d="M0 104c22-22 48-34 76-20 13 7 18 20 9 27-7 5-15-1-11-8-14-8-36 10-42 34-3 13 4 25 14 33H0z" fill="url(#wi10w)"/>'
      + N(9, i => curve(`M${2 + i * 3} ${118 + i * 6}C${22 + i * 2} ${94 + i * 4} ${44 + i} ${84 + i * 3} ${66 - i * 2} ${92 + i * 2}`, "#fff", .9, .34 - i * .025))
      + '<path d="M0 104c22-22 48-34 76-20 13 7 18 20 9 27 3-10-4-18-14-22-24-9-48 3-71 22z" fill="#fff" fill-opacity=".85"/><path d="M0 170c30-10 60 8 100-6v52H0z" fill="#052f48" fill-opacity=".6"/>'),
    // iOS 11: broad rainbow stripes
    sheet("i11", ["#6cc04a", "#f6c12f", "#f08a2c", "#e2403f", "#9b45a8", "#2a94d6"].map((c, i) => L("wi11" + i, 0, 0, 1, 0, [0, phMix(c, "#ffffff", .22)], [1, phMix(c, "#000000", .25)])).join(""), full("#0b0b0d")
      + `<g transform="rotate(24 50 108)">${N(6, i => B(-60, 28 + i * 27, 230, 27.4, 0, `url(#wi11${i})`))}</g>`),
    // iOS 12: a marbled planet in the dark
    sheet("i12", `<clipPath id="wi12c">${D(20, 120, 78, "#000")}</clipPath>` + L("wi12", .2, 0, .8, 1, [0, "#7b63d8"], [.35, "#e7a24a"], [.6, "#c0459a"], [1, "#2b2a8c"]) + `<radialGradient id="wi12d" cx=".35" cy=".45" r=".68">${phStops([[0, "#fff", .12], [.75, "#000", 0], [1, "#05030f", .85]])}</radialGradient>`, full("#030305")
      + `<g clip-path="url(#wi12c)">${D(20, 120, 78, "url(#wi12)")}${N(16, i => curve(`M-70 ${48 + i * 10}C-20 ${22 + i * 12} 12 ${100 + i * 4} 42 ${66 + i * 9}S96 ${44 + i * 11} 110 ${80 + i * 7}`, ["#f6d27a", "#5a3fc0", "#f09ac8", "#7fd0f0"][i % 4], 1.2 + (i * 7 % 5), .62))}</g>` + D(20, 120, 78, "url(#wi12d)")),
    // iOS 13: folded sheets of light
    sheet("i13", bg("wi13", [0, "#140b1f"], [1, "#05060c"]) + [["#f7b267", "#c8324f"], ["#d9415c", "#5b1f6d"], ["#6c4bd0", "#1d2468"], ["#3f8fd8", "#0f2250"]].map((c, i) => L("wi13" + i, 0, 0, 1, .6, [0, c[0]], [1, c[1]])).join(""), full("url(#wi13)")
      + '<path d="M-10 190C10 120 40 80 120 40v44C64 104 30 140 14 216h-24z" fill="url(#wi130)"/><path d="M8 216C24 146 58 110 120 86v34C74 134 46 164 36 216z" fill="url(#wi131)"/><path d="M32 216c12-46 40-76 88-92v34c-34 10-54 28-62 58z" fill="url(#wi132)"/><path d="M56 216c8-26 28-46 64-56v56z" fill="url(#wi133)"/>'),
    // iOS 14: big circles laid over each other
    sheet("i14", bg("wi14", [0, "#2a1470"], [1, "#150a45"]) + L("wi14a", .8, 0, .2, 1, [0, "#9a7cf0"], [1, "#3d1f9c"]) + L("wi14b", 0, 0, .6, 1, [0, "#7a3fd0"], [1, "#ff5fd2"]) + L("wi14c", 0, 0, .7, 1, [0, "#ff9fb0"], [1, "#6a3fd8"]), full("url(#wi14)")
      + D(46, 112, 88, "url(#wi14a)", 'fill-opacity=".75"') + D(36, 104, 58, "url(#wi14b)") + D(52, 100, 34, "url(#wi14c)")),
    // iOS 15: slanted beams
    sheet("i15", bg("wi15", [0, "#15324f"], [1, "#07101c"]) + ["#f3b7c0", "#7fb4dc", "#2f6fa8", "#f7dcc8", "#4b86bd"].map((c, i) => L("wi15" + i, 0, 0, 0, 1, [0, c, .95], [.7, c, .35], [1, c, 0])).join(""), full("url(#wi15)")
      + `<g transform="rotate(28 50 40)">${[[-34, 26], [-6, 22], [18, 30], [50, 18], [70, 34]].map(([x, w], i) => B(x, -60 + i * 14, w, 230, w / 2, `url(#wi15${i})`)).join("")}</g>`),
    // iOS 16: glowing drops, one inside the other
    sheet("i16", G("wi16a", [0, "#ffd9a0"], [.4, "#f07a5a"], [.75, "#7a3f9c"], [1, "#2a1a4c"]) + G("wi16b", [0, "#a9c9ff"], [.5, "#5a6fd8"], [1, "#1a1a48"]), full("#07060c")
      + N(5, i => O(50, 64, 56 - i * 9, 66 - i * 11, "url(#wi16b)", `fill-opacity="${.28 + i * .14}"`)) + N(5, i => O(50, 168, 60 - i * 10, 62 - i * 11, "url(#wi16a)", `fill-opacity="${.28 + i * .14}"`))),
    // iOS 17: one wide sweep of silk
    sheet("i17", bg("wi17", [0, "#f7d9d6"], [.5, "#e79fa6"], [1, "#a8566f"]) + L("wi17a", 0, 0, 1, 1, [0, "#fff3ee"], [.5, "#f0a9ae"], [1, "#8d3f5c"]) + L("wi17b", 1, 0, 0, 1, [0, "#ffe5dc"], [.6, "#d9788a"], [1, "#6d2c4c"]), full("url(#wi17)")
      + '<path d="M-10 60C40 10 100 34 116 96c10 42-30 84-76 74C6 162-6 122 18 100c18-16 48-8 50 14 1 12-10 20-20 16 6-2 9-8 6-14-6-10-24-8-28 6-6 20 12 36 34 32 28-4 44-34 34-62C82 56 30 44-10 92z" fill="url(#wi17a)"/><path d="M-10 156c30 30 80 34 126-6v70H-10z" fill="url(#wi17b)"/>'),
    // iOS 18: two bright orbs that meet in the middle
    sheet("i18", bg("wi18", [0, "#0a2a86"], [.5, "#0b1f66"], [1, "#2a1a78"]) + L("wi18a", 0, 0, 0, 1, [0, "#7cc4ff"], [.45, "#2f7fe8"], [.8, "#0f2f8c"], [1, "#6fc0ff"]) + L("wi18b", 0, 0, 0, 1, [0, "#c9c4ff"], [.25, "#3a35a8"], [.6, "#7a6cf0"], [1, "#d0b8ff"]) + G("wi18g", [0, "#bfe6ff", .95], [1, "#6ab0ff", 0]), full("url(#wi18)")
      + D(50, 54, 49, "url(#wi18a)") + O(50, 78, 30, 24, "#081a56", 'fill-opacity=".6"') + D(50, 162, 49, "url(#wi18b)") + O(50, 137, 30, 22, "#17114f", 'fill-opacity=".6"') + O(50, 108, 72, 10, "url(#wi18g)")),
    // iOS 26: thick bent glass
    sheet("i26", bg("wi26", [0, "#a9cce6"], [.5, "#d9e9f4"], [1, "#eef5fa"]) + L("wi26a", 0, 0, 0, 1, [0, "#f7fcff"], [.5, "#bcd8ec"], [1, "#6f9fc4"]), full("url(#wi26)")
      + ["M-20 44H72q20 0 20 24t-20 24H26Q6 92 6 116t20 24h54q18 0 18 22v70", "M-20 172h38q18 0 18 20v40"].map(d => curve(d, "#5f92ba", 25, .5) + curve(d, "url(#wi26a)", 23, 1) + curve(d, "#fff", 9, .38)).join("")),
    // iOS 27: glowing seams between soft panels
    sheet("i27", bg("wi27", [0, "#4a1f2b"], [.5, "#2b0f18"], [1, "#4a1622"]) + L("wi27p", 0, 0, 0, 1, [0, "#ffb9c4", .3], [.3, "#ffb9c4", 0]), full("url(#wi27)")
      + N(5, i => `<path d="M${i % 2 ? -10 : 20} ${8 + i * 44}h${i % 2 ? 78 : 92}v44H${i % 2 ? -10 : 20}z" fill="url(#wi27p)"/>`)
      + ["M56 -4c14 12 14 26 4 38H4Q-6 36-6 56", "M42 40h20v14q0 20 42 20", "M-6 98q0-20 30-20h80", "M-6 122h70q36 0 36-22", "M-6 160q0-22 34-22h30q18 8 12 34H42v14q0 20 40 20h24"].map(d => curve(d, "#ff8fa3", 5, .16) + curve(d, "#ffc9d2", 1.1, .95)).join("")),

    // Android 6 on a Galaxy: pale cut paper
    sheet("a6", bg("wa6", [0, "#dfe9f2"], [1, "#9fb9d3"]), full("url(#wa6)") + '<path d="M0 0h100L44 92z" fill="#f6f9fc"/><path d="M100 0v118L44 92z" fill="#c3d5e6"/><path d="M0 0v150l44-58z" fill="#b3cade"/><path d="M0 150l44-58 24 124H0z" fill="#8fb0cf"/><path d="M44 92l56 26v98H68z" fill="#d6b98f"/><path d="M100 118v98H68z" fill="#e8d3b0"/>'),
    // Android 7: the edge of a planet just before sunrise
    sheet("a7", L("wa7", 0, 0, 0, 1, [0, "#01030a"], [.35, "#07163c"], [.62, "#1a4c9e"], [1, "#1a4c9e"]) + L("wa7r", 0, 0, 1, 0, [0, "#3f86e0", .15], [.45, "#9fd4ff"], [.62, "#fff"], [.78, "#8cc6ff"], [1, "#2f6fc8", .2]), full("url(#wa7)")
      + N(34, i => D((i * 41.3 + i * i * 3.1) % 100, (i * 17.9) % 112, .16 + (i % 5) * .08, "#fff", `fill-opacity="${.45 + (i % 4) * .16}"`)) + N(14, i => D(58, 316, 187 + i * 3.4, "none", `stroke="#7fb6ff" stroke-width=".35" stroke-opacity="${(.34 - i * .023).toFixed(3)}"`))
      + D(58, 316, 186, "#02040a", 'stroke="url(#wa7r)" stroke-width="2.6"') + D(58, 316, 184.4, "#02040a", 'stroke="#2a63b8" stroke-width="1.2" stroke-opacity=".6"') + N(9, i => D(58, 316, 182 - i * 2.2, "none", `stroke="#16356f" stroke-width="2.3" stroke-opacity="${(.5 - i * .055).toFixed(3)}"`))),
    // Android 8: lilac petals in mist
    sheet("a8", bg("wa8", [0, "#2c2457"], [.5, "#8a6fc0"], [1, "#e9b9cf"]) + L("wa8p", 0, 0, 1, 1, [0, "#f6e3ff", .75], [1, "#7a5fc0", .1]), full("url(#wa8)")
      + N(7, i => `<path transform="rotate(${-70 + i * 24} 50 170)" d="M50 170C18 128 24 66 50 34c26 32 32 94 0 136z" fill="url(#wa8p)" fill-opacity=".55"/>`)),
    // Android 9: a colored cloud with a fold of silk
    sheet("a9", bg("wa9", [0, "#1d2057"], [.42, "#5a5cba"], [.62, "#8d66c4"], [1, "#e58fc0"]) + G("wa9a", [0, "#c93fb4", .85], [1, "#c93fb4", 0]) + G("wa9b", [0, "#ffd3c4", .8], [1, "#ffd3c4", 0]) + G("wa9c", [0, "#6f8fe0", .55], [1, "#6f8fe0", 0]) + L("wa9s", 0, 0, 1, .3, [0, "#fff", 0], [.35, "#ffd9e6", .6], [.65, "#fff", .75], [1, "#ffd9e6", 0]), full("url(#wa9)")
      + O(26, 58, 58, 32, "url(#wa9c)") + O(74, 132, 44, 38, "url(#wa9a)") + O(17, 150, 38, 26, "url(#wa9b)") + O(58, 200, 70, 34, "url(#wa9b)")
      + N(15, i => curve(`M-6 ${121 + i * 2.2}C${20 + i * .7} ${104 + i * 3.7} ${37 - i * .4} ${161 - i * 1.3} ${63 + i * .4} ${144 - i * 2.2}S${94 + i * .3} ${112 + i * 3.2} 108 ${127 + i * 1.6}`, "url(#wa9s)", (2.4 - i * .1).toFixed(2), (.5 - i * .025).toFixed(2)))),
    // Android 10: folds of copper and blue silk
    sheet("a10", bg("wa10", [0, "#15213f"], [.5, "#2a1a30"], [1, "#0b1330"]), full("url(#wa10)")
      + silk([-20, 74, 14, 22, 36, 26, 58, 48, 98, 70, 125, 4], [-20, 196, 18, 150, 40, 128, 62, 146, 98, 176, 125, 128], 84, ["#2b1a2c", "#8f5348", "#dba48a", "#f7dcc6", "#a8644f", "#6b3440", "#d79a84", "#3a1c30"], 3)
      + silk([-20, 206, 20, 168, 40, 150, 64, 164, 98, 188, 125, 146], [-20, 290, 22, 252, 44, 236, 68, 248, 100, 268, 125, 236], 60, ["#0e1c44", "#355f9f", "#a9cbe8", "#4a7bbd", "#16295c", "#0a1230"], 2.8)),
    // Android 11: a violet haze with a soft round shadow
    sheet("a11", bg("wa11", [0, "#cbb9e6"], [.5, "#8f78bd"], [1, "#4a3a78"]) + L("wa11a", 0, 0, .4, 1, [0, "#f2e6fb"], [.55, "#a08bc9"], [1, "#4f3f82"]), full("url(#wa11)")
      + D(88, 22, 38, "url(#wa11a)", 'fill-opacity=".55"') + D(28, 122, 66, "url(#wa11a)") + D(96, 190, 52, "url(#wa11a)", 'fill-opacity=".7"')),
    // Android 12: a ribbon that turns from teal to red
    sheet("a12", bg("wa12", [0, "#0b1218"], [1, "#050507"]), full("url(#wa12)")
      + silk([44, -12, 104, 34, 4, 66, 30, 108, 62, 166, 4, 230], [112, -12, 132, 60, 62, 84, 86, 122, 118, 176, 78, 230], 70, ["#070b10", "#1c5f74", "#7cc4d4", "#bfe3e9", "#2b6f86", "#48203c", "#c9405f", "#f59a95", "#7a1c36", "#08060a"], 2.4)),
    // Android 13: dim globes stacked in the dark
    sheet("a13", `<radialGradient id="wa13" cx=".6" cy=".3" r=".75">${phStops([[0, "#fdf6e0"], [.4, "#c9b98a"], [.8, "#5a5138"], [1, "#2b2718"]])}</radialGradient>`, full("#0c0b0a")
      + D(30, 124, 36, "url(#wa13)", 'fill-opacity=".42"') + D(66, 190, 40, "url(#wa13)", 'fill-opacity=".62"') + D(62, 44, 43, "url(#wa13)") + D(72, 34, 27, "#fff8e4", 'fill-opacity=".32"')),
    // Android 14: a gray globe with a glowing yellow rim
    sheet("a14", bg("wa14", [0, "#c9c9c9"], [1, "#77777a"]) + L("wa14a", .1, 0, .7, 1, [0, "#dcdcda"], [.5, "#8f8f8f"], [1, "#58585c"]) + L("wa14r", 0, 0, 1, .5, [0, "#f6f19a"], [.6, "#efe67a", .7], [1, "#efe67a", 0]), full("url(#wa14)")
      + D(86, -4, 48, "url(#wa14a)") + D(40, 128, 74, "#f3ee8f", 'fill-opacity=".25"') + D(40, 128, 69, "url(#wa14a)", 'stroke="url(#wa14r)" stroke-width="7"')),
    // Android 15: two bubbles run into one shape
    sheet("a15", bg("wa15", [0, "#a9ccff"], [.5, "#7fb0fa"], [1, "#cfe4ff"]) + L("wa15a", .2, 0, .8, 1, [0, "#dcebff"], [.45, "#8ab8fb"], [.75, "#6aa2f4"], [1, "#dff0f2"]), full("url(#wa15)")
      + '<path d="M50 8c24 0 42 19 42 42 0 20-14 28-20 38-5 9 3 16 10 24 8 9 12 20 12 32 0 26-20 46-45 46S4 170 4 144c0-22 15-30 21-40 5-9-2-15-8-23C11 73 8 62 8 50 8 27 26 8 50 8z" fill="url(#wa15a)" stroke="#f3f9ff" stroke-opacity=".75" stroke-width="1.4"/>' + O(38, 36, 22, 16, "#fff", 'fill-opacity=".22"') + O(56, 172, 28, 13, "#fffbe6", 'fill-opacity=".35"')),
    // Android 16: a sheet folded around one corner
    sheet("a16", L("wa16", 1, 0, 0, 1, [0, "#23216b"], [.5, "#3d4fae"], [1, "#7fb0d8"]), fan(38, 84, -3.1416, 1.5708, ["#5a6cc0", "#86a9d8", "#a5d8bd", "#8cb6cf", "#5a6cc0", "#3a3f9c", "#23216b"]) + '<path d="M38 84h-60v150h60z" fill="url(#wa16)"/>'),
    // Android 17: wide loops in pink
    sheet("a17", bg("wa17", [0, "#f9d3e6"], [.5, "#f3a3c6"], [1, "#e9849a"]) + L("wa17a", 0, 0, 1, 1, [0, "#fff1f8"], [.5, "#d79be6"], [1, "#a566cf"]), full("url(#wa17)")
      + ["M-16 40C40 12 98 44 82 92S6 128 14 174s74 40 104 6", "M118 60C70 60 30 96 50 138s56 30 72 6"].map(d => curve(d, "#b8588f", 20, .22) + curve(d, "url(#wa17a)", 17, .92) + curve(d, "#fff", 3, .5)).join("")),

    // Android 10 on a Pixel: dunes in moonlight
    sheet("p10", bg("wp10", [0, "#0a1020"], [.45, "#3d4568"], [.7, "#b98a86"]) + L("wp10m", .2, 0, .8, 1, [0, "#fffaf0"], [1, "#d9c4ae"]) + L("wp10a", 0, 0, .3, 1, [0, "#c99a86"], [.5, "#4a3a50"]) + L("wp10b", 0, 0, .4, 1, [0, "#8f6a70"], [.55, "#241f38"]) + L("wp10c", 0, 0, .3, 1, [0, "#4c4058"], [.6, "#0c0d1c"]), full("url(#wp10)")
      + D(66, 50, 11, "url(#wp10m)") + hill("wp10a", "M0 122C24 100 40 116 58 108S88 92 100 100", "#ffe0c8") + hill("wp10b", "M0 142C30 150 44 118 70 126S92 142 100 138", "#f0c0ac") + hill("wp10c", "M0 172C20 152 48 176 100 156", "#b99ab0")),
    // Android 11: ridges fading into morning mist
    sheet("p11", bg("wp11", [0, "#f4dfc6"], [.4, "#f0b996"], [.6, "#d9a79a"]) + L("wp11s", 0, 0, 0, 1, [0, "#fff3dc"], [1, "#f6b27f"]) + ["#c3a7a2", "#8fa09c", "#5b7f7e", "#2f5358", "#142d35"].map((c, i) => L("wp11" + i, 0, 0, 0, 1, [0, c], [.5, phMix(c, "#f0c4a8", .34 - i * .07)])).join(""), full("url(#wp11)") + D(64, 68, 17, "url(#wp11s)")
      + hill("wp110", "M0 98L14 88 26 96 44 78 58 92 74 82 100 100", "#ffe9d6") + hill("wp111", "M0 116L18 104 34 118 52 100 70 116 86 106 100 114", "#f4d8c4") + hill("wp112", "M0 142L16 128 30 138 56 118 74 138 100 124", "#c9d2c8") + hill("wp113", "M0 164L24 146 46 164 66 150 100 168", "#8fb0ac") + hill("wp114", "M0 190L30 172 58 188 82 176 100 186", "#4f7a7c")),
    // Android 12: a flower up close
    sheet("p12", bg("wp12", [0, "#1c2b22"], [1, "#0c1510"]) + L("wp12a", 0, 0, 0, 1, [0, "#f7e3dc"], [.55, "#e0a394"], [1, "#8a3f3f"]) + L("wp12b", 0, 0, 0, 1, [0, "#fff1ea"], [.5, "#eebcaa"], [1, "#a5524a"]), full("url(#wp12)")
      + [[14, 96, "a"], [13, 70, "b"], [11, 46, "a"]].map(([n, l, g], k) => N(n, i => `<g transform="rotate(${(i * 360 / n + k * 11).toFixed(1)} 44 116)"><path d="M44 116C${44 - l * .3} ${116 - l * .45} ${44 - l * .2} ${116 - l * .95} 44 ${116 - l}C${44 + l * .2} ${116 - l * .95} ${44 + l * .3} ${116 - l * .45} 44 116z" fill="url(#wp12${g})" stroke="#5a2a2c" stroke-opacity=".4" stroke-width=".5"/><path d="M44 112L44 ${116 - l * .86}M44 112Q${44 - l * .1} ${116 - l * .5} ${44 - l * .07} ${116 - l * .8}M44 112Q${44 + l * .1} ${116 - l * .5} ${44 + l * .07} ${116 - l * .8}" fill="none" stroke="#8a3f3f" stroke-opacity=".28" stroke-width=".5"/></g>`)).join("")
      + D(44, 116, 13, "#4a2418") + N(70, i => D((44 + Math.sqrt(i) * 1.45 * Math.cos(i * 2.4)).toFixed(1), (116 + Math.sqrt(i) * 1.45 * Math.sin(i * 2.4)).toFixed(1), .75, i % 3 ? "#d9a04a" : "#f5d58a"))),
    // Android 13: a feather, every hair of it
    sheet("p13", bg("wp13", [0, "#1b333d"], [1, "#0b161c"]), full("url(#wp13)") + N(92, i => {
      const t = i / 91, x = 27 + 46 * t + 6 * Math.sin(t * 3), y = 204 - 176 * t, l = 46 * Math.sin(Math.PI * Math.min(1, t * .86 + .1)) + 3, c = phMix(phMix("#3f7384", "#dfe9e4", t), i % 2 ? "#0b161c" : "#ffffff", i % 2 ? .22 : .08), d = phMix(phMix("#a5764f", "#f0dcc0", t), i % 2 ? "#0b161c" : "#ffffff", i % 2 ? .26 : .06);
      const p = (v) => v.toFixed(1);
      return curve(`M${p(x)} ${p(y)}Q${p(x - l * .55)} ${p(y - l * .12)} ${p(x - l * .72)} ${p(y - l * .78)}`, c, 1.7, 1) + curve(`M${p(x)} ${p(y)}Q${p(x + l * .5)} ${p(y - l * .1)} ${p(x + l * .66)} ${p(y - l * .74)}`, d, 1.7, 1);
    }) + curve("M24 216Q42 160 52 118T76 22", "#f6ecd8", 1.2, 1)),
    // Android 14: a cut stone on dark ground
    sheet("p14", bg("wp14", [0, "#2c2226"], [1, "#120d10"]) + ["#f4c9bb", "#c9685f", "#8f3a40", "#e79a8b", "#5e2430", "#b5534f", "#f9e2d6"].map((c, i) => L("wp14" + i, i % 2, 0, 1 - i % 2, 1, [0, phMix(c, "#ffffff", .28)], [.5, c], [1, phMix(c, "#1a0a10", .4)])).join(""), full("url(#wp14)") + O(52, 192, 40, 5, "#000", 'fill-opacity=".35"')
      + [["52 26 30 50 50 62", 6], ["52 26 50 62 76 54", 0], ["52 26 76 54 88 74", 3], ["30 50 14 82 40 96", 1], ["30 50 50 62 40 96", 3], ["50 62 76 54 68 100", 6], ["50 62 40 96 68 100", 0], ["76 54 88 74 68 100", 5], ["14 82 40 96 20 142", 2], ["40 96 20 142 46 150", 5], ["40 96 68 100 46 150", 1], ["68 100 88 74 86 138", 4], ["68 100 86 138 46 150", 3], ["20 142 46 150 50 190", 4], ["46 150 86 138 50 190", 2]].map(([p, i]) => `<path d="M${p}z" fill="url(#wp14${i})" stroke="#fff" stroke-opacity=".34" stroke-width=".35" stroke-linejoin="round"/>`).join("")),
    // Android 15: rings running over dark water
    sheet("p15", bg("wp15", [0, "#14264a"], [.5, "#4a5a88"], [1, "#b98a90"]) + L("wp15r", 0, 0, .3, 1, [0, "#f7dcc8", .85], [.3, "#8fa3cf", .3], [.55, "#0a1530", .6], [1, "#ffd9c0", .7]) + L("wp15d", 0, 0, 0, 1, [0, "#fff"], [1, "#d9a58f"]), full("url(#wp15)")
      + N(15, i => O(54, 124, 8 + i * 7.6, 4.6 + i * 5, "none", `stroke="url(#wp15r)" stroke-width="${(1.3 + i * .16).toFixed(2)}" stroke-opacity="${(1 - i * .05).toFixed(2)}"`)) + O(54, 124, 3.4, 2.3, "url(#wp15d)") + D(54, 108, 2.1, "url(#wp15d)")),
    // Android 16: ribbons of paper crossing
    sheet("p16", bg("wp16", [0, "#141c40"], [1, "#0a0f26"]), full("url(#wp16)") + [[-34, "#5f7fd6"], [0, "#9ab4ec"], [34, "#bcd58e"], [68, "#dd9ab2"]].map(([x, c]) => silk([x, -10, x + 44, 46, x - 30, 92, x + 2, 138, x + 34, 186, x + 6, 230], [x + 32, -10, x + 78, 46, x + 6, 92, x + 38, 138, x + 70, 186, x + 42, 230], 24, [phMix(c, "#0a0f26", .75), phMix(c, "#0a0f26", .25), c, phMix(c, "#ffffff", .6), c], 2.3)).join("")),
    // Android 17: glass beads pressed together
    sheet("p17", bg("wp17b", [0, "#5a1c40"], [1, "#1e0a1c"]) + `<radialGradient id="wp17" cx=".34" cy=".26" r=".82">${phStops([[0, "#fff", .85], [.16, "#fff", .3], [.5, "#fff", 0], [.82, "#2a0a26", .55], [1, "#ffd9e6", .4]])}</radialGradient>`, full("url(#wp17b)")
      + [[24, 30, 30, "#c9606f"], [80, 42, 27, "#cf9470"], [50, 92, 28, "#a5386a"], [8, 124, 23, "#c78497"], [90, 126, 25, "#80306e"], [42, 168, 29, "#c99a62"], [92, 190, 27, "#b04462"], [4, 208, 21, "#8c3a7a"]].map(([x, y, r, c]) => O(x + 2, y + 4, r, r, "#000", 'fill-opacity=".3"') + D(x, y, r, c) + D(x, y, r, "url(#wp17)")).join("")),

    // OnePlus
    cloth(10, 28, ["#1a0c10", "#07060a"], ["#1a0a0e", "#8c1f24", "#e8583a", "#ffc48a", "#b5302c", "#4a1020", "#14080e"], ["#0a0a1c", "#28408c", "#7fb4e6", "#24347a", "#0a0818"]),
    cloth(11, -24, ["#0d1f24", "#081014"], ["#0c2026", "#1f6a6c", "#8fd0c0", "#eef3dc", "#4a9a92", "#12383e"], ["#13242c", "#c08a5a", "#f3d9ae", "#8a5638", "#1a1418"]),
    cloth(12, 40, ["#0e1a14", "#050806"], ["#07100c", "#1f4a38", "#6fa386", "#d6e6cf", "#2f6650", "#0b1c14"], ["#070c0a", "#2c5a48", "#94c4a4", "#1c4032", "#050807"]),
    cloth(13, -38, ["#0c1012", "#040506"], ["#07090a", "#23423c", "#4f8478", "#c4d8cc", "#1c3832", "#080b0b"], ["#060708", "#3a3f44", "#a9b2b4", "#30363a", "#060708"]),
    cloth(14, 16, ["#e9d3b4", "#a87a55"], ["#c79a6c", "#f3dfc0", "#a87048", "#e2bd90", "#7a4c32", "#cfa278"], ["#1f3f44", "#6fa09c", "#d3e2d3", "#3a6a6c", "#142c32"]),
    cloth(15, -14, ["#0a1a3c", "#050a18"], ["#0a1738", "#1f56b8", "#8cc6f6", "#f2f7fb", "#3a7cd6", "#0e2458"], ["#160c16", "#c04a2a", "#ffb070", "#7a2a28", "#0c0812"]),
    cloth(16, 52, ["#d8c9b8", "#8a7668"], ["#a08c7c", "#f0e6da", "#b8a08e", "#e4d4c4", "#75604f", "#c4ae9c"], ["#2c2440", "#8478ac", "#dcd4ea", "#544880", "#1a162c"]),
  ].join("");
})();

// What all pictures share, put on the page once
const PHONE_DEFS = `<svg class="phone-defs" aria-hidden="true" style="position:absolute;width:0;height:0;overflow:hidden"><defs>${PHONE_WALLS}`
  + phLine("phSteel", 0, 0, 1, 0, [0, "#6d7178"], [.02, "#f4f5f7"], [.06, "#8d929a"], [.5, "#c9ccd1"], [.94, "#8d929a"], [.98, "#f4f5f7"], [1, "#5d6168"])
  + phLine("phRing", 0, 0, .7, 1, [0, "#a4a8b0"], [.3, "#4c5057"], [.7, "#2a2c31"], [1, "#74787f"])
  + `<radialGradient id="phLens" cx=".5" cy=".5" r=".55">${phStops([[0, "#1f2023"], [.45, "#121315"], [.8, "#09090b"], [1, "#040405"]])}</radialGradient>`
  + phGlow("phEye", [0, "#17181c"], [.6, "#0b0c0e"], [1, "#07080a", 0])
  + phLine("phSheet", 0, 0, .75, 1, [0, "#fff", .2], [.3, "#fff", .08], [.5, "#fff", 0], [.8, "#fff", 0], [1, "#fff", .07])
  + phLine("phBevel", 0, 0, .7, 1, [0, "#fff", .85], [.35, "#fff", .15], [.65, "#000", .3], [1, "#fff", .4])
  + phLine("phDome", 0, 0, .7, 1, [0, "#fff", .15], [.4, "#fff", .02], [1, "#000", .12])
  + phLine("phLip", 0, 0, .55, 1, [0, "#fff", .1], [.55, "#fff", .03], [.85, "#fff", .5], [1, "#fff", .22])
  + phLine("phSky", 0, 0, .12, 1, [0, "#fff", .2], [.36, "#fff", .05], [.5, "#000", .02], [1, "#000", .2])
  + `<radialGradient id="phLamp">${phStops([[0, "#fbfaf5"], [.55, "#e6e4dd"], [1, "#b9b8b2"]])}</radialGradient>`
  + phLine("phGlassy", 0, 0, .5, 1, [0, "#fff", .16], [.5, "#fff", .02], [1, "#fff", 0])
  + phLine("phFlash", 0, 0, 1, 1, [0, "#efe5c6"], [.5, "#d8c696"], [1, "#b39a63"])
  + phLine("phRim", 0, 0, 0, 1, [0, "#6a6d74"], [.15, "#1a1b1f"], [.8, "#222428"], [1, "#8b8f96"])
  + phLine("phEdge", 0, 0, .4, 1, [0, "#fff", .75], [.4, "#fff", .12], [.75, "#000", .12], [1, "#000", .35])
  + phLine("phRoll", 0, 0, 1, 0, [0, "#000", .5], [.018, "#fff", .5], [.034, "#fff", .26], [.05, "#000", .32], [.08, "#000", .14], [.13, "#000", 0], [.87, "#000", 0], [.93, "#000", .16], [.965, "#fff", .22], [1, "#000", .5])
  + phLine("phGloss", 0, 0, 1, .3, [0, "#fff", .1], [.1, "#fff", .3], [.24, "#fff", .22], [.4, "#fff", .03], [.7, "#000", 0], [1, "#000", .08])
  + `<radialGradient id="phFrost" cx=".22" cy=".12" r="1.05">${phStops([[0, "#fff", .36], [.45, "#fff", .08], [.7, "#000", 0], [1, "#000", .16]])}</radialGradient>`
  + phLine("phShine", 0, 0, 1, 0, [0, "#000", .12], [.04, "#fff", .1], [.1, "#fff", .42], [.17, "#fff", .32], [.24, "#fff", .08], [.6, "#fff", 0], [.88, "#fff", .06], [.94, "#fff", .4], [1, "#000", .12])
  + phLine("phMetal", 0, 0, 1, 0, [0, "#000", .22], [.12, "#fff", .22], [.38, "#fff", .02], [.62, "#000", .05], [.86, "#fff", .14], [1, "#000", .24])
  + phLine("phBend", 0, 0, 1, 0, [0, "#000", .55], [.012, "#fff", .4], [.03, "#fff", .08], [.05, "#fff", 0], [.95, "#fff", 0], [.97, "#fff", .06], [.988, "#fff", .32], [1, "#000", .55])
  + phLine("phAura", 0, 0, 1, 1, [0, "#7fd6f0", .75], [.28, "#cfe6ff", .3], [.5, "#f2b8dc", .7], [.72, "#f6e3a0", .55], [1, "#8fa8f0", .75])
  + '<pattern id="phBrush" width="6" height=".9" patternUnits="userSpaceOnUse"><path d="M0 .2h6" stroke="#fff" stroke-opacity=".13" stroke-width=".16"/><path d="M0 .62h6" stroke="#000" stroke-opacity=".1" stroke-width=".16"/></pattern>'
  + (() => {
    let seed = 7; const any = (n) => (seed = seed * 16807 % 2147483647) % 1000 / 1000 * n;
    const dust = (n) => phTimes(n, () => `M${any(8.8).toFixed(2)} ${any(8.8).toFixed(2)}h.13v.13h-.13z`);
    return `<pattern id="phGrain" width="9" height="9" patternUnits="userSpaceOnUse"><path d="${dust(150)}" fill="#000" fill-opacity=".17"/><path d="${dust(150)}" fill="#fff" fill-opacity=".24"/></pattern>`;
  })()
  + '<pattern id="phStripe" width="2.4" height="4" patternUnits="userSpaceOnUse"><path d="M.6 0v4" stroke="#fff" stroke-opacity=".34" stroke-width=".5"/><path d="M1.6 0v4" stroke="#000" stroke-opacity=".1" stroke-width=".6"/></pattern>'
  + '<pattern id="phHide" width="4.6" height="4" patternUnits="userSpaceOnUse"><path d="M0 1q1.1-1.2 2.3 0t2.3 0M-1.1 3q1.1-1.2 2.3 0t2.3 0 2.3 0" fill="none" stroke="#000" stroke-opacity=".2" stroke-width=".42"/><path d="M0 1.5q1.1-1.2 2.3 0t2.3 0M-1.1 3.5q1.1-1.2 2.3 0t2.3 0 2.3 0" fill="none" stroke="#fff" stroke-opacity=".2" stroke-width=".3"/></pattern>'
  + "</defs></svg>";
if (typeof document !== "undefined") document.body.insertAdjacentHTML("afterbegin", PHONE_DEFS);

// A lens as it looks in a close-up photo: a thin metal ring, a wide sheet of nearly black glass, and deep inside
// a small dark lens that hardly shows. Real lenses have no bright colors, only a faint coating and a dull reflection.
function phLens(x, y, r, ring = "url(#phRing)") {
  const s = Math.sin(x * 7.3 + y * 3.1), t = Math.cos(x * 2.7 + y * 5.9), coat = s > .35 ? "#3a4152" : s < -.35 ? "#453c48" : "#38454a", ix = x + s * r * .05, iy = y + t * r * .04;
  return phDot(x + r * .1, y + r * .24, r * 1.1, "#000", 'fill-opacity=".1"') + phDot(x + r * .05, y + r * .13, r * 1.05, "#000", 'fill-opacity=".2"')
    + phDot(x, y, r, ring) + phDot(x, y, r * .98, "none", `stroke="url(#phBevel)" stroke-width="${(r * .05).toFixed(2)}"`) + phDot(x, y, r * .895, "#0b0b0d", `stroke="#000" stroke-opacity=".55" stroke-width="${(r * .035).toFixed(2)}"`)
    + phDot(x, y, r * .87, "url(#phLens)") + phDot(ix, iy, r * .4, "#111214", `stroke="#2b2d31" stroke-width="${(r * .03).toFixed(2)}"`) + phDot(ix, iy, r * .27, "#060607", `stroke="#1f2124" stroke-width="${(r * .03).toFixed(2)}"`)
    + phOval(ix - r * .05, iy + r * .06, r * .15, r * .12, coat, 'fill-opacity=".6"') + phOval(ix - r * .1, iy - r * .09, r * .055, r * .028, "#c9ccd0", `fill-opacity=".5" transform="rotate(${Math.round(-35 + s * 20)} ${ix.toFixed(2)} ${iy.toFixed(2)})"`)
    + phDot(x, y, r * .87, "url(#phSheet)");
}

// A lens that sits behind a sheet of dark glass, where little more than a dull glint can be seen
function phEye(x, y, r) {
  const s = Math.sin(x * 5.1 + y), t = Math.cos(x * 3.7 + y * 2), coat = s > .2 ? "#2f3a58" : t > 0 ? "#3b3348" : "#2a4056";
  return phDot(x, y, r, "url(#phEye)") + phDot(x, y, r * .62, "#050507", 'stroke="#24262b" stroke-width=".22"') + phDot(x, y, r * .4, "#0a0b0d", 'stroke="#1b1d21" stroke-width=".16"') + phOval(x + s * r * .07, y - r * .05 + t * r * .05, r * .24, r * .19, coat, 'fill-opacity=".62"')
    + phOval(x + r * (.08 + t * .06), y - r * (.09 + s * .06), r * .07, r * .045, "#d3d6dc", 'fill-opacity=".7"');
}

// The flash is milky plastic with a faint warm chip behind it, the sensor a dull dark window
const phFlash = (x, y, r = 1.7) => phDot(x, y, r * 1.12, "#000", 'fill-opacity=".16"') + phDot(x, y, r, "url(#phLamp)", 'stroke="#8b8b88" stroke-opacity=".6" stroke-width=".18"') + phDot(x, y, r * .62, "none", 'stroke="#a9a69c" stroke-opacity=".5" stroke-width=".16"') + phDot(x, y, r * .3, "#e2d3a6", 'fill-opacity=".75"');
const phSensor = (x, y, r = 1.7) => phDot(x, y, r, "#1b1f20", 'stroke="#000" stroke-opacity=".45" stroke-width=".2"') + phDot(x, y, r * .8, "url(#phSheet)");
// The shadow of something that swells out of the back, without a hard line around it
const phSwell = (x, y, w, h, r) => phTimes(4, i => phBox(x - 1.2 + i * .3, y - .5 + i * .3, w + 2.4 - i * .6, h + 2.3 - i * .6, r + 1.2 - i * .3, "#000", 'fill-opacity=".055"'));
// A raised part of the back
const phBump = (x, y, w, h, r, fill, more = "") => phSwell(x, y, w, h, r) + phBox(x, y, w, h, r, fill, more) + phBox(x, y, w, h, r, "url(#phDome)") + phBox(x + .15, y + .15, w - .3, h - .3, r - .15, "none", 'stroke="url(#phBevel)" stroke-opacity=".55" stroke-width=".3"');
// Stronger color, the way glass looks where it is clear and not frosted
const phDeep = (c, t) => phMix(c, "#" + [1, 3, 5].map(i => Math.round(parseInt(c.slice(i, i + 2), 16) ** 2 / 255).toString(16).padStart(2, "0")).join(""), t);
// Camera glass that is one piece with the back. Clear on phones with a frosted back, frosted on phones with a shiny back.
const phIsle = (x, y, w, h, r, color, clear) => phSwell(x, y, w, h, r) + phBox(x, y, w, h, r, clear ? phDeep(color, .38) : phMix(color, "#ffffff", .1))
  + phTimes(4, i => phBox(x + .15 + i * .35, y + .15 + i * .35, w - .3 - i * .7, h - .3 - i * .7, r - .15 - i * .35, "none", `stroke="${clear ? phDeep(color, 1) : "#ffffff"}" stroke-opacity="${(clear ? .3 : .16) - i * .035}" stroke-width=".5"`))
  + (clear ? phBox(x, y, w, h, r, "url(#phDome)") : phBox(x, y, w, h, r, "url(#phFrost)", 'fill-opacity=".6"') + phBox(x, y, w, h, r, "url(#phGrain)", 'fill-opacity=".8"')) + phBox(x + .5, y + .5, w - 1, h - 1, r - .5, "none", 'stroke="url(#phLip)" stroke-width=".45"');
// A dark sheet of glass that lies flat in the back
const phPane = (x, y, w, h, r) => phBox(x, y, w, h, r, "url(#phRim)") + phBox(x + .25, y + .25, w - .5, h - .5, r - .25, "#07080b") + phBox(x + .25, y + .25, w - .5, h - .5, r - .25, "url(#phGlassy)");

function phCamera(kind, w, h, color, tone, wall, clear) {
  const L = phLens, E = phEye, F = phFlash, S = phSensor, dark = phBright(color) < .32, mid = w / 2;
  const lift = phMix(color, "#ffffff", dark ? .07 : .1), deep = phMix(color, "#000000", .16), own = phMix(color, "#e4e6e8", dark ? .2 : .45), ring = phMix(color, "#e4e6e8", dark ? .12 : .4), pro = phMix(color, "#d6d5d1", dark ? .28 : .5);
  const row = (n, f) => phTimes(n, f), print = (x, y, r) => phDot(x, y, r, "none", 'stroke="#000" stroke-opacity=".28" stroke-width=".4"') + phDot(x, y, r, "#000", 'fill-opacity=".05"');
  const cover = (x, y, cw, ch, r) => phPane(x, y, cw, ch, r) + `<svg x="${x + .8}" y="${y + .8}" width="${cw - 1.6}" height="${ch - 1.6}"><use href="#phw-${wall}"/></svg>`;
  switch (kind) {
    // iPhone
    case "one5": return phDot(8.6, 8.4, 3.5, "url(#phRing)") + phDot(8.6, 8.4, 3, "#07080b") + E(8.6, 8.4, 2.8) + phDot(14, 8.4, .5, "#222") + phBox(16.4, 6.7, 2.7, 3.6, 1.3, "url(#phFlash)");
    case "one": return L(11.4, 10.8, 4.8, ring) + phDot(18.3, 10.8, .45, "#222") + F(22.6, 10.8);
    case "two": return phBump(5, 5, 25, 11.6, 5.8, lift) + L(11, 10.8, 4.5, ring) + L(24, 10.8, 4.5, ring) + F(35.5, 10.8);
    case "xr": return L(12.8, 13.2, 6.4, ring) + phDot(12.8, 21.4, .45, "#333") + F(12.8, 25.2, 1.9);
    case "x": return phBump(6.4, 6.2, 11.6, 26.4, 5.8, phMix(color, "#1a1b1f", .82)) + E(12.2, 12.4, 4.9) + F(12.2, 19.4, 1.7) + E(12.2, 26.4, 4.9);
    case "sq2": return phIsle(4.6, 4.6, 29, 29, 8.2, color, false) + L(12.6, 12.4, 5.9, ring) + L(12.6, 25.8, 5.9, ring) + F(26, 19.1, 2) + phDot(26, 12.2, .5, "#333");
    case "diag": return phIsle(4.4, 4.4, 30.4, 30.4, 8.8, color, clear) + L(12.7, 12.7, 7, ring) + L(26.5, 26.5, 7, ring) + F(26.6, 12.4, 1.9) + phDot(12.7, 27, .4, "#222");
    case "pro11": case "pro12": case "pro13": case "pro14": {
      const [side, r] = { pro11: [31, 6.3], pro12: [31.6, 6.6], pro13: [35.6, 7.6], pro14: [37.6, 8] }[kind], a = 4 + side * .255, b = 4 + side * .745;
      return phIsle(4, 4, side, side, side * .29, color, true) + L(a, a, r, pro) + L(a, b, r, pro) + L(b, 4 + side / 2, r, pro) + F(b, 4 + side * .14, 1.8) + (kind === "pro11" ? "" : S(b, 4 + side * .86, 1.9));
    }
    case "pill16": return phIsle(4.3, 3.5, 18.2, 36.4, 9.1, color, true) + L(13.4, 12.6, 7.9, ring) + L(13.4, 30.8, 7.9, ring) + phDot(20.6, 21.7, .35, "#1a1a1c") + F(29.4, 21.7, 2);
    case "plateau": return phBox(4.2, 47, w - 8.4, h - 51.4, 10.5, phMix(color, "#ffffff", .12), 'stroke="#000" stroke-opacity=".2" stroke-width=".3"') + phBox(4.2, 47, w - 8.4, h - 51.4, 10.5, "url(#phFrost)")
      + phBump(2.6, 2.6, w - 5.2, 41, 12.5, lift) + L(13.8, 13.8, 8.2, pro) + L(13.8, 32.4, 8.2, pro) + L(32, 23.1, 8.2, pro) + F(w - 11, 12, 2.2) + phDot(w - 11, 23.1, .5, "#222") + S(w - 11, 34.2, 2.3);
    case "air": return phBump(2.6, 2.6, w - 5.2, 23.6, 11.8, lift) + L(14.6, 14.4, 8.3, pro) + phDot(27.6, 14.4, .5, "#333") + F(w - 13, 14.4, 2.1);
    case "duo": return phBump(3.6, 4, 47, 18, 9, lift) + L(13, 13, 7) + L(29.6, 13, 7) + F(43, 13, 1.9);

    // Galaxy S and Note
    case "s7": return phBump(mid - 7, 11, 14, 14, 3.4, "#15161a") + L(mid, 18, 5.6) + F(mid + 13, 14.8, 1.5) + phBox(mid + 11.4, 18, 3.2, 5, 1, "#1a1012", 'stroke="#555" stroke-width=".2"');
    case "s8": return phBump(mid - 6.8, 9.8, 13.6, 13.6, 3.2, "#111216") + E(mid, 16.6, 5.6) + phPane(mid + 9.4, 9.8, 8, 13.6, 3.2) + phPane(mid - 13.6, 9.8, 4.4, 13.6, 2) + F(mid - 11.4, 13.2, 1.4) + phDot(mid - 11.4, 19.4, .9, "#6b2230");
    case "s9": return phBump(mid - 6.8, 9.6, 13.6, 25.6, 3.4, "#0b0c10") + E(mid, 16.6, 5.6) + phBox(mid - 4.6, 24.8, 9.2, 8, 2.8, "#1d1f24", 'stroke="#4d515a" stroke-width=".3"') + phPane(mid + 9.4, 9.6, 4.4, 13.6, 2) + F(mid + 11.6, 13, 1.4) + phDot(mid + 11.6, 19.2, .9, "#6b2230");
    case "s9p": return phBump(mid - 6.8, 9.6, 13.6, 38, 3.4, "#0b0c10") + E(mid, 16.6, 5.6) + E(mid, 29, 5.6) + phBox(mid - 4.6, 37.4, 9.2, 8, 2.8, "#1d1f24", 'stroke="#4d515a" stroke-width=".3"') + phPane(mid + 9.4, 9.6, 4.4, 13.6, 2) + F(mid + 11.6, 13, 1.4) + phDot(mid + 11.6, 19.2, .9, "#6b2230");
    case "s10": case "s10e": {
      const n = kind === "s10" ? 3 : 2, sw = n * 10.9 + 11.2, x = mid - sw / 2;
      return phPane(x, 17.4, sw, 11.6, 3.3) + row(n, i => E(x + 5.9 + i * 10.9, 23.2, 2.9)) + phBox(x + sw - 10.4, 21.6, 3.3, 3.3, 1, "url(#phFlash)") + phBox(x + sw - 5.8, 20.1, 2.8, 6.3, .7, "#46484e") + phBox(x + sw - 5.8, 20.1, 2.8, 1.6, .5, "#54718f");
    }
    case "n8": return phPane(mid - 21, 11, 42, 13.6, 2.6) + E(mid - 14.4, 17.8, 5) + E(mid - 3, 17.8, 5) + phBox(mid + 4.4, 14, 3, 3, .8, "url(#phFlash)") + phDot(mid + 5.9, 20.6, .9, "#6b2230") + phBox(mid + 10.6, 12.6, 8, 10.6, 2.4, "#1d1f24", 'stroke="#4d515a" stroke-width=".3"');
    case "n9": return phPane(mid - 17, 11.6, 34, 12.6, 2.6) + E(mid - 10.6, 17.9, 4.8) + E(mid + .8, 17.9, 4.8) + phBox(mid + 9.2, 14.4, 3, 3, .8, "url(#phFlash)") + phDot(mid + 10.7, 20.9, .9, "#6b2230") + phBox(mid - 6, 27, 12, 6.4, 2.6, "#14161b", 'stroke="#4d515a" stroke-width=".35"');
    case "n10": case "n10p": return phPane(5.6, 6.4, 12.6, 41, 6.3) + row(3, i => E(11.9, 14 + i * 12.8, 4.8)) + F(23.6, 12.6, 1.8) + (kind === "n10p" ? S(23.6, 20.6, 1.8) + S(23.6, 28.6, 1.8) : "");
    case "s20": return phPane(4.6, 5.6, 19.6, 37.6, 5.4) + row(3, i => E(12.4, 12.8 + i * 11.8, 4.8)) + phBox(19.2, 11.4, 2.6, 2.6, .8, "url(#phFlash)");
    case "s20p": return phPane(4.6, 5.6, 23.4, 38.6, 5.4) + row(3, i => E(12.6, 13 + i * 12, 5)) + phBox(21.6, 11.6, 2.8, 2.8, .8, "url(#phFlash)") + E(23, 25, 2.4);
    case "u20": return phPane(4.6, 5.6, 27.6, 48, 5.6) + E(14, 15, 6.6) + E(14, 30, 6) + phBox(7.4, 38.6, 13.4, 11, 2.6, "#0d0f15", 'stroke="#262b36" stroke-width=".4"') + phBox(10.6, 41.2, 7, 5.8, 1.2, "#1c2338") + phDot(15.6, 43, .5, "#dfe6ff") + phBox(24.2, 11.4, 3, 3, .9, "url(#phFlash)") + E(25.7, 24, 2.4);
    case "s20fe": return phBump(5, 6, 17.6, 39, 5.4, phMix(color, "#26282c", .35)) + L(13.8, 13.6, 5.4) + L(13.8, 25.6, 5.4) + L(13.8, 37.2, 4.6) + F(27.2, 13, 1.7);
    case "n20": return phBump(5, 6, 17.6, 41, 5, phMix(color, "#26282c", .3)) + row(3, i => L(13.8, 14 + i * 12.4, 5.3)) + F(27.2, 13, 1.7);
    case "n20u": return phBump(4.6, 5.4, 27.6, 53, 5.4, phMix(color, "#1d1a1a", .3)) + row(3, i => L(14.6, 15.6 + i * 16, 7.3, "#b98f7c")) + F(26.8, 14.6, 1.7) + S(26.8, 31.6, 1.8) + S(26.8, 39.6, 1.4);
    case "contour": return `<path d="M.9 9.4Q.9 .9 9.4 .9H16q6.6 0 6.6 6.6v35.6q0 6.4-6.4 6.4H.9z" fill="#000" fill-opacity=".22" transform="translate(.5 .7)"/><path d="M.9 9.4Q.9 .9 9.4 .9H16q6.6 0 6.6 6.6v35.6q0 6.4-6.4 6.4H.9z" fill="${tone || phMix(color, "#8a8d93", .22)}" stroke="url(#phEdge)" stroke-width=".4"/>` + row(3, i => L(12, 11.4 + i * 13.6, 5.7)) + F(27.4, 11.4, 1.8);
    case "contourU": return `<path d="M.9 9.4Q.9 .9 9.4 .9H28q7 0 7 7v41q0 6.6-6.6 6.6H.9z" fill="#000" fill-opacity=".25" transform="translate(.5 .7)"/><path d="M.9 9.4Q.9 .9 9.4 .9H28q7 0 7 7v41q0 6.6-6.6 6.6H.9z" fill="${phMix(color, "#6a6d74", .2)}" stroke="url(#phEdge)" stroke-width=".4"/>` + row(3, i => L(12.4, 12.4 + i * 15.6, 6.4)) + F(27, 9.4, 1.6) + S(27, 17.4, 1.8) + L(27, 29.4, 5.2) + S(27, 42, 1.6);
    case "ultra": return row(3, i => L(14.2, 14.6 + i * 16.2, 7, own)) + F(30.6, 13, 1.7) + S(30.6, 20.6, 2.6) + L(30.6, 33.4, 5.2, own) + S(30.6, 45, 1.4);
    case "ultraPill": return phBump(5, 5.4, 19.4, 52.4, 9.7, lift) + row(3, i => L(14.7, 15.2 + i * 16.4, 7.4)) + F(31.4, 13, 1.7) + S(31.4, 20.6, 2.6) + L(31.4, 33.4, 5);
    case "tri": return row(3, i => L(13.8, 14 + i * 14.6, 6.3, own)) + F(26.6, 13.4, 1.8);
    case "pill3": return phBump(5.6, 5.8, 17, 45, 8.5, lift) + row(3, i => L(14.1, 14.4 + i * 13.9, 6.3)) + F(28.4, 13.4, 1.8);
    case "edge2": return phBump(5.4, 5.6, 17.6, 33, 8.8, lift) + L(14.2, 14.6, 6.8) + L(14.2, 29.6, 6.8) + F(28.8, 13.6, 1.8);

    // Galaxy A
    case "triSlab": return phBox(6, 6.2, 15.6, 45, 7.8, deep, 'fill-opacity=".55"') + row(3, i => L(13.8, 14.2 + i * 14.4, i === 2 ? 5 : 6, own)) + F(27, 13.6, 1.8);
    case "tri32": return row(3, i => L(13.4, 14 + i * 13.6, i === 2 ? 4.6 : 5.6, own)) + S(24.8, 27.6, 2.4) + F(24.8, 14, 1.8);
    case "pillA": return phBump(6, 6, 16, 44, 8, "#0c0d10") + row(3, i => E(14, 14.2 + i * 13.8, i === 2 ? 5 : 6.4) + phDot(14, 14.2 + i * 13.8, i === 2 ? 4.8 : 6.4, "none", 'stroke="#4b4f57" stroke-width=".4"')) + F(28, 13.6, 1.8);
    case "pillA2": return phBump(6, 6, 16, 31, 8, phMix(color, "#26282c", .3)) + L(14, 14, 6) + L(14, 28.8, 6) + F(28, 13.6, 1.8);
    case "duo2": return L(13.8, 14, 6.2, own) + L(13.8, 29.4, 6.2, own) + F(26.6, 14, 1.8);
    case "quad0": return row(3, i => L(13.4, 14 + i * 13.4, 5.6, own)) + S(24.8, 27.4, 2.6) + F(24.8, 14, 1.8);
    case "quad": return phBump(4.8, 5.4, 26.6, 43.4, 6.6, lift, 'fill-opacity=".9"') + row(3, i => L(13, 13.6 + i * 13.4, 5.6)) + S(25, 34, 2.7) + phDot(25, 27, .5, "#333") + F(25, 13.6, 1.8);
    case "quadL": return phPane(5, 5.6, 25.6, 33.6, 5.4) + E(12.2, 13, 5) + E(12.2, 25, 5) + E(23.6, 19.4, 4) + E(23.6, 32, 3.4) + phBox(22.2, 9, 2.8, 2.8, .9, "url(#phFlash)");

    // Galaxy Z
    case "fold2": return phBump(5, 6, 16.4, 43, 4.4, phMix(color, "#26282c", .45)) + row(3, i => L(13.2, 13.8 + i * 13.6, 5.4)) + F(13.2, 53, 1.6);
    case "fold3": return phBump(5.4, 6, 14, 43.6, 7, phMix(color, "#16171a", .7)) + row(3, i => L(12.4, 13.4 + i * 12.6, 5.4)) + F(12.4, 46.4, 1.3);
    case "fold6": return phBump(5.4, 6, 16, 45, 8, phMix(color, "#16171a", .42)) + row(3, i => L(13.4, 14 + i * 14.4, 6.4)) + F(27, 13, 1.7);
    case "fold8": return phBump(5.4, 6, 17, 33, 8.5, phMix(color, "#16171a", .3)) + L(13.9, 14.6, 6.8) + L(13.9, 30.2, 6.8) + F(28.4, 14, 1.8);
    case "flip": return phPane(6, 7, 27, 11.6, 5.4) + E(12.4, 12.8, 4.4) + E(23, 12.8, 4.4) + F(29.6, 12.8, 1.1) + phBox(w - 27, 8, 20.6, 9.4, 2, "#0a0b0f") + phBox(w - 25, 11.4, 9, 2.4, .8, "#dfe6ff", 'fill-opacity=".85"');
    case "flip3": return phBox(1.1, 1.1, w - 2.2, 33, 7, "#090a0d") + phBox(1.1, 1.1, w - 2.2, 33, 7, "url(#phGlassy)") + L(12, 11.6, 6) + L(12, 25, 6) + F(21.4, 25, 1.4) + `<svg x="26" y="7" width="${w - 32}" height="21"><use href="#phw-${wall}"/></svg>`;
    case "flip5": return cover(3, 3, w - 6, h / 2 - 8, 6.4) + phBox(3.8, 3.8, w * .56, 17.6, 5.6, "#07080b") + L(12.4, 12.4, 6.7) + L(28, 12.4, 6.7) + F(38, 12.4, 1.5);
    case "flip7": return cover(1.4, 1.4, w - 2.8, h / 2 - 3.4, 8.2) + L(12.8, 13, 7) + L(29, 13, 7) + F(39.6, 13, 1.5);

    // Pixel. Up to the 3a the top of the back is shiny glass and the rest is not.
    case "p1": case "p2": case "p3": {
      const tall = { p1: h * .335, p2: 27, p3: h * .225 }[kind], full = kind === "p3", panda = color === "#f2f1ed";
      const glass = panda ? "#17181a" : full ? phMix(color, dark ? "#000000" : "#ffffff", dark ? .35 : .3) : phMix(color, dark ? "#000000" : "#ffffff", dark ? .4 : .35), [x, y, gw, gh, r] = full ? [-2, -8, w + 4, tall + 8, 4] : [2.2, 2.2, w - 4.4, tall, 7.4];
      return phBox(x, y + .5, gw, gh, r, "#000", 'fill-opacity=".16"') + phBox(x, y, gw, gh, r, glass) + phBox(x, y, gw, gh, r, "url(#phGloss)", `fill-opacity="${phBright(glass) < .3 ? .55 : 1}"`) + phBox(x, y, gw, gh, r, "none", 'stroke="url(#phLip)" stroke-width=".4"')
        + (kind === "p1" ? L(13.4, 13, 4.1) + S(21.4, 13, 1.2) + F(27, 13, 1.7) + print(mid, 37, 6.2) : L(14, 14.4, kind === "p2" ? 5.6 : 4.9) + (kind === "p2" ? F(24.4, 14.4, 1.7) + phDot(29.4, 14.4, .5, "#222") : phDot(21.6, 14.4, .5, "#222") + F(25.6, 14.4, 1.7)) + print(mid, kind === "p2" ? 40 : 44, 6.2));
    }
    case "p4": return phPane(5, 5.4, 25.4, 25.4, 6.6) + E(12, 18.1, 4.7) + E(23.4, 18.1, 4.7) + S(17.7, 10.4, 1.3) + F(17.7, 26, 1.5) + phDot(24.6, 10.8, .4, "#2b2d31");
    case "p4a": return phPane(5.4, 5.6, 20, 20, 5) + E(12, 12.2, 4.6) + phBox(18.8, 18.4, 3, 3, 1.5, "url(#phFlash)") + print(mid, 40, 6);
    case "p5": return phPane(5.4, 5.6, 22.6, 22.6, 5.4) + E(11.8, 17, 4.7) + E(21.6, 17, 4.7) + F(16.7, 10, 1.4) + S(16.7, 24, 1) + print(mid, 41, 6);
    case "p6": case "p6p": return phBox(1, 1, w - 2, 20, 6, phMix(color, { "#fde4d2": "#e8705c", "#f5ecc8": "#eec48c" }[color] || "#7b7f86", color === "#fde4d2" || color === "#f5ecc8" ? 1 : .3)) + phBox(1, 12, w - 2, 9, 0, phMix(color, { "#fde4d2": "#e8705c", "#f5ecc8": "#eec48c" }[color] || "#7b7f86", color === "#fde4d2" || color === "#f5ecc8" ? 1 : .3))
      + phBox(.5, 37.4, w - 1, 1.6, 0, "#000", 'fill-opacity=".25"') + phBox(.5, 19.6, w - 1, 18, 0, "#111215") + phBox(.5, 19.6, w - 1, 18, 0, "url(#phGlassy)") + phBox(.5, 19.6, w - 1, .5, 0, "#9a9da3", 'fill-opacity=".7"')
      + E(15, 28.6, 5.4) + E(28.6, 28.6, 5) + (kind === "p6p" ? phBox(37, 24.4, 8.4, 8.4, 1.6, "#0d0f15", 'stroke="#262b36" stroke-width=".4"') + E(41.2, 28.6, 3.6) : "") + F(w - 13, 28.6, 2);
    case "p7": case "p7p": case "p8": case "p8p": {
      const pro = kind.endsWith("p") && kind.length > 2, y = 17.4, bh = 19;
      return phBox(.3, y + bh, w - .6, 1.4, 0, "#000", 'fill-opacity=".22"') + phBox(.3, y, w - .6, bh, 0, phMix(own, "#b9bcc0", .3)) + phBox(.3, y, w - .6, bh, 0, "url(#phMetal)") + phBox(.3, y, w - .6, .5, 0, "#fff", 'fill-opacity=".7"')
        + (kind === "p8p" ? phPane(9, y + 3, 43, 13, 6.5) + E(16, y + 9.5, 5) + E(30.4, y + 9.5, 5.2) + E(45, y + 9.5, 4.6) + F(w - 12, y + 5.4, 1.7) + S(w - 12, y + 13.2, 1.7)
          : pro ? phPane(8, y + 3, 29, 13, 6.5) + E(15, y + 9.5, 5) + E(29.6, y + 9.5, 5) + phPane(39.4, y + 3, 13, 13, 6.5) + E(45.9, y + 9.5, 4.8) + F(w - 10, y + 9.5, 1.8) : phPane(9.6, y + 3, 31, 13, 6.5) + E(17, y + 9.5, 5) + E(32.6, y + 9.5, 5) + phDot(w - 20.4, y + 9.5, .5, "#333") + F(w - 13.4, y + 9.5, 1.9));
    }
    case "p9": case "p9pro": case "p10": {
      const pane = kind === "p9" ? w - 27 : w - 21;
      return phBump(4.4, 12, w - 8.8, 21, 10.5, phMix(own, "#c9ccd1", .25)) + phPane(6.4, 14, pane, 17, 8.5) + E(15.4, 22.5, 6) + E(kind === "p9" ? 33 : 32.4, 22.5, 6) + (kind === "p9" ? "" : phBox(42.4, 18.2, 8.6, 8.6, 1.8, "#0b0d13", 'stroke="#232938" stroke-width=".3"') + E(46.7, 22.5, 3.8))
        + (kind === "p9pro" ? F(w - 10.4, 18.8, 1.9) + S(w - 10.4, 26, 1.8) : F(w - 11.6, 22.5, 2.1));
    }
    case "p11": return phBump(4.4, 12, w - 8.8, 21, 10.5, phMix(own, "#c9ccd1", .25)) + phPane(5.4, 13, w - 10.8, 19, 9.5) + E(15.4, 22.5, 6) + E(30, 22.5, 6) + phBox(39.4, 18.2, 8.6, 8.6, 1.8, "#0b0d13", 'stroke="#232938" stroke-width=".3"') + E(43.7, 22.5, 3.8) + F(w - 14, 22.5, 2.2);
    case "p9a": case "p10a": return (kind === "p9a" ? phBump(7.4, 9.8, 32, 17.4, 8.7, "#0a0b0e") : phPane(7.4, 9.8, 32, 17.4, 8.7)) + E(16.4, 18.5, 5.6) + E(30.4, 18.5, 5.6) + F(45.6, 18.5, 2);
    case "pf": return phBox(.3, 13.4, w - .6, 16.6, 0, "#000", 'fill-opacity=".18"') + phBump(3.4, 13, w - 6.8, 16, 8, own) + phPane(9, 15.4, 42, 11.2, 5.6) + E(16, 21, 4.6) + E(29.6, 21, 4.6) + E(43.4, 21, 4.4) + F(w - 14, 21, 1.8);
    case "p9f": case "p11f": return phBump(5, 7, 42, 33, 9, phMix(own, "#c9ccd1", .25)) + phPane(7.6, 9.4, kind === "p9f" ? 28 : 36.8, 13, 6.5) + phPane(7.6, 24.6, kind === "p9f" ? 28 : 36.8, 13, 6.5) + E(14.6, 15.9, 5) + E(28.4, 15.9, 5) + E(kind === "p9f" ? 14.6 : 36.6, 31.1, 5) + (kind === "p9f" ? E(28.4, 31.1, 3) + F(41, 15.9, 1.6) + S(41, 31.1, 1.4) : F(14.6, 31.1, 1.9) + E(25.4, 31.1, 3));

    // Motorola and OnePlus
    case "moto2": return phBump(5.4, 5.8, 22, 38, 8, lift) + L(16.4, 15.4, 6.8) + L(16.4, 33, 6.8) + F(34, 14, 1.8);
    case "moto4": return phBump(5, 5.4, 37, 37, 10, lift) + L(14.6, 15, 7.2) + L(32.4, 15, 7.2) + L(14.6, 32.8, 7.2) + phDot(32.4, 32.8, 6.6, "#0a0b0e", 'stroke="#4b4f57" stroke-width=".5"') + F(32.4, 32.8, 2.4);
    case "razr": return cover(3, 3, w - 6, h / 2 - 12, 6) + L(13.4, 13.4, 7) + L(30, 13.4, 7) + F(40.4, 13.4, 1.6);
    case "razrBig": return cover(1.6, 1.6, w - 3.2, h / 2 - 4, 8.4) + L(13.4, 13.4, 7.2) + L(30.4, 13.4, 7.2) + F(41, 13.4, 1.6);
    case "op8": return phBump(mid - 7.4, 14, 14.8, 40, 7.4, phMix(color, "#26282c", .45)) + row(3, i => L(mid, 21.6 + i * 12.4, 5.2)) + F(mid, 58.4, 1.6);
    case "op8t": return phPane(6, 6.4, 23, 43, 6) + E(14, 15, 5.6) + E(14, 28.6, 5) + E(23, 22, 2.6) + E(14, 40.6, 3.4) + F(23, 13.6, 1.6);
    case "op9": return phBump(5.6, 6, 24, 44, 6.4, lift) + L(17.6, 16.6, 7.8) + L(17.6, 36, 7.8) + S(26.4, 26.4, 1.8) + F(9, 26.4, 1.3);
    case "op10": return `<path d="M.8 6.4h36q7 0 7 7v29.4q0 7-7 7H.8z" fill="#000" fill-opacity=".25" transform="translate(.4 .8)"/><path d="M.8 6.4h36q7 0 7 7v29.4q0 7-7 7H.8z" fill="#17191c" stroke="url(#phEdge)" stroke-width=".4"/>` + L(12.6, 18, 7) + L(32, 18, 7) + L(12.6, 38, 7) + F(32, 38, 2.6);
    case "op11": return phBox(.8, 13, 16, 34, 2, phMix(color, "#26282c", .35)) + phBump(5, 7, 46, 46, 23, phMix(color, "#26282c", .4)) + L(18.6, 20.6, 7.6) + L(37.4, 20.6, 7.6) + L(18.6, 39.4, 7.6) + F(37.4, 39.4, 2.6);
    case "op13": return phBump(6, 7, 44, 44, 22, "#15171b", 'stroke="#8d929a" stroke-width="1.2"') + L(18.8, 20, 7.4) + L(37.2, 20, 7.4) + L(18.8, 38, 7.4) + F(37.2, 38, 2.6) + phBox(50, 28.6, w - 50.8, .6, 0, "#c9ccd1", 'fill-opacity=".8"');
    case "op15": return phBump(5.4, 5.6, 35, 35, 10.5, lift) + L(14.8, 15, 6.9) + L(14.8, 31.4, 6.9) + L(31.4, 23.2, 6.9) + F(33, 10.8, 1.6);
    case "nord": return L(16, 17, 9, own) + L(16, 40, 9, own) + S(31, 40, 2) + F(31, 17, 2);
    default: return row(3, i => L(13.8, 14 + i * 14.6, 6.3)) + F(26.6, 13.4, 1.8);
  }
}

// The light on the back is what tells the materials apart
function phFinish(finish, w, h, color) {
  const all = (fill, more = "") => `<path d="M0 0h${w}v${h}H0z" fill="${fill}" ${more}/>`, dark = phBright(color) < .3;
  switch (finish) {
    case "curve": return all("url(#phGloss)", `fill-opacity="${dark ? .3 : .75}"`) + all("url(#phRoll)", `fill-opacity="${dark ? 1 : .8}"`);
    case "gloss": return all("url(#phSky)") + all("url(#phGloss)", `fill-opacity="${dark ? .4 : .9}"`);
    case "frost": return all("url(#phFrost)", `fill-opacity="${dark ? .45 : .8}"`) + all("url(#phGrain)", `fill-opacity="${dark ? .6 : .4}"`);
    case "matte": return all("url(#phFrost)", 'fill-opacity=".3"') + all("url(#phGrain)");
    case "shine": return all("url(#phShine)", `fill-opacity="${dark ? .45 : .9}"`);
    case "lines": return all("url(#phStripe)") + all("url(#phShine)", `fill-opacity="${dark ? .4 : .65}"`);
    case "prism": return `<path d="M0 0h${w}L${w * .4} ${h * .5}z" fill="#fff" fill-opacity=".34"/><path d="M${w} 0v${h * .62}L${w * .4} ${h * .5}z" fill="#ff9fd0" fill-opacity=".3"/><path d="M0 0l${w * .4} ${h * .5}L0 ${h}z" fill="#3f5fd0" fill-opacity=".22"/><path d="M0 ${h}l${w * .4} ${-h * .5}L${w} ${h}z" fill="#9fe6ff" fill-opacity=".34"/>` + all("url(#phShine)", 'fill-opacity=".5"');
    case "aura": return all("url(#phAura)") + all("url(#phRoll)", 'fill-opacity=".7"');
    case "metal": return all("url(#phBrush)") + all("url(#phMetal)");
    case "unibody": return all("url(#phFrost)", `fill-opacity="${dark ? .4 : .7}"`) + all("url(#phGrain)", 'fill-opacity=".5"');
    case "hide": return all("url(#phHide)") + all("url(#phFrost)", 'fill-opacity=".4"');
    default: return "";
  }
}

let phonePicCount = 0;

function phonePic(name, look = {}) {
  const [, w, h, corner, camera, front, finish, frame, usual, system, open, gold] = PHONE_ROWS.find(row => row[0].test(name || ""));
  const color = (colorOfPhone(name, look.color) || usualColor(name, usual)).hex, id = "ph" + (++phonePicCount);
  // The gold camera of the S21 comes with Phantom Violet only
  const tone = color === "#9d91bd" ? gold : "";
  // The newest background that is not newer than the system on the phone
  const os = /(\d+)/.exec(/^(iOS|Android) \d/.test(look.os || "") ? look.os : ""), kind = system[0];
  const known = { i: [7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 26, 27], a: [6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17], p: [10, 11, 12, 13, 14, 15, 16, 17], o: [10, 11, 12, 13, 14, 15, 16] }[kind];
  const wall = os ? kind + (known.filter(v => v <= +os[1]).pop() || known[0]) : system;
  const apple = kind === "i", book = !!open, turned = PHONE_TURNED.test(camera), flip = /^(flip|razr)/.test(camera);

  // The metal or plastic around the phone
  const light = phMix(color, "#ffffff", .55), deep = phMix(color, "#000000", .38), base = frame === "ink" ? "#1d1e20" : frame === "ti" ? phMix(color, "#a39d94", .45) : frame === "steel" ? phMix(color, "#d5d8dc", .55) : color;
  const edge = frame === "steel" ? [[0, phMix(base, "#000000", .5)], [.012, "#ffffff"], [.035, phMix(base, "#000000", .32)], [.5, base], [.965, phMix(base, "#000000", .32)], [.988, "#ffffff"], [1, phMix(base, "#000000", .5)]]
    : [[0, phMix(base, "#000000", .42)], [.014, phMix(base, "#ffffff", frame === "pl" ? .3 : .62)], [.04, phMix(base, "#000000", .1)], [.5, phMix(base, "#ffffff", .12)], [.96, phMix(base, "#000000", .16)], [.986, phMix(base, "#ffffff", .45)], [1, phMix(base, "#000000", .45)]];
  const glass = finish === "curve" || finish === "aura" ? .55 : /unibody|metal/.test(finish) ? .3 : 1.05;
  const defs = "<defs>" + phLine(id + "f", 0, 0, 1, 0, ...edge) + phLine(id + "b", .1, 0, .45, 1, [0, phMix(color, "#ffffff", .06)], [.4, color], [1, phMix(color, "#000000", .2)])
    + `<clipPath id="${id}c">${phBox(glass, glass, w - glass * 2, h - glass * 2, Math.max(1.5, corner - glass), "#000")}</clipPath>`;

  const seam = /alu|steel|ti|ink/.test(frame) ? [[0, h * .115], [w - 1, h * .115], [0, h * .885], [w - 1, h * .885]].map(([x, y]) => phBox(x, y, 1, .8, 0, phMix(base, "#6a6d72", .45))).join("") : "";
  // Metal cannot let radio waves through: glass strips on the 5s, plastic bands on the 6, a line along the edge on the 7
  const dark = phBright(color) < .3, strip = phMix(color, dark ? "#000000" : "#ffffff", .5);
  const bands = finish !== "metal" ? "" : camera === "one5" ? [[0, 14.6], [h - 13.4, 13.4]].map(([y, l]) => phBox(0, y, w, l, 0, dark || color === "#8e8f94" || color === "#afafaf" ? "#1d1e21" : "#f3f1ee") + phBox(0, y, w, l, 0, "url(#phGloss)", 'fill-opacity=".5"')).join("")
    : /^iPhone 7/.test(name) ? `<path d="M0 12.4Q1.4 2 11 2H${w - 11}Q${w - 1.4} 2 ${w} 12.4M0 ${h - 12.4}Q1.4 ${h - 2} 11 ${h - 2}H${w - 11}Q${w - 1.4} ${h - 2} ${w} ${h - 12.4}" fill="none" stroke="${strip}" stroke-width=".9"/>`
    : [17.4, h - 18.8].map(y => phBox(0, y, w, 1.4, 0, strip)).join("");
  const back = phBox(0, 0, w, h, corner, `url(#${id}f)`) + (seam && finish !== "curve" ? seam : "") + phBox(.2, .2, w - .4, h - .4, corner - .2, "none", 'stroke="url(#phEdge)" stroke-width=".4"')
    + `<g clip-path="url(#${id}c)">${phBox(0, 0, w, h, 0, `url(#${id}b)`)}${phFinish(finish, w, h, color)}${bands}${finish === "curve" ? "" : phTimes(3, i => phBox(glass, glass, w - glass * 2, h - glass * 2, Math.max(1.5, corner - glass), "none", `stroke="#000" stroke-opacity=".07" stroke-width="${1.2 + i * 1.5}"`))}`
    + (flip ? phBox(0, h / 2 - 1.5, w, 3, 0, deep) + phBox(0, h / 2 - 1.5, w, .5, 0, light) + phBox(0, h / 2 + 1.6, w, .5, 0, "#000", 'fill-opacity=".3"') : "") + phCamera(camera, w, h, color, tone, wall, finish === "frost") + "</g>";

  // The front, or the open inside of a phone that folds like a book
  const [face, side, chin = side] = front.split(" ").map((v, i) => i ? +v : v), W = book ? open : w, homely = face === "home" || face === "oval", R = book ? Math.max(corner, 6) : corner;
  const plain = face.startsWith("plain"), top = homely || plain ? chin : face === "tall" ? 8 : face.startsWith("drop") ? side * 1.1 : finish === "curve" || frame === "pl" ? Math.max(side, 2.6) : side;
  const curved = finish === "curve" && !homely || /^S7 edge/.test(name || ""), sr = homely || face === "plain" || face === "plainS" ? .5 : plain ? 3.6 : face === "tall" ? 5 : Math.max(1.2, R - side * .85), sw = W - side * 2, sh = h - top - chin, sx = side;
  const hole = (x, y, r = 1.9) => phDot(x, y, r, "#030406") + phDot(x, y, r * .45, "#10141f", 'stroke="#262b36" stroke-width=".15"') + phDot(x + r * .1, y - r * .1, r * .13, "#9fb0d6");
  // Speakers in the bars above and below the screen
  const slits = (n) => phBox(W / 2 - 5, chin * .5, 10, 1.2, .6, "#33363c") + phDot(W / 2 - 15, chin * .5 + .6, 1.4, "#151b2c") + (n > 1 ? phBox(W / 2 - 5, h - chin * .5 - 1.2, 10, 1.2, .6, "#33363c") : "");
  const cut = {
    home: () => phDot(W / 2, h - chin / 2, 5.4, black === "#050608" ? "#0a0b0e" : "#fbfaf8", `stroke="${phBright(color) < .3 ? "#33363c" : phMix(color, "#6a6d72", .15)}" stroke-width=".7"`) + phBox(W / 2 - 5, chin * .55, 10, 1.3, .65, "#24262b") + phDot(W / 2 - 9.4, chin * .55 + .6, 1, "#1a2036"),
    oval: () => phBox(W / 2 - 8, h - chin / 2 - 2.8, 16, 5.6, 2.8, "#0c0d10", `stroke="${light}" stroke-opacity=".75" stroke-width=".5"`) + phBox(W / 2 - 5, 5, 10, 1.2, .6, "#33363c") + phDot(W / 2 + 14, 5.6, 1.2, "#151b2c"),
    tall: () => phBox(W / 2 - 5, 3.7, 10, 1.1, .55, "#26282d") + phDot(W / 2 + 14, 4.3, 1.4, "#121829") + phDot(W / 2 - 14, 4.3, .9, "#1a1418"),
    plain: () => slits(1), plainS: () => slits(2), plainR: () => slits(1), plainRS: () => slits(2),
    deep: () => `<path d="M${W / 2 - 17} ${side - .1}h34q-2 0-2 2v4q0 3-3 3h-24q-3 0-3-3v-4q0-2-2-2z" fill="#050608"/>` + phBox(W / 2 - 5, side + .6, 10, 1.1, .55, "#26282d") + phDot(W / 2 - 10, side + 2.6, 1.3, "#121829") + phDot(W / 2 + 10, side + 2.6, 1.3, "#121829") + phBox(W / 2 - 5, h - chin * .5 - .6, 10, 1.1, .55, "#26282d"),
    notch: () => { const nw = /1[3-9]/.test(name) ? 26.6 : 34.6, x = W / 2 - nw / 2, y = side - .1; return `<path d="M${x - 2} ${y}h${nw + 4}q-2 0-2 2v.6q0 3-3 3H${x + 3}q-3 0-3-3v-.6q0-2-2-2z" fill="#050608"/>` + phBox(W / 2 - 4.5, y + .3, 9, .8, .4, "#1d1f24") + phDot(W / 2 + nw * .3, y + 2.8, 1, "#121a30"); },
    island: () => phBox(W / 2 - 10.4, side + 2.6, 20.8, 6.2, 3.1, "#000") + phDot(W / 2 + 7.2, side + 5.7, 1.15, "#10172b"),
    islet: () => phBox(W / 2 - 7.4, side + 2.6, 14.8, 6, 3, "#000") + phDot(W / 2 + 4.3, side + 5.6, 1.1, "#10172b"),
    drop: () => `<path d="M${W / 2 - 6} ${top - .1}h12q-2.6 0-3.4 2.4-.9 2.8-2.6 2.8t-2.6-2.8q-.8-2.4-3.4-2.4z" fill="#050608"/>` + phDot(W / 2, top + 2.6, 1, "#141a2c"),
    dropU: () => `<path d="M${W / 2 - 5} ${top - .1}h10q-1.8 0-1.8 1.8a3.2 3.2 0 0 1-6.4 0q0-1.8-1.8-1.8z" fill="#050608"/>` + phDot(W / 2, top + 2.3, 1.1, "#141a2c"),
    hole: () => hole(W / 2, top + 4), holeL: () => hole(9, top + 4.4, 2.1), holeR: () => hole(W - 8.4, 7.7, 2.35),
    pillR: () => phBox(W - 15.6, 5.4, 11, 4.7, 2.35, "#030406") + phDot(W - 12.6, 7.75, 1.05, "#10141f", 'stroke="#262b36" stroke-width=".15"') + phDot(W - 7.6, 7.75, .9, "#10141f"),
    bookR: () => hole(W - (/Fold ?2/.test(name) ? 24 : 16), side + 4.6), book: () => "",
  }[face];
  // Turned a little to the left: the side of the phone shows on the right and at the bottom, with the buttons on it
  const slab = (sw3) => [[1.9, .62], [1.55, .4], [1.2, .16], [.85, .02], [.5, .2], [.2, .42]].map(([d, dim]) => phBox(d, d * .5, sw3, h, corner, phMix(base, "#000000", dim))).join("") + `<path d="M${sw3 + 1.1} ${corner}V${h - corner}" stroke="#fff" stroke-opacity="${frame === "pl" ? .16 : .38}" stroke-width=".35"/>`;
  const key = (y, l, c = base) => phBox(sideW + .55, y + .4, .95, l, .45, phMix(c, "#000000", c === base ? .3 : .08)) + phBox(sideW + .6, y + .5, .4, l - .3, .2, phMix(c, "#ffffff", .35));
  // Many a Pixel has a power button in a color of its own
  const power = { "#a9bccb": "#4fb7e8", "#f2f1ed": "#f2643d", "#f3f3f1": "#9fe0cf", "#ecd6cd": "#f28a6a", "#f4f3f0": "#f2643d", "#e0daed": "#e6ec5a", "#f2f2ef": "#f2643d", "#f4876b": "#ffb199" }[/Pixel [234](?!a \(|a$)|Pixel 3a/.test(name || "") ? color : ""];
  const keysOn = (...list) => list.map(([y, l, c]) => key(h * y, l, c)).join(""), sideW = W;
  const keys = book ? keysOn([.2, h * .1], [.34, h * .07]) : apple ? keysOn([.26, 16]) + (/iPhone (1[67]|18|Air)/.test(name) && !/16e|17e/.test(name) ? key(h * .62, 11) : "")
    : /^(s[789]|s10|n[89])/.test(camera) ? keysOn([.178, 9.7]) : kind === "p" || kind === "o" ? keysOn([.25, 9.4, power], [.36, 19]) : keysOn([.2, 20], [.36, 11]);
  const rim = finish === "curve" || finish === "aura" ? .5 : .95, black = homely && phBright(color) > .55 || color === "#dcdee1" ? "#f6f5f3" : "#050608";
  const screen = slab(W) + keys + phBox(0, 0, W, h, R, `url(#${id}f)`) + phBox(.2, .2, W - .4, h - .4, R - .2, "none", 'stroke="url(#phEdge)" stroke-width=".4"') + phBox(rim, rim, W - rim * 2, h - rim * 2, Math.max(1, R - rim), black)
    + (homely ? phBox(sx - .4, top - .4, sw + .8, sh + .8, .6, "#050608") : "")
    + `<clipPath id="${id}s">${phBox(sx, top, sw, sh, sr, "#000")}</clipPath><g clip-path="url(#${id}s)"><svg x="${sx}" y="${top}" width="${sw}" height="${sh}"><use href="#phw-${wall}"/></svg></g>`
    + phBox(sx, top, sw, sh, sr, curved ? "url(#phBend)" : "url(#phGlassy)", curved ? "" : 'fill-opacity=".6"')
    + (book ? phBox(W / 2 - 3, top, 6, sh, 0, "url(#phMetal)", 'fill-opacity=".55"') : flip ? phBox(sx, h / 2 - 1.4, sw, 2.8, 0, "#000", 'fill-opacity=".1"') : "")
    + cut() + (homely || +(wall.slice(1)) < (apple ? 11 : 10) ? "" : phBox(W / 2 - sw * .17, h - chin - 2.7, sw * .34, 1, .5, "#fff", 'fill-opacity=".85"'));

  // Both parts on a picture of 84 by 114, at the same scale for every phone; the open ones are a little smaller
  const scale = book ? .5 : .625, step = book ? 0 : Math.min(58.6, 129.6 - w), shade = (sw2) => phTimes(6, i => phBox(-(4.2 - i * .7), .6 + i * .2, sw2 + (4.2 - i * .7) * 2 - 1, h + 2.6 - i * .35, corner + 4.2 - i * .7, "#000", 'fill-opacity=".075"'));
  const drop = book ? Math.min(224 - h, 62) : 0, across = book ? Math.max(0, 165 - W) : step, wide = (book ? Math.max(W + across, w) : w + step) * scale, tall = (h + (book ? drop : 3.2)) * scale;
  const place = book ? `<g>${slab(w)}${back}</g><g transform="translate(${across} ${drop})">${shade(W)}${screen}</g>`
    : turned ? `<g>${screen}</g><g transform="translate(${step} 3.2)">${shade(w)}${slab(w)}${back}</g>` : `<g transform="translate(0 3.2)">${slab(w)}${back}</g><g transform="translate(${step} 0)">${shade(w)}${screen}</g>`;
  return `<svg class="phone-pic" viewBox="0 0 84 114" aria-hidden="true">${defs}</defs><g transform="translate(${((84 - wide) / 2).toFixed(2)} ${((114 - tall) / 2).toFixed(2)}) scale(${scale})">${place}</g></svg>`;
}

// Every phone in the gallery of the Guide, drawn when it is first opened
const PHONE_FAMILIES = {
  "iPhone": "5s,6,6 Plus,6s,6s Plus,SE (1st gen),7,7 Plus,8,8 Plus,X,XR,XS,XS Max,11,11 Pro,11 Pro Max,SE (2nd gen),12 mini,12,12 Pro,12 Pro Max,13 mini,13,13 Pro,13 Pro Max,SE (3rd gen),14,14 Plus,14 Pro,14 Pro Max,15,15 Plus,15 Pro,15 Pro Max,16e,16,16 Plus,16 Pro,16 Pro Max,17e,17,17 Pro,17 Pro Max,Air,18 Pro,18 Pro Max,Duo",
  "Galaxy S": "S7,S7 edge,S8,S8+,S9,S9+,S10e,S10,S10+,S10 5G,S20 FE,S20,S20+,S20 Ultra 5G,S21 FE 5G,S21 5G,S21+ 5G,S21 Ultra 5G,S22,S22+,S22 Ultra,S23 FE,S23,S23+,S23 Ultra,S24 FE,S24,S24+,S24 Ultra,S25 FE,S25,S25+,S25 Edge,S25 Ultra,S26 FE,S26,S26+,S26 Ultra",
  "Galaxy Note": "Note8,Note9,Note10,Note10+,Note20,Note20 Ultra",
  "Galaxy Z": "Z Flip,Z Flip3,Z Flip4,Z Flip5,Z Flip6,Z Flip7,Z Flip8,Z Fold2,Z Fold3,Z Fold4,Z Fold5,Z Fold6,Z Fold7,Z Fold8,Z Fold8 Ultra",
  "Galaxy A": "A05,A06,A07,A13,A14,A15,A16,A17,A23,A25 5G,A26 5G,A27 5G,A32 5G,A33 5G,A34 5G,A35 5G,A36 5G,A37 5G,A51,A52 5G,A53 5G,A54 5G,A55 5G,A56 5G,A57 5G,A71,A72,A73 5G",
  "Pixel": ",XL,2,2 XL,3,3 XL,3a,3a XL,4,4 XL,4a,4a (5G),5,5a,6a,6,6 Pro,7a,7,7 Pro,8a,8,8 Pro,9a,9,9 Pro,9 Pro XL,10a,10,10 Pro,10 Pro XL,11,11 Pro,11 Pro XL,Fold,9 Pro Fold,10 Pro Fold,11 Pro Fold",
  "Motorola": "Moto G,Moto G Play,Moto G Power,Moto G Stylus,Edge,Razr,Razr+",
  "OnePlus": "8,8T,9,10 Pro,11,12,13,15,Nord N30",
};
