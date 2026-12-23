//! USB link to an iPhone in recovery or DFU mode. In these modes the iPhone is
//! not on Apple's device service, so it is spoken to directly, through the
//! drivers that come with Apple's software.

use idevice::restore::recovery::{
    ControlSetup, DeviceInfo, Mode, RecoveryFuture, RecoveryTransport,
};
use idevice::restore::RestoreError;
use idevice::IdeviceError;
use nusb::MaybeFuture;
use std::sync::Arc;
use std::time::Duration;

const APPLE: u16 = 0x05AC;

/// An iPhone waiting in recovery or DFU mode.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub ecid: u64,
    pub chip: u64,
    pub board: u64,
    pub serial: Option<String>,
    pub dfu: bool,
}

/// Windows writes the spaces of the phone's ID text as underscores.
fn tidy(serial: &str) -> String {
    if serial.contains(' ') {
        serial.to_string()
    } else {
        serial.replace('_', " ")
    }
}

fn waiting(product_id: u16, serial: &str) -> Option<Waiting> {
    let mode = Mode::from_product_id(product_id)?;
    let info = DeviceInfo::parse(&tidy(serial).to_ascii_uppercase());
    Some(Waiting {
        ecid: info.ecid.filter(|e| *e != 0)?,
        chip: info.cpid?,
        board: info.bdid?,
        serial: info.srnm.filter(|s| !s.is_empty()),
        dfu: !mode.is_recovery(),
    })
}

/// Every iPhone in recovery or DFU mode. Only reads what Windows already knows.
pub fn list() -> Vec<Waiting> {
    let Ok(devices) = nusb::list_devices().wait() else {
        return Vec::new();
    };
    devices
        .filter(|d| d.vendor_id() == APPLE)
        .filter_map(|d| waiting(d.product_id(), d.serial_number().unwrap_or_default()))
        .collect()
}

fn usb_err(e: impl std::fmt::Display) -> IdeviceError {
    IdeviceError::Restore(RestoreError::Recovery(format!("usb: {e}")))
}

