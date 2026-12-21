//! USB link to an iPhone in recovery or DFU mode. In these modes the iPhone is
//! not on Apple's device service, so it is spoken to directly, through the
//! drivers that come with Apple's software.

use idevice::restore::recovery::{
    ControlSetup, DeviceInfo, Mode, RecoveryFuture, RecoveryTransport,
};
use idevice::restore::RestoreError;
use idevice::IdeviceError;
use nusb::transfer::{Buffer, Bulk, ControlIn, ControlOut, ControlType, Out, Recipient};
use nusb::MaybeFuture;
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

/// Opens the phone with exactly this ECID, or waits for it. Other phones are
/// never opened.
pub async fn open(ecid: u64, wait: Duration) -> Result<Box<dyn RecoveryTransport>, IdeviceError> {
    let end = tokio::time::Instant::now() + wait;
    let mut last = None;
    loop {
        for info in nusb::list_devices().await.map_err(usb_err)? {
            let serial = info.serial_number().unwrap_or_default();
            if info.vendor_id() != APPLE
                || waiting(info.product_id(), serial).map(|w| w.ecid) != Some(ecid)
            {
                continue;
            }
            // Just after a restart Windows may still be setting the phone up
            match info.open().await {
                Ok(device) => {
                    return Ok(Box::new(Link {
                        device,
                        parts: Vec::new(),
                        product_id: info.product_id(),
                        serial: tidy(serial),
                    }))
                }
                Err(e) => last = Some(usb_err(e)),
            }
        }
        if tokio::time::Instant::now() >= end {
            return Err(last.unwrap_or(IdeviceError::DeviceNotFound));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

struct Link {
    device: nusb::Device,
    /// Windows only allows transfers through a claimed interface
    parts: Vec<nusb::Interface>,
    product_id: u16,
    serial: String,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Link({:#06x})", self.product_id)
    }
}

fn kind(request_type: u8) -> (ControlType, Recipient) {
    let control = match (request_type >> 5) & 0b11 {
        0 => ControlType::Standard,
        1 => ControlType::Class,
        _ => ControlType::Vendor,
    };
    let to = match request_type & 0x1F {
        0 => Recipient::Device,
        1 => Recipient::Interface,
        2 => Recipient::Endpoint,
        _ => Recipient::Other,
    };
    (control, to)
}

impl Link {
    fn main(&self) -> Result<nusb::Interface, IdeviceError> {
        self.parts.first().cloned().ok_or_else(|| usb_err("not claimed"))
    }
}

impl RecoveryTransport for Link {
    fn control_out<'a>(
        &'a mut self,
        setup: ControlSetup,
        data: &'a [u8],
        timeout_ms: u32,
    ) -> RecoveryFuture<'a, usize> {
        Box::pin(async move {
            let (control_type, recipient) = kind(setup.request_type);
            let out = ControlOut {
                control_type,
                recipient,
                request: setup.request,
                value: setup.value,
                index: setup.index,
                data,
            };
            self.main()?
                .control_out(out, Duration::from_millis(timeout_ms.into()))
                .await
                .map_err(usb_err)?;
            Ok(data.len())
        })
    }

    fn control_in<'a>(
        &'a mut self,
        setup: ControlSetup,
        length: u16,
        timeout_ms: u32,
    ) -> RecoveryFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let (control_type, recipient) = kind(setup.request_type);
            let ask = ControlIn {
                control_type,
                recipient,
                request: setup.request,
                value: setup.value,
                index: setup.index,
                length,
            };
            self.main()?
                .control_in(ask, Duration::from_millis(timeout_ms.into()))
                .await
                .map_err(usb_err)
        })
    }

    fn bulk_out<'a>(
        &'a mut self,
        endpoint: u8,
        data: &'a [u8],
        timeout_ms: u32,
    ) -> RecoveryFuture<'a, usize> {
        Box::pin(async move {
            let mut pipe = None;
            for part in self.parts.iter().rev() {
                if let Ok(p) = part.endpoint::<Bulk, Out>(endpoint) {
                    pipe = Some(p);
                    break;
                }
            }
            let mut pipe = pipe.ok_or_else(|| usb_err("no upload channel"))?;
            pipe.submit(Buffer::from(data.to_vec()));
            let wait = Duration::from_millis(timeout_ms.into());
            let done = tokio::time::timeout(wait, pipe.next_complete())
                .await
                .map_err(|_| usb_err("the phone stopped answering"))?;
            done.status.map_err(usb_err)?;
            Ok(data.len())
        })
    }

    fn serial_number(&mut self) -> RecoveryFuture<'_, String> {
        let serial = self.serial.clone();
        Box::pin(async move { Ok(serial) })
    }

    fn product_id(&self) -> u16 {
        self.product_id
    }

    /// Windows has already done this
    fn set_configuration(&mut self, _configuration: u8) -> RecoveryFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }

    fn claim_interface(&mut self, interface: u8, alt_setting: u8) -> RecoveryFuture<'_, ()> {
        Box::pin(async move {
            let part = self.device.claim_interface(interface).await.map_err(usb_err)?;
            if alt_setting != 0 {
                part.set_alt_setting(alt_setting).await.map_err(usb_err)?;
            }
            self.parts.push(part);
            Ok(())
        })
    }

    /// Only DFU mode needs this, after an upload. Windows has no general USB
    /// reset, so Apple's driver is asked to do it.
    fn reset(&mut self) -> RecoveryFuture<'_, ()> {
        self.parts.clear();
        let id = format!("pid_{:04x}", self.product_id);
        let ecid = DeviceInfo::parse(&self.serial.to_ascii_uppercase()).ecid;
        Box::pin(async move {
            // The channel closes a moment after it is given back
            tokio::time::sleep(Duration::from_millis(200)).await;
            ecid.is_some_and(|e| reset_port(&id, e))
                .then_some(())
                .ok_or_else(|| usb_err("the phone could not be restarted"))
        })
    }
}

