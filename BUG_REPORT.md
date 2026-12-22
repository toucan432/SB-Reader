# SB-Reader 5.7.1 bug report

Tested 2026-12-18 at commit e24419a on Windows 11, with a Galaxy S25+ (read only) and with simulated phones.
Most tests ran in a scratch build of the same source. It had a few test hooks: a separate data folder, a separate ADB port, and a fixed PDF path in place of the Windows save dialog. "Simulated" below means a fake ADB server supplied the phone.
Testing itself changed no app code. Bugs 1 to 6, 10, 11 and 14 were fixed afterwards on this branch and checked with simulated phones, and where one phone is enough also with the real S25+ (section F); each has a **Fixed** line. Bugs 10, 11, 14 and part of 9 came with the fixes for 2 and 6: the new status line makes those warnings visible, and it would have hidden more rows at large fonts. Normal scans, Live and Save PDF were rerun too. Line numbers are for e24419a; backend files are in `src-tauri/src`, and "index.html" is `frontend/index.html`.

## A. Confirmed bugs, worst first

### 1. "Health not available" is shown as 1%, REPLACE
- **Fixed:** negative values now read as N/A, on screen, in Live and in the PDF.
- **Checked (simulated):** a phone reporting -1 for health, cycles, level and charge gives N/A or blank on screen and in the TXT, CSV and PDF, with no grade. Unit test `minus_one_means_not_available`.
- **What happens:** when a Samsung phone reports health as -1 (not available), the app and the PDF say 1%, REPLACE. Cycles of -1 show as 0.01. A level or charge counter of -1 shows as 1.
- **Steps (simulated):** connect a phone whose `mSavedBatteryAsoc` is -1.
- **Should:** show N/A.
- **How bad:** critical. A customer could be sold a battery they do not need.
- **Cause:** `first_uint` drops the minus sign, parser.rs:198, used at 289, 329, 339-355.
- **Fix:** read signed numbers and treat negatives as missing.
- Screenshot: `bug-report-images/health-minus-1.png`

### 2. The previous phone's results stay on screen for the next phone
- **Fixed:** another phone clears the results and turns Save PDF off until it is scanned. After unplugging, the same phone's results stay so a report can still be saved, marked "Phone disconnected" with the scan time.
- **Checked (simulated):** swapping phones, an unapproved phone, losing and regaining approval, switching between two phones, swapping mid-scan, and reloading. Unit test `results_and_label_never_pass_to_the_next_phone`.
- **What happens:** after phone A is unplugged and B is plugged in, A's results stay, with Save PDF enabled, while B is waiting for approval, scanning or failed. One run showed "Pixel 8" results beside "Samsung Galaxy S25 Connected", because a phone already auto-scanned is not scanned again after it is re-approved.
- **Also seen in the installed app:** with the real S25+ disconnected, it said "No phone" but still showed 98%, its voltage and "Charging", with Save PDF working.
- **Steps (simulated):** scan A, unplug it, plug in B without approving USB debugging, look at Overview.
- **Should:** clear the results, or mark them clearly as the earlier phone, and scan again after approval.
- **How bad:** critical. A report can go to the wrong customer.
- **Cause:** index.html:3003-3026, 3057; lib.rs:728-744.
- **Fix:** tie the shown result to the selected phone and disable Save PDF when they differ.
- Screenshots: `old-results-new-phone.png`, `unapproved-phone-connected.png`

### 3. A failed or interrupted scan counts as a success and replaces a good saved report
- **Fixed:** an incomplete scan is an error, nothing is saved and the old report is kept.
- **Checked (simulated):** an empty reply, a dropped connection and a phone that stops answering (the app gives up after about 12 seconds). Unit test `cut_off_scans_are_errors`.
- **What happens:** if the cable drops, the phone returns nothing or the read times out, the app saves an N/A report, adds a CSV row, and overwrites that phone's earlier good TXT.
- **Steps (simulated):** scan normally, then scan again with the connection dropping partway.
- **Should:** say the scan failed and keep the old file.
- **How bad:** high, records are lost.
- **Cause:** adb.rs:110-130, 554-577; lib.rs:451-456.
- **Fix:** check for an end marker and the key battery fields before saving.