/// Opens the phone with exactly this ECID, or waits for it. The number is read
/// over the same connection that is used afterwards; any other phone is let go
/// again without being told anything.
pub async fn open(ecid: u64, wait: Duration) -> Result<Box<dyn RecoveryTransport>, IdeviceError> {
    let end = tokio::time::Instant::now() + wait;
    let mut last = None;
    loop {
        for (path, product_id) in apple_driver::doors() {
            // Just after a restart Windows may still be setting the phone up
            match Link::open(path, product_id).await {
                Ok(link) if waiting(product_id, &link.serial).map(|w| w.ecid) == Some(ecid) => {
                    return Ok(Box::new(link))
                }
                Ok(_) => {}
                Err(e) => last = Some(e),
            }
        }
        if tokio::time::Instant::now() >= end {
            // Say "not there" only if it really is not
            let there = list().iter().any(|w| w.ecid == ecid);
            return Err(last.filter(|_| there).unwrap_or(IdeviceError::DeviceNotFound));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

#[derive(Debug)]
struct Link {
    door: Arc<std::fs::File>,
    product_id: u16,
    serial: String,
}

/// What the phone says about itself. Byte 16 is the number of the text with its
/// chip, board and ECID.
const ABOUT: ControlSetup = ControlSetup { request_type: 0x80, request: 6, value: 0x0100, index: 0 };
const ABOUT_LEN: u16 = 18;

fn text_number(n: u8) -> ControlSetup {
    ControlSetup { value: 0x0300 | u16::from(n), index: 0x0409, ..ABOUT }
}

impl Link {
    async fn open(path: String, product_id: u16) -> Result<Link, IdeviceError> {
        let door = tokio::task::spawn_blocking(move || apple_driver::open(&path))
            .await
            .map_err(usb_err)?
            .map_err(usb_err)?;
        let mut link = Link { door: Arc::new(door), product_id, serial: String::new() };
        let about = link.control_in(ABOUT, ABOUT_LEN, 2_000).await?;
        let number = *about.get(16).ok_or_else(|| usb_err("the phone's answer was cut off"))?;
        let text = link.control_in(text_number(number), 255, 2_000).await?;
        let units: Vec<u16> = text.chunks_exact(2).skip(1).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        link.serial = String::from_utf16_lossy(&units);
        Ok(link)
    }

    /// Sends a request to Apple's driver and returns what it answers.
    async fn ask(&self, code: u32, data: Vec<u8>, timeout_ms: u32) -> Result<Vec<u8>, IdeviceError> {
        let door = self.door.clone();
        tokio::task::spawn_blocking(move || apple_driver::ask(&door, code, data, timeout_ms))
            .await
            .map_err(usb_err)?
            .map_err(usb_err)
    }

    async fn control(&self, setup: ControlSetup, length: u16, data: &[u8], timeout_ms: u32) -> Result<Vec<u8>, IdeviceError> {
        let mut answer = self.ask(apple_driver::CONTROL, control_packet(setup, length, data), timeout_ms).await?;
        if answer.len() < HEAD {
            return Err(usb_err("the phone's answer was cut off"));
        }
        answer.drain(..HEAD);
        answer.truncate(length.into());
        Ok(answer)
    }
}

const HEAD: usize = 8;

/// The standard eight bytes of a USB request, then the data or room for it
fn control_packet(setup: ControlSetup, length: u16, data: &[u8]) -> Vec<u8> {
    let mut packet = vec![setup.request_type, setup.request];
    for word in [setup.value, setup.index, length] {
        packet.extend_from_slice(&word.to_le_bytes());
    }
    packet.extend_from_slice(data);
    packet.resize(HEAD + usize::from(length), 0);
    packet
}

impl RecoveryTransport for Link {
    fn control_out<'a>(
        &'a mut self,
        setup: ControlSetup,
        data: &'a [u8],
        timeout_ms: u32,
    ) -> RecoveryFuture<'a, usize> {
        Box::pin(async move {
            let length = u16::try_from(data.len()).map_err(usb_err)?;
            self.control(setup, length, data, timeout_ms).await?;
            Ok(data.len())
        })
    }

    fn control_in<'a>(
        &'a mut self,
        setup: ControlSetup,
        length: u16,
        timeout_ms: u32,
    ) -> RecoveryFuture<'a, Vec<u8>> {
        Box::pin(self.control(setup, length, &[], timeout_ms))
    }

    /// The driver has a single upload channel
    fn bulk_out<'a>(
        &'a mut self,
        _endpoint: u8,
        data: &'a [u8],
        timeout_ms: u32,
    ) -> RecoveryFuture<'a, usize> {
        Box::pin(async move { Ok(self.ask(apple_driver::UPLOAD, data.to_vec(), timeout_ms).await?.len()) })
    }

    fn serial_number(&mut self) -> RecoveryFuture<'_, String> {
        let serial = self.serial.clone();
        Box::pin(async move { Ok(serial) })
    }

    fn product_id(&self) -> u16 {
        self.product_id
    }

    /// Apple's driver has already done this and the next one
    fn set_configuration(&mut self, _configuration: u8) -> RecoveryFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }

    fn claim_interface(&mut self, _interface: u8, _alt_setting: u8) -> RecoveryFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }

    /// Only DFU mode needs this, after an upload. The phone leaves while it is
    /// being asked, so an error says nothing.
    fn reset(&mut self) -> RecoveryFuture<'_, ()> {
        Box::pin(async move {
            let _ = self.ask(apple_driver::RESET, Vec::new(), 10_000).await;
            Ok(())
        })
    }
}

/// The product number in a device path like `\\?\usb#vid_05ac&pid_1281&mi_00#...`
fn product_in(path: &str) -> Option<u16> {
    let path = path.to_ascii_lowercase();
    let id = path.split_once("vid_05ac&pid_")?.1.get(..4)?;
    u16::from_str_radix(id, 16).ok()
}

