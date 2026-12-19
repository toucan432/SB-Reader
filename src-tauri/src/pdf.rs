//! Saves the page's print view as a PDF with the WebView2 that already runs the
//! app. It works offline, handles every language and needs no PDF library.

use std::path::Path;
use tauri::WebviewWindow;

/// Width and height in inches.
pub type Paper = (f64, f64);
pub const LETTER: Paper = (8.5, 11.0);
pub const A4: Paper = (8.27, 11.69);

/// Paper size set in Windows' region settings: US Letter or A4.
#[cfg(windows)]
pub fn regional_paper() -> Paper {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocaleInfoEx(name: *const u16, lc_type: u32, data: *mut u16, len: i32) -> i32;
    }
    const LOCALE_IPAPERSIZE: u32 = 0x100A;
    let mut buf = [0u16; 8];
    // SAFETY: a null name means the user's own locale; the buffer length is passed along.
    let n = unsafe {
        GetLocaleInfoEx(std::ptr::null(), LOCALE_IPAPERSIZE, buf.as_mut_ptr(), buf.len() as i32)
    };
    // "1" Letter and "5" Legal are the North American sizes; "8" A3 and "9" A4 the rest
    match n > 0 && (buf[0] == b'1' as u16 || buf[0] == b'5' as u16) {
        true => LETTER,
        false => A4,
    }
}

#[cfg(not(windows))]
pub fn regional_paper() -> Paper {
    A4
}

/// Blocks until the file is written. Must not run on the main thread, because
/// WebView2 needs that thread to finish the job.
#[cfg(windows)]
pub fn print_to_pdf(win: &WebviewWindow, target: &Path, paper: Paper) -> Result<(), String> {
    use std::sync::mpsc;
    use std::time::Duration;

    // Print beside the target and swap it in at the end, so a failed print
    // never destroys the PDF that is being replaced.
    let dir = target.parent().ok_or("No folder selected.")?;
    let tmp = dir.join(format!(".sb_reader_{}.tmp.pdf", std::process::id()));
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let tmp_print = tmp.clone();
    win.with_webview(move |wv| {
        let tx_done = tx.clone();
        // SAFETY: with_webview runs this on the main thread, which owns the WebView2 objects.
        let started = unsafe {
            start_print(&wv.controller(), &tmp_print, paper, move |res| {
                let _ = tx_done.send(res);
            })
        };
        if let Err(e) = started {
            let _ = tx.send(Err(e.message()));
        }
    })
    .map_err(|e| e.to_string())?;

    let printed = rx
        .recv_timeout(Duration::from_secs(30))
        .unwrap_or_else(|_| Err("Windows did not finish the PDF in time.".into()));
    let done = printed.and_then(|_| {
        std::fs::rename(&tmp, target)
            .map_err(|e| format!("{} (is the old PDF still open in another program?)", e))
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

#[cfg(windows)]
unsafe fn start_print(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    path: &Path,
    paper: Paper,
    done: impl FnOnce(Result<(), String>) + 'static,
) -> windows_core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment6, ICoreWebView2_2, ICoreWebView2_7,
    };
    use webview2_com::PrintToPdfCompletedHandler;
    use windows_core::{Interface, HSTRING};

    let core = controller.CoreWebView2()?;
    let env: ICoreWebView2Environment6 = core.cast::<ICoreWebView2_2>()?.Environment()?.cast()?;
    let opts = env.CreatePrintSettings()?;
    opts.SetPageWidth(paper.0)?;
    opts.SetPageHeight(paper.1)?;
    // The page adds its own white margin (#pdfReport padding). Margins set here
    // are painted in the window's dark background colour.
    opts.SetMarginTop(0.0)?;
    opts.SetMarginBottom(0.0)?;
    opts.SetMarginLeft(0.0)?;
    opts.SetMarginRight(0.0)?;
    opts.SetScaleFactor(1.0)?;
    opts.SetShouldPrintBackgrounds(true)?;
    opts.SetShouldPrintHeaderAndFooter(false)?;

    let handler = PrintToPdfCompletedHandler::create(Box::new(move |code, ok| {
        done(match code {
            Err(e) => Err(e.message()),
            Ok(()) if !ok => Err("The file could not be written in this folder.".into()),
            Ok(()) => Ok(()),
        });
        Ok(())
    }));
    core.cast::<ICoreWebView2_7>()?
        .PrintToPdf(&HSTRING::from(path.as_os_str()), &opts, &handler)
}

#[cfg(not(windows))]
pub fn print_to_pdf(_win: &WebviewWindow, _target: &Path, _paper: Paper) -> Result<(), String> {
    Err("PDF reports are only available on Windows.".into())
}