### 4. Two phones of the same model overwrite each other's TXT
- **Fixed:** the file name ends with up to 6 characters of the serial, never more than half of it. The S25+ is now filed as "Galaxy_S25_Plus". An old-style file of the same phone is renamed on its next scan; other old files are left as they are. Suggested PDF names still leave out the serial; Windows asks before replacing a PDF.
- **Checked (simulated):** two S25+ with the same label, an S25 beside an S25+, a very short serial, and an old-style file. All are in the Master Log. Unit tests `same_model_phones_get_their_own_report_file` and `old_report_is_taken_over_only_by_its_own_phone`.
- **What happens:** with the same or no label, the second phone's TXT replaces the first, which also vanishes from the Master Log TXT. The CSV keeps both.
- **Steps (simulated):** scan two phones of one model with no label.
- **Should:** one file per phone.
- **Also:** the S25+ is filed as "Galaxy_S25", with the plus sign dropped, so an S25 and an S25+ would probably collide too (not tried).
- **How bad:** high.
- **Cause:** the file name has only label and model, lib.rs:435-456.
- **Fix:** add the date and time, or part of the serial.

### 5. The label carries over to the next customer, and auto-scan ignores it
- **Fixed:** each phone keeps its own label for the session, the box clears for a new phone, and automatic scans use it. A label typed after a scan is in the PDF, but reaches the TXT and CSV only with the next scan.
- **Checked (simulated):** label cleared for the next phone, restored when the first returns, and used by auto-scan. Same unit test as bug 2.
- **What happens:** "Anna ticket 12" typed for phone A prints on phone B's PDF. Auto-scan files are saved under "Default" whatever is typed.
- **Steps (simulated):** type a label, swap phones, save the PDF.
- **Should:** clear the label when the phone changes, and use it when it is typed.
- **How bad:** high. It puts one customer's name on another's report.
- **Cause:** index.html:3027, 2671; lib.rs:795.
- **Fix:** keep the label per phone and pass it to auto-scan.

### 6. Status and error messages are never shown
- **Fixed:** a status line at the bottom of every screen, errors in red, and a working progress bar and Cancel for slow scans.
- **Checked (simulated):** a slow scan, Cancel, a scan from Settings with no phone, and window sizes from 100% to 130% font. Unit test `page_has_the_elements_that_show_messages`.
- **What happens:** messages such as "Scanning...", "Error: No ADB device found..." and "No CSV scans saved yet." go to a screen element that does not exist. The progress bar and Cancel never appear, and Cancel would do nothing. A stuck scan showed nothing for about 12 seconds.
- **Steps:** with no phone, start a scan from Settings. Nothing appears there (the Log does show the failure).
- **Should:** show a visible message on every screen.
- **How bad:** high. It also hides bugs 8 to 10.
- **Cause:** no `id="statusText"` element, used at index.html:2055, 2116, 2809, 2988; `setProgress(true)` is never called; the `cancel_scan` flag is never read.
- **Fix:** add a status line, and connect or remove Cancel.

### 7. One bad settings value resets every setting
- **Fixed (after 5.8.0):** each value is read by itself, the damaged file is kept as `settings.json.bak`, and a message says so at the next start. Settings are written in one step, so a power cut cannot leave half a file.
- **What happens:** one value of the wrong type (`"font_scale":"120"`), or a cut-off file, silently gives defaults: shop name blank, output folder changed. With the wrong-type value, the next settings change then overwrote the file, so the old values were gone for good.
- **Steps (scratch copy):** put that value in settings.json, start the app, change any setting.
- **Should:** keep the good values, keep a copy of the bad file, and tell the user.
- **How bad:** medium to high but uncommon. Reports would go to a different folder with no shop name.
- **Cause:** settings.rs:120 reads the file all or nothing.
- **Fix:** read each field separately and save a `.bak` first.

### 8. Live stops for good after a short hiccup
- **Fixed (after 5.8.0):** Live keeps asking, less often, greys out the old readings, and goes on when the phone answers.
- **What happens:** after about 3 failed reads (5 seconds), Live stops while the app still says Connected. The old numbers stay and the message is invisible.
- **Steps (simulated):** start Live and pause replies for 5 seconds.
- **Should:** retry, and grey out old values.
- **How bad:** medium to high.
- **Cause:** index.html:2083-2085.
- **Fix:** keep retrying while the phone is connected.

### 9. A scan is lost from the CSV if the file is locked
- **Fixed (after 5.8.0):** the row waits in `SB_Reader_Master_Log.waiting.csv` beside the CSV and goes in with the next scan. The status line says so.
- **What happens:** while another program holds the CSV locked (as Excel does), the new row is dropped with no warning.
- **Steps:** lock the master CSV, then scan. The row count stayed at 17.
- **Should:** warn, and add the row later.
- **How bad:** medium to high.
- **Cause:** the error is ignored, lib.rs:576.
- **Fix:** queue and retry, with a visible warning.