/// Apple's Windows driver keeps iPhones in these modes to itself. It has one way
/// in for recovery mode and one for DFU mode, with its own request numbers.
#[cfg(windows)]
mod apple_driver {
    use super::{product_in, Mode};
    use std::ffi::c_void;
    use std::fs::File;
    use std::io::Error;
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};

    pub const CONTROL: u32 = 0x2200A0;
    pub const UPLOAD: u32 = 0x2201B6;
    pub const RESET: u32 = 0x22000C;

    /// {ed82a167-d61a-4af6-9ab6-11e52236c576}
    const RECOVERY: [u8; 16] = [
        0x67, 0xA1, 0x82, 0xED, 0x1A, 0xD6, 0xF6, 0x4A, 0x9A, 0xB6, 0x11, 0xE5, 0x22, 0x36, 0xC5, 0x76,
    ];
    /// {b8085869-feb9-404b-8cb1-1e5c14fa8c54}
    const DFU: [u8; 16] = [
        0x69, 0x58, 0x08, 0xB8, 0xB9, 0xFE, 0x4B, 0x40, 0x8C, 0xB1, 0x1E, 0x5C, 0x14, 0xFA, 0x8C, 0x54,
    ];

    #[repr(C)]
    struct Overlapped {
        internal: [usize; 2],
        offset: [u32; 2],
        event: *mut c_void,
    }

    #[link(name = "cfgmgr32")]
    extern "system" {
        fn CM_Get_Device_Interface_List_SizeW(len: *mut u32, class: *const [u8; 16], device: *const u16, flags: u32) -> u32;
        fn CM_Get_Device_Interface_ListW(
            class: *const [u8; 16],
            device: *const u16,
            buf: *mut u16,
            len: u32,
            flags: u32,
        ) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(security: *const c_void, manual: i32, set: i32, name: *const u16) -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
        fn CancelIoEx(file: *mut c_void, overlapped: *mut Overlapped) -> i32;
        fn GetOverlappedResult(file: *mut c_void, overlapped: *mut Overlapped, count: *mut u32, wait: i32) -> i32;
        fn DeviceIoControl(
            file: *mut c_void,
            code: u32,
            input: *const c_void,
            input_len: u32,
            output: *mut c_void,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut Overlapped,
        ) -> i32;
    }

    fn paths(class: &[u8; 16]) -> Vec<String> {
        let mut len = 0u32;
        // SAFETY: the second call gets a buffer of exactly the length passed with it.
        let buf = unsafe {
            if CM_Get_Device_Interface_List_SizeW(&mut len, class, std::ptr::null(), 0) != 0 || len == 0 {
                return Vec::new();
            }
            let mut buf = vec![0u16; len as usize];
            if CM_Get_Device_Interface_ListW(class, std::ptr::null(), buf.as_mut_ptr(), len, 0) != 0 {
                return Vec::new();
            }
            buf
        };
        buf.split(|c| *c == 0).filter(|p| !p.is_empty()).map(String::from_utf16_lossy).collect()
    }

    /// Every way in, with the product number. In recovery mode the second one
    /// also shows up, for something else, so each is only used for its own mode.
    pub fn doors() -> Vec<(String, u16)> {
        let of = |class, recovery: bool| {
            paths(class).into_iter().filter_map(move |path| {
                let id = product_in(&path)?;
                (Mode::from_product_id(id)?.is_recovery() == recovery).then_some((path, id))
            })
        };
        of(&RECOVERY, true).chain(of(&DFU, false)).collect()
    }

    pub fn open(path: &str) -> Result<File, Error> {
        const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(3)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(path)
    }

    /// One request. `data` is both what is sent and the room for the answer.
    pub fn ask(door: &File, code: u32, mut data: Vec<u8>, timeout_ms: u32) -> Result<Vec<u8>, Error> {
        const PENDING: i32 = 997;
        let file = door.as_raw_handle();
        let len = data.len() as u32;
        let mut count = 0u32;
        // SAFETY: `data` and `state` outlive the request. After a timeout it is
        // cancelled, and the last call waits until Windows is done with both.
        unsafe {
            let event = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if event.is_null() {
                return Err(Error::last_os_error());
            }
            let mut state = Overlapped { internal: [0; 2], offset: [0; 2], event };
            let room = data.as_mut_ptr().cast::<c_void>();
            let started = DeviceIoControl(file, code, room, len, room, len, std::ptr::null_mut(), &mut state) != 0;
            let mut result = if started { Ok(()) } else { Err(Error::last_os_error()) };
            if started || matches!(&result, Err(e) if e.raw_os_error() == Some(PENDING)) {
                let late = WaitForSingleObject(event, timeout_ms) != 0;
                if late {
                    CancelIoEx(file, &mut state);
                }
                result = match GetOverlappedResult(file, &mut state, &mut count, 1) {
                    0 if late => Err(Error::other("the phone stopped answering")),
                    0 => Err(Error::last_os_error()),
                    _ => Ok(()),
                };
            }
            CloseHandle(event);
            result?;
        }
        data.truncate(count as usize);
        Ok(data)
    }
}