#[cfg(windows)]
fn reset_port(id: &str, ecid: u64) -> bool {
    use std::ffi::c_void;
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    #[link(name = "cfgmgr32")]
    extern "system" {
        fn CM_Get_Device_Interface_List_SizeW(
            len: *mut u32,
            class: *const [u8; 16],
            device: *const u16,
            flags: u32,
        ) -> u32;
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
        fn DeviceIoControl(
            device: *mut c_void,
            code: u32,
            input: *const c_void,
            input_len: u32,
            output: *mut c_void,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
    }
    /// {664be590-54bd-4964-8a8c-6cd1314f6dc2}, from Apple's driver
    const CLASS: [u8; 16] = [
        0x90, 0xE5, 0x4B, 0x66, 0xBD, 0x54, 0x64, 0x49, 0x8A, 0x8C, 0x6C, 0xD1, 0x31, 0x4F, 0x6D, 0xC2,
    ];
    const RESET: u32 = 0x22000C;
    let mut len = 0u32;
    // SAFETY: the second call gets a buffer of exactly the length passed with it.
    let list = unsafe {
        if CM_Get_Device_Interface_List_SizeW(&mut len, &CLASS, std::ptr::null(), 0) != 0 || len == 0 {
            return false;
        }
        let mut buf = vec![0u16; len as usize];
        if CM_Get_Device_Interface_ListW(&CLASS, std::ptr::null(), buf.as_mut_ptr(), len, 0) != 0 {
            return false;
        }
        buf
    };
    list.split(|c| *c == 0).any(|path| {
        let path = String::from_utf16_lossy(path);
        // The path holds the phone's ID text, so no other phone can match
        let text = path.split('#').nth(2).unwrap_or_default().to_ascii_uppercase();
        if !path.to_ascii_lowercase().contains(id) || DeviceInfo::parse(&tidy(&text)).ecid != Some(ecid) {
            return false;
        }
        let Ok(device) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(3)
            .open(&path)
        else {
            return false;
        };
        let mut returned = 0u32;
        // SAFETY: the handle is open for the whole call and no buffers are passed.
        unsafe {
            DeviceIoControl(
                device.as_raw_handle(),
                RESET,
                std::ptr::null(),
                0,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            ) != 0
        }
    })
}

#[cfg(not(windows))]
fn reset_port(_id: &str, _ecid: u64) -> bool {
    false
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

    #[test]
    fn phones_in_normal_use_and_unreadable_ones_are_left_out() {
        assert_eq!(waiting(0x12A8, "CPID:8015 BDID:0A ECID:1"), None);
        assert_eq!(waiting(0x1281, "6&1A2B3C&0&2"), None);
        assert_eq!(waiting(0x1281, "CPID:8015 BDID:0A ECID:0"), None);
    }
}