### 10. Nothing obvious when the output folder cannot be written
- **Fixed:** a red message names the folder and points to Settings.
- **What happens:** only a "[Not saved]" line in Log, broken in two at the drive letter's colon. Overview shows nothing.
- **Steps:** set the output folder to a missing drive and scan.
- **Should:** a clear warning on Overview.
- **How bad:** medium.
- **Cause:** lib.rs:460, index.html:2704.

### 11. Large font sizes hide rows
- **Fixed:** the page scrolls instead.
- **What happens:** bottom rows of the Battery and Phone cards are cut off with no scrolling. At the default 1040x620 window, 120% hides Charging Status and 130% also hides Temperature. At 880x560, 110% hides 1 row, 120% hides 3 and 130% hides 5.
- **Steps:** set font size to 130% at the default window size.
- **Should:** the page should scroll.
- **How bad:** medium.
- **Cause:** `overflow:hidden` and `min-height:0`, index.html:672-689.
- Screenshot: `font-130-hidden-rows.png`

### 12. Bug report ZIP problems
- **Fixed (after 5.8.0):** damaged bytes and UTF-16 are read, the first-use date is found, battery values come only from the battery section, and files without battery data are refused in plain words. The largest matching file in the ZIP is used.
- **What happens:** one unusual byte discards everything after it, and the result is saved as N/A. First-use date is never read from a ZIP. An unrelated or empty .txt is accepted as a scan of the connected phone. UTF-16 text gives "stream did not contain valid UTF-8".
- **Steps:** use Local ZIP with such files.
- **Should:** tolerate bad bytes and reject files with no battery data in plain words.
- **How bad:** medium.
- **Cause:** parser.rs:757, 758-771.
- **Fix:** decode loosely and require battery fields.

### 13. "Full Bugreport" only runs the normal quick scan
- **Fixed (after 5.8.0):** the button is now called "Scan Again", and "Local ZIP" is "Open Bug Report".
- **Steps:** press it on the Log tab. It finished in 310 ms, marked "Fast ADB".
- **How bad:** medium, the button is misleading.
- **Cause:** the scan type is ignored, lib.rs:1070.
- **Fix:** make it work or remove it.

### 14. An unapproved phone shows a green "Connected"
- **Fixed:** it stays amber and says to tap Allow.
- **Steps (simulated):** choose "ADB Device [Tap Allow USB Debugging]" in the phone list.
- **Should:** stay amber and say to tap Allow.
- **How bad:** medium.
- **Cause:** lib.rs:1015-1024.

### 15. Missing or broken ADB gives poor advice
- **Fixed (after 5.8.0):** the message says which part is missing or blocked and what to do about it.
- **What happens:** if adb.exe is missing (for example removed by antivirus), the startup screen just says "No phone". After a scan, Log says "ADB not found", but the tip says to unlock the phone. If adb.exe is present but broken, the app says to enable USB debugging.
- **Steps (scratch copy):** run without adb.exe, then with a wrong program named adb.exe.
- **Should:** say part of SB-Reader is missing or blocked, and to reinstall or check antivirus.
- **How bad:** medium.
- **Cause:** adb.rs:258-259, 289-292, 513-514.

### 16. Settings that cannot be saved are lost without a word
- **Fixed (after 5.8.0):** the status line says the setting could not be saved.
- **What happens:** with a read-only settings file, a new shop name looks accepted but is not saved and is gone at the next start.
- **Steps (scratch copy):** make settings.json read-only and change the shop name.
- **Should:** say the setting could not be saved.
- **How bad:** low to medium, uncommon.
- **Cause:** the save error is ignored, lib.rs:1244, 1277, 1291, 1687.

### 17. Smaller confirmed problems
**Fixed (after 5.8.0):** all of these except the model code, the capacity figures and the very long label.
- **Model code:** the Canadian test phone calls itself SM-S936W (its firmware name agrees), but the title and Model / Build say SM-S936U. The app prefers `ro.boot.em.model` over `ro.product.model`, parser.rs:429. Whether that choice was deliberate is not known.
- **Log history shows every health figure in the same colour** (green in dark mode), even 1% and 71%. index.html:2728.
- **RAM reads low:** the 12 GB S25+ shows 11 GB; a simulated 16 GB phone shows 15 GB. parser.rs:253.
- **Capacity figures disagree:** Current Capacity stays at the scan value while the bar updates. In the live run the estimated total moved between 4796 and 4873 mAh with no hint it is an estimate.
- **"Li-ion" disappears** from Temperature / Tech once Live updates. index.html:2910.
- **Temperature unit:** changed while Live is stopped, the Live tile stays in C while other places show F. index.html:2747-2748.
- **Low contrast in light mode:** green health text 2.0 to 2.3:1, live Power and Current 2.28:1, amber pill 1.92:1 (the usual minimum is 4.5:1).
- **Monospace font at 130% in the smallest window** pushes Refresh and the connection badge off the edge.
- **Log's Save PDF is enabled on the first-launch welcome screen** although there is nothing to save. index.html:2697.
- **F5 empties the Log** while Overview keeps its results.
- **A very long label plus shop name** (all W) pushes the PDF footer to a second page.
- **Odd values:** dates such as 99999999 show as "9999-99-99"; battery `scale` is ignored, so 500 of 1000 shows 100%; dock power shows as "Battery".
- **Possible crash:** the parser panicked in a test on odd non-English model or date text (parser.rs:156, models.rs:161). The release build is set to close on a panic. Unlikely in practice.