#[cfg(not(windows))]
mod apple_driver {
    use std::{fs::File, io::Error};
    pub const CONTROL: u32 = 0;
    pub const UPLOAD: u32 = 0;
    pub const RESET: u32 = 0;
    pub fn doors() -> Vec<(String, u16)> {
        Vec::new()
    }
    pub fn open(_path: &str) -> Result<File, Error> {
        Err(Error::other("only on Windows"))
    }
    pub fn ask(_door: &File, _code: u32, _data: Vec<u8>, _timeout_ms: u32) -> Result<Vec<u8>, Error> {
        Err(Error::other("only on Windows"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_id_text_the_way_windows_stores_it() {
        let text = "CPID:8015_CPRV:11_CPFM:03_SCEP:01_BDID:0A_ECID:001122334455AABB_IBFL:3D_SRNM:[TESTSERIAL12]";
        for text in [text.to_string(), text.replace('_', " "), text.to_ascii_lowercase()] {
            let w = waiting(0x1281, &text).unwrap();
            assert_eq!((w.ecid, w.chip, w.board, w.dfu), (0x0011_2233_4455_AABB, 0x8015, 0x0A, false));
            assert_eq!(w.serial.as_deref(), Some("TESTSERIAL12"));
        }
        let dfu = waiting(0x1227, "CPID:8015_BDID:0A_ECID:001122334455AABB_SRTG:[IBOOT-3332.0.0.1.23]").unwrap();
        assert!(dfu.dfu && dfu.serial.is_none());
    }

    /// Asks an iPhone in recovery mode for its version and changes nothing:
    /// `cargo test --lib live_recovery -- --ignored --nocapture`
    #[test]
    #[ignore = "needs an iPhone in recovery mode"]
    fn live_recovery_answers() {
        let found = list();
        assert_eq!(found.len(), 1, "exactly one iPhone in recovery mode");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let link = open(found[0].ecid, Duration::from_secs(5)).await.unwrap();
            let mut phone = idevice::restore::RecoveryDevice::new(link).await.unwrap();
            let info = phone.info();
            println!("chip {:x?} board {:x?}", info.cpid, info.bdid);
            println!("nonces: {} {}", info.ap_nonce.is_some(), info.sep_nonce.is_some());
            let version = phone.getenv("build-version").await.unwrap();
            println!("build-version {}", String::from_utf8_lossy(&version));
        });
    }

    #[test]
    fn requests_are_packed_the_way_the_driver_wants_them() {
        let setup = ControlSetup::new(0x40, 1, 0x0203, 0x0405);
        assert_eq!(control_packet(setup, 2, b"ab"), [0x40, 1, 3, 2, 5, 4, 2, 0, b'a', b'b']);
        assert_eq!(control_packet(text_number(3), 3, &[]), [0x80, 6, 3, 3, 9, 4, 3, 0, 0, 0, 0]);
        let path = r"\\?\USB#VID_05AC&PID_1281&MI_00#6&1a2b3c&0&0000#{ed82a167-d61a-4af6-9ab6-11e52236c576}\x";
        assert_eq!(product_in(path), Some(0x1281));
        assert_eq!(product_in(r"\\?\USB#VID_18D1&PID_4EE7#1"), None);
    }

    #[test]
    fn phones_in_normal_use_and_unreadable_ones_are_left_out() {
        assert_eq!(waiting(0x12A8, "CPID:8015 BDID:0A ECID:1"), None);
        assert_eq!(waiting(0x1281, "6&1A2B3C&0&2"), None);
        assert_eq!(waiting(0x1281, "CPID:8015 BDID:0A ECID:0"), None);
    }
}