## B. Suspicions, not proven
**Fixed (after 5.8.0):** 16 GB storage, and the window on small screens (it now fits 460 units of height and opens maximized there; not seen on a real small screen).

- The S25+ also reports a second health figure of 94 (`mSavedBatteryBsoh`); the app showed 98. After 5.8.0 it uses the lower of the two, until tests show which one is right.
- The app shows SM-S936U while the phone's own model property is SM-S936W (parser.rs:423).
- Some non-Samsung currents may be off by 1000 times (parser.rs:123).
- Health is hidden if capacity is over 105% of design, and 16 GB of storage shows as 32 GB.
- On a 1366x768 screen at 150% scaling only about 486 units of height are free, but the window needs at least 560, so its bottom would be off screen. Calculated, not seen on a real screen. A simulated view at 125% was fine.

## C. Matters of taste
- The app jumps to Overview when a scan starts, not when it finishes.
- "Screen" shows only a model code.
- Settings has a lot of empty space when maximized.

## D. What worked
- Level, voltage, current, health, cycles, patch and Android version matched raw ADB on the S25+.
- Live run: about the first 5 minutes of a planned 10 were reviewed. In the samples looked at, level, voltage, temperature and charge matched raw ADB (current varies between reads), with no steady memory growth.
- A phone on USB and Wi-Fi at once is listed once. Identical phones are numbered.
- PDFs were correct with normal text, a 60-character shop name, HTML, emoji, Korean and Arabic.
- Saving a PDF to a protected, missing, read-only or in-use target gave an error, kept the old file and left no temporary file.
- A simulated unplug during a PDF save, 15 rapid Save PDF clicks, 40 Live toggles and 30 Scan clicks were all safe.
- Installed app: the Save PDF window opens in the scan's folder with a sensible name (label, model, date), Cancel changes nothing, and a saved PDF with a realistic long label wrapped neatly on one page.
- Picking an older scan in Log history shows that scan, and the PDF data follows it.
- Layout is fine at 100% font size in the sizes tried. Ctrl plus, minus and 0 work. Wireless address checks are clear.
- The 35 existing unit tests pass. No JavaScript errors were seen.

## E. Not tested
- **Installed app:** the Save PDF overwrite prompt and the error box. Testing stopped because someone was using the app.
- **Real phone, hands on:** approval revoked, and a second real phone. Both were only simulated. Unplugging, replugging and locking are in section F.
- Copy, Projects, Open CSV, Open PDF guide and Change folder.
- Windows display scaling on a real screen.
- The rest of the 10-minute live run (the phone was no longer connected).
- QR pairing from start to finish, Restart ADB, Disconnect All, the updater and the installer.

## F. Fixed build on the real S25+ (2026-12-19)
A scratch build of the fixed code, read only. Scans and PDF saves ran nonstop while the phone was unplugged by hand.
- **Normal use:** health, cycles, voltage and temperature matched the phone's raw data. Auto-scan, the typed label, Live and Save PDF worked. The report was filed as Galaxy_S25_Plus, without the whole serial.
- **Unplugged during a scan:** that scan was reported as failed. No row without health was added, and no saved report lost its data. "No phone" appeared about 6 seconds after the error.
- **After unplugging:** results were marked "Phone disconnected" with the scan time, and Save PDF still worked. It is not certain that a PDF was being written at the moment of unplugging, but PDFs use data already read.
- **Plugged in again:** the note cleared and the phone was scanned again without help.
- **Locked, screen off for 20 seconds:** scans carried on normally.
- **Totals for that run:** 146 scans saved, 96 PDFs requested, no page errors.
- **Not shown by one real phone:** the missing-health case (this phone reports 98%) and swapping between phones. Those remain simulated.
- Screenshot: `bug-report-images/fixed-unplugged-s25plus.png`
