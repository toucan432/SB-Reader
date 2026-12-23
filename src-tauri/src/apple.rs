//! iPhones over USB, through Apple's own device service (installed with Apple
//! Devices or iTunes). Independent of ADB: a thread of its own keeps the list
//! of iPhones, so a missing service or a hanging iPhone never delays Android.

use crate::adb::AdbDevice;
use crate::models::format_storage_tier;
use crate::parser::{LiveSample, Telemetry};
use idevice::{
    diagnostics_relay::DiagnosticsRelayClient,
    lockdown::LockdownClient,
    pairing_file::PairingFile,
    provider::{IdeviceProvider, UsbmuxdProvider},
    usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdDevice},
    IdeviceError, IdeviceService,
};
use plist::{Dictionary, Value};
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const BRAND: &str = "apple";
const LABEL: &str = "SB-Reader";
/// Stands in for an iPhone that Windows sees but Apple's service does not
const UNSEEN: &str = "iphone-not-readable";

// ---------------------------------------------------------------- errors

#[derive(Debug, Clone, PartialEq)]
enum Fail {
    NoService,
    Untrusted,
    Denied,
    Locked,
    Gone,
    Slow,
    Other(String),
}

impl From<IdeviceError> for Fail {
    fn from(e: IdeviceError) -> Self {
        match e {
            IdeviceError::InvalidHostID | IdeviceError::PairingDialogResponsePending => Fail::Untrusted,
            IdeviceError::UserDeniedPairing => Fail::Denied,
            IdeviceError::PasswordProtected | IdeviceError::DeviceLocked => Fail::Locked,
            IdeviceError::Socket(_)
            | IdeviceError::Usbmuxd(_)
            | IdeviceError::DeviceNotFound
            | IdeviceError::NoEstablishedConnection => Fail::Gone,
            other => Fail::Other(other.to_string()),
        }
    }
}

impl Fail {
    fn message(&self) -> String {
        match self {
            Fail::NoService => Link::NoService.hint().1.to_string(),
            Fail::Untrusted => Link::Trust.hint().1.to_string(),
            Fail::Denied => Link::Denied.hint().1.to_string(),
            Fail::Locked => Link::Locked.hint().1.to_string(),
            Fail::Gone => "The connection to the iPhone was lost. Check the cable and scan again.".into(),
            Fail::Slow => "The iPhone did not answer in time. Unlock it, plug it in again and scan.".into(),
            Fail::Other(e) => format!("The iPhone could not be read ({}).", e),
        }
    }
}

// ---------------------------------------------------------------- phone list

#[derive(Debug, Clone, Copy, PartialEq)]
enum Link {
    Ready,
    /// Waiting for a tap on Trust
    Trust,
    Locked,
    Denied,
    Failed,
    NoService,
    NotListed,
    /// iPhone 15 and later: recognised, but no values are shown until checked
    UsbC,
    /// iPad, iPod or watch: not shown
    NotAPhone,
}

impl Link {
    /// Short text for the connection badge, full text for Overview
    fn hint(self) -> (&'static str, &'static str) {
        match self {
            Link::Ready | Link::NotAPhone => ("", ""),
            Link::Trust => (
                "Unlock the iPhone and tap Trust",
                "Unlock the iPhone, tap Trust and enter its passcode on the phone.",
            ),
            Link::Locked => ("Unlock the iPhone", "The iPhone is locked. Unlock it and keep the screen on."),
            Link::Denied => (
                "Trust was declined",
                "Don't Trust was tapped on the iPhone. Unplug it, plug it in again and tap Trust.",
            ),
            Link::Failed => (
                "iPhone not answering",
                "The iPhone is not answering. Unlock it, or unplug it and plug it in again.",
            ),
            Link::NoService => (
                "Apple software needed",
                "To read iPhones, Windows needs Apple's free software. Install Apple Devices from the Microsoft Store (or iTunes from apple.com), open it once, then plug the iPhone in again.",
            ),
            Link::UsbC => (
                "iPhone not supported yet",
                "SB-Reader reads iPhones with a Lightning port for now. Support for iPhones with USB-C (iPhone 15 and later) is planned.",
            ),
            Link::NotListed => (
                "Unlock the iPhone",
                "Unlock the iPhone. If nothing happens, unplug it and plug it in again while it is unlocked. If that does not help, restart the PC.",
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Phone {
    udid: String,
    /// New each time a phone is plugged in
    device_id: u32,
    product_type: String,
    serial: String,
    link: Link,
}

#[derive(Default)]
struct Registry {
    /// Goes up with every change
    version: u64,
    phones: Vec<Phone>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry { version: 0, phones: Vec::new() });

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Registry {
    fn set(&mut self, phone: Phone) {
        match self.phones.iter_mut().find(|p| p.udid == phone.udid) {
            Some(p) if *p == phone => return,
            Some(p) => *p = phone,
            None => self.phones.push(phone),
        }
        self.version += 1;
    }

    fn retain(&mut self, keep: impl Fn(&Phone) -> bool) {
        let before = self.phones.len();
        self.phones.retain(keep);
        if self.phones.len() != before {
            self.version += 1;
        }
    }

    fn set_link(&mut self, udid: &str, device_id: u32, link: Link) {
        if let Some(p) = self.phones.iter().find(|p| p.udid == udid && p.device_id == device_id) {
            let changed = Phone { link, ..p.clone() };
            self.set(changed);
        }
    }

    /// Same shape as an Android phone, so the rest of the app treats both alike
    fn devices(&self) -> Vec<AdbDevice> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut list: Vec<&Phone> = self.phones.iter().filter(|p| p.link != Link::NotAPhone).collect();
        list.sort_by_key(|p| p.link != Link::Ready);
        list.into_iter()
            .map(|p| {
                let base = marketing_name(&p.product_type);
                let n = seen.entry(base.clone()).or_insert(0);
                *n += 1;
                AdbDevice {
                    name: if *n > 1 { format!("{} #{}", base, n) } else { base },
                    hardware_model: p.product_type.clone(),
                    codename: p.product_type.clone(),
                    manufacturer: "Apple".to_string(),
                    serial: p.udid.clone(),
                    hw_serial: p.serial.clone(),
                    connection: "USB".to_string(),
                    brand: BRAND.to_string(),
                    authorized: p.link == Link::Ready,
                }
            })
            .collect()
    }
}

/// The iPhones plugged in now, and a number that changes when the list does.
pub fn devices() -> (u64, Vec<AdbDevice>) {
    let reg = lock(&REGISTRY);
    (reg.version, reg.devices())
}

pub fn list_version() -> u64 {
    lock(&REGISTRY).version
}

/// What to do about an iPhone that cannot be read yet: (short, full) text.
pub fn hint(udid: &str) -> (&'static str, &'static str) {
    lock(&REGISTRY)
        .phones
        .iter()
        .find(|p| p.udid == udid)
        .map(|p| p.link)
        .filter(|l| *l != Link::Ready)
        .unwrap_or(Link::Failed)
        .hint()
}

/// Keeps the list up to date until `stop`. `on_tick` runs after every look.
pub fn watch(stop: Arc<AtomicBool>, mut on_tick: impl FnMut()) {
    let mut unlisted_for = 0;
    while !stop.load(Ordering::Relaxed) {
        // An iPhone that is being restored must be left alone
        if crate::restore::running() {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }
        let listed = run(3, usb_devices());
        let connected = listed.as_deref().unwrap_or(&[]);
        let missing = if connected.is_empty() && iphone_on_usb() {
            unlisted_for += 1;
            match &listed {
                // Installed, but stuck
                Err(Fail::Slow) => Some(Link::NotListed),
                Err(_) => Some(Link::NoService),
                // Normal for a moment after plugging in
                Ok(_) if unlisted_for > 5 => Some(Link::NotListed),
                Ok(_) => None,
            }
        } else {
            unlisted_for = 0;
            None
        };
        {
            let mut reg = lock(&REGISTRY);
            reg.retain(|p| {
                (p.udid == UNSEEN && missing.is_some())
                    || connected.iter().any(|d| d.udid == p.udid && d.device_id == p.device_id)
            });
            if let Some(link) = missing {
                reg.set(Phone {
                    udid: UNSEEN.into(),
                    device_id: 0,
                    product_type: String::new(),
                    serial: String::new(),
                    link,
                });
            }
        }
        for dev in connected {
            let known = lock(&REGISTRY).phones.iter().find(|p| p.udid == dev.udid).map(|p| p.link);
            if matches!(known, None | Some(Link::Locked | Link::Failed)) {
                check(dev);
            }
        }
        on_tick();
        for _ in 0..8 {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Finds out what was plugged in and whether it trusts this PC. If it does
/// not, the iPhone is asked to show its Trust prompt.
fn check(dev: &UsbmuxdDevice) {
    let mut phone = Phone {
        udid: dev.udid.clone(),
        device_id: dev.device_id,
        product_type: String::new(),
        serial: String::new(),
        link: Link::Failed,
    };
    let prov = dev.to_provider(service(), LABEL);
    let kind = run(5, async {
        let mut ld = LockdownClient::connect(&prov).await?;
        let v = ld.get_value(Some("ProductType"), None).await?;
        Ok(v.as_string().unwrap_or_default().to_string())
    });
    match kind {
        Ok(t) if !t.starts_with("iPhone") => phone.link = Link::NotAPhone,
        Ok(t) if has_usb_c(&t) => {
            phone.product_type = t;
            phone.link = Link::UsbC;
        }
        Ok(t) => {
            phone.product_type = t;
            match run(8, open_session(&prov)) {
                Ok((_, _, serial)) => {
                    phone.serial = serial;
                    phone.link = Link::Ready;
                }
                Err(Fail::Untrusted) => {
                    phone.link = Link::Trust;
                    let (udid, id) = (dev.udid.clone(), dev.device_id);
                    std::thread::spawn(move || {
                        let link = match run(180, ask_for_trust(&prov)) {
                            // `Failed` makes the next look read the serial and list it as ready
                            Ok(()) => Link::Failed,
                            Err(Fail::Denied) => Link::Denied,
                            Err(Fail::Locked) => Link::Locked,
                            Err(_) => Link::Failed,
                        };
                        lock(&REGISTRY).set_link(&udid, id, link);
                    });
                }
                Err(Fail::Locked) => phone.link = Link::Locked,
                Err(Fail::Denied) => phone.link = Link::Denied,
                Err(_) => {}
            }
        }
        Err(Fail::Locked) => phone.link = Link::Locked,
        Err(_) => {}
    }
    lock(&REGISTRY).set(phone);
}

// ---------------------------------------------------------------- connection

/// Runs one exchange with an iPhone, never longer than `secs`.
fn run<T>(secs: u64, work: impl Future<Output = Result<T, Fail>>) -> Result<T, Fail> {
    static RUNTIME: OnceLock<Option<tokio::runtime::Runtime>> = OnceLock::new();
    let rt = RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .ok()
        })
        .as_ref()
        .ok_or_else(|| Fail::Other("no runtime".into()))?;
    rt.block_on(async { tokio::time::timeout(Duration::from_secs(secs), work).await })
        .unwrap_or(Err(Fail::Slow))
}

/// Where Apple's device service listens
fn service() -> UsbmuxdAddr {
    UsbmuxdAddr::default()
}

async fn usb_devices() -> Result<Vec<UsbmuxdDevice>, Fail> {
    let mut mux = service().connect(1).await.map_err(|_| Fail::NoService)?;
    let devs = mux.get_devices().await.map_err(|_| Fail::NoService)?;
    Ok(devs.into_iter().filter(|d| d.connection_type == Connection::Usb).collect())
}

/// The library panics on a damaged trust record, which would close the whole
/// app. Run the same checks first.
// The newer provider would add a second, much larger crypto library. This link
// runs over the USB cable only.
#[allow(deprecated)]
fn usable(pf: &PairingFile) -> bool {
    use rustls::pki_types::{pem::PemObject, PrivateKeyDer};
    let Ok(key) = PrivateKeyDer::from_pem_slice(&pf.host_private_key) else {
        return false;
    };
    rustls::RootCertStore::empty().add(pf.root_certificate.clone()).is_ok()
        && rustls::sign::CertifiedKey::from_der(
            vec![pf.host_certificate.clone()],
            key,
            &rustls::crypto::ring::default_provider(),
        )
        .is_ok()
}

/// Trust given while the app is open. Only kept in memory.
static TRUSTED: Mutex<BTreeMap<String, PairingFile>> = Mutex::new(BTreeMap::new());

/// Opens a trusted session; also returns the serial number.
async fn open_session(prov: &UsbmuxdProvider) -> Result<(LockdownClient, PairingFile, String), Fail> {
    let given_now = lock(&TRUSTED).get(&prov.udid).cloned();
    let pf = match given_now {
        Some(pf) => pf,
        None => prov.get_pairing_file().await.map_err(|_| Fail::Untrusted)?,
    };
    if !usable(&pf) {
        return Err(Fail::Untrusted);
    }
    let mut ld = LockdownClient::connect(prov).await?;
    ld.start_session(&pf).await?;
    let serial = ld
        .get_value(Some("SerialNumber"), None)
        .await?
        .as_string()
        .unwrap_or_default()
        .to_string();
    Ok((ld, pf, serial))
}

/// Shows "Trust This Computer?" on the iPhone, waits for the answer and keeps
/// the trust record, also with Apple's service, as iTunes does.
async fn ask_for_trust(prov: &UsbmuxdProvider) -> Result<(), Fail> {
    let addr = service();
    let buid = addr.connect(2).await?.get_buid().await?;
    let mut ld = LockdownClient::connect(prov).await?;
    // The library panics on any other kind of key
    let key = ld.get_value(Some("DevicePublicKey"), None).await?;
    if !key.as_data().is_some_and(|k| k.starts_with(b"-----BEGIN RSA PUBLIC KEY-----")) {
        return Err(Fail::Other("unexpected device key".into()));
    }
    let record = ld.pair(new_host_id(), buid, None).await?;
    let bytes = record.clone().serialize()?;
    lock(&TRUSTED).insert(prov.udid.clone(), record);
    // Saves asking again next time. It fails when a tool with admin rights, such
    // as 3uTools, left an older record that Apple's service may not replace.
    if let Ok(mut mux) = addr.connect(3).await {
        let _ = mux.save_pair_record(&prov.udid, bytes).await;
    }
    Ok(())
}

/// Random ID in the form Apple uses. It names this trust record, nothing else.
fn new_host_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || {
        // Seeded by the system for every RandomState
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        h.finish()
    };
    let hex = format!("{:016X}{:016X}", part(), part());
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

async fn open_diagnostics(
    prov: &UsbmuxdProvider,
    ld: &mut LockdownClient,
    pf: &PairingFile,
) -> Result<DiagnosticsRelayClient, Fail> {
    let (port, ssl) = ld.start_service("com.apple.mobile.diagnostics_relay").await?;
    let mut conn = prov.connect(port).await?;
    if ssl {
        conn.start_session(pf, false).await?;
    }
    Ok(DiagnosticsRelayClient::new(conn))
}

async fn read_battery(diag: &mut DiagnosticsRelayClient) -> Result<Dictionary, Fail> {
    // Older iOS versions only answer to the second name
    for class in ["AppleSmartBattery", "IOPMPowerSource"] {
        if let Some(d) = diag.ioregistry(None, None, Some(class)).await? {
            if d.contains_key("CurrentCapacity") {
                return Ok(d);
            }
        }
    }
    Err(Fail::Other("it did not send any battery data".into()))
}

fn provider(udid: &str) -> Result<UsbmuxdProvider, Fail> {
    let reg = lock(&REGISTRY);
    let p = reg.phones.iter().find(|p| p.udid == udid).ok_or(Fail::Gone)?;
    Ok(UsbmuxdProvider {
        addr: service(),
        tag: p.device_id,
        udid: p.udid.clone(),
        device_id: p.device_id,
        label: LABEL.to_string(),
    })
}

/// Full scan of one iPhone.
pub fn scan(udid: &str) -> Result<Telemetry, String> {
    if crate::restore::running() {
        return Err("An iPhone is being restored. Scan again after that.".into());
    }
    let read = provider(udid).and_then(|prov| {
        run(12, async {
            let (mut ld, pf, _) = open_session(&prov).await?;
            let info = ld.get_value(None, None).await?.into_dictionary().unwrap_or_default();
            // Storage is a bonus: the battery result must not depend on it
            let disk = match ld.get_value(None, Some("com.apple.disk_usage")).await {
                Ok(v) => v.into_dictionary().unwrap_or_default(),
                Err(_) => Dictionary::new(),
            };
            let battery = read_battery(&mut open_diagnostics(&prov, &mut ld, &pf).await?).await?;
            let mut t = telemetry(&info, &disk, &battery);
            let find_my = ld.get_value(Some("IsAssociated"), Some("com.apple.fmip")).await;
            t.find_my = find_my.ok().and_then(|v| v.as_boolean());
            t.last_backup = crate::backup::last(udid);
            Ok(t)
        })
    });
    read.map_err(|e| {
        recheck(udid, &e);
        e.message()
    })
}

/// Trust was lost after the phone was listed: have the watcher look at it
/// again, and ask for Trust if needed.
fn recheck(udid: &str, e: &Fail) {
    if matches!(e, Fail::Untrusted | Fail::Denied | Fail::Locked) {
        let mut reg = lock(&REGISTRY);
        if let Some(id) = reg.phones.iter().find(|p| p.udid == udid).map(|p| p.device_id) {
            reg.set_link(udid, id, Link::Failed);
        }
    }
}

/// One live reading. The connection is kept open between readings.
pub fn poll_live(udid: &str) -> Option<LiveSample> {
    if crate::restore::running() {
        return None;
    }
    static OPEN: Mutex<Option<(String, u32, DiagnosticsRelayClient)>> = Mutex::new(None);
    let mut open = lock(&OPEN);
    let prov = provider(udid).ok()?;
    if let Some((u, id, mut diag)) = open.take() {
        if u == udid && id == prov.device_id {
            if let Ok(b) = run(3, read_battery(&mut diag)) {
                *open = Some((u, id, diag));
                return Some(live_sample(&b));
            }
        }
    }
    let (diag, b) = run(6, async {
        let (mut ld, pf, _) = open_session(&prov).await?;
        let mut diag = open_diagnostics(&prov, &mut ld, &pf).await?;
        let b = read_battery(&mut diag).await?;
        Ok((diag, b))
    })
    .map_err(|e| recheck(udid, &e))
    .ok()?;
    *open = Some((udid.to_string(), prov.device_id, diag));
    Some(live_sample(&b))
}

// ---------------------------------------------------------------- for a restore

/// iPhones in normal use: (ID, ready to be read)
pub fn connected() -> Vec<(String, bool)> {
    let reg = lock(&REGISTRY);
    let phones = reg.phones.iter().filter(|p| p.link != Link::NotAPhone);
    phones.map(|p| (p.udid.clone(), p.link == Link::Ready)).collect()
}

/// What has to be known about an iPhone before it is restored
pub struct Facts {
    pub udid: String,
    /// The name its owner gave it
    pub label: String,
    pub model: String,
    pub ecid: u64,
    pub chip: u64,
    pub board: u64,
    pub serial: String,
    pub imei: Option<String>,
    pub ios: Option<String>,
    pub battery: Option<i64>,
    pub find_my: Option<bool>,
}

async fn number(ld: &mut LockdownClient, key: &str) -> Result<u64, Fail> {
    ld.get_value(Some(key), None)
        .await?
        .as_unsigned_integer()
        .ok_or_else(|| Fail::Other(format!("no {key}")))
}

/// The list stands still while a phone is worked on. One that was plugged in again
/// meanwhile has a new number.
pub fn find_again(udid: &str) {
    for _ in 0..5 {
        if let Some(now) = run(3, usb_devices()).ok().and_then(|l| l.into_iter().find(|d| d.udid == udid)) {
            if let Some(p) = lock(&REGISTRY).phones.iter_mut().find(|p| p.udid == udid) {
                p.device_id = now.device_id;
            }
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

pub fn facts(udid: &str) -> Result<Facts, String> {
    let read = provider(udid).and_then(|prov| {
        run(12, async {
            let (mut ld, _, serial) = open_session(&prov).await?;
            let mut text = async |key: &str| match ld.get_value(Some(key), None).await {
                Ok(v) => v.as_string().map(String::from),
                Err(_) => None,
            };
            let (model, ios) = (text("ProductType").await, text("ProductVersion").await);
            let imei = text("InternationalMobileEquipmentIdentity").await;
            let label = text("DeviceName").await.unwrap_or_default();
            let battery = ld.get_value(Some("BatteryCurrentCapacity"), Some("com.apple.mobile.battery")).await;
            let find_my = ld.get_value(Some("IsAssociated"), Some("com.apple.fmip")).await;
            Ok(Facts {
                udid: udid.to_string(),
                label,
                model: model.ok_or_else(|| Fail::Other("no model".into()))?,
                ecid: number(&mut ld, "UniqueChipID").await?,
                chip: number(&mut ld, "ChipID").await?,
                board: number(&mut ld, "BoardId").await?,
                serial,
                imei: imei.filter(|i| !i.is_empty()),
                ios,
                battery: battery.ok().and_then(|v| v.as_unsigned_integer()).map(|v| v as i64),
                find_my: find_my.ok().and_then(|v| v.as_boolean()),
            })
        })
    });
    read.map_err(|e| {
        recheck(udid, &e);
        e.message()
    })
}

/// The trust record, for the copy of the app that does the restore
pub fn trust_record(udid: &str) -> Result<Vec<u8>, String> {
    provider(udid)
        .and_then(|prov| run(8, async { Ok(open_session(&prov).await?.1.serialize()?) }))
        .map_err(|e| e.message())
}

/// An iPhone opened with a trust record that was handed over
pub struct Trusted {
    prov: UsbmuxdProvider,
    record: PairingFile,
    pub lockdown: LockdownClient,
}

pub async fn open_trusted(udid: &str, record: &[u8]) -> Result<Trusted, String> {
    let open = async {
        let record = PairingFile::from_bytes(record)?;
        let devices = usb_devices().await?;
        let dev = devices.iter().find(|d| d.udid == udid).ok_or(Fail::Gone)?;
        let prov = dev.to_provider(service(), LABEL);
        lock(&TRUSTED).insert(udid.to_string(), record);
        let (lockdown, record, _) = open_session(&prov).await?;
        Ok(Trusted { prov, record, lockdown })
    };
    tokio::time::timeout(Duration::from_secs(15), open)
        .await
        .unwrap_or(Err(Fail::Slow))
        .map_err(|e| e.message())
}

impl Trusted {
    /// Makes sure this is the chosen phone. It is asked over the connection that is
    /// used afterwards, so other phones on the PC cannot be mixed up with it.
    pub async fn must_be(&mut self, ecid: u64, model: &str) -> Result<(), String> {
        let found = number(&mut self.lockdown, "UniqueChipID").await.map_err(|e| e.message())?;
        let kind = self.lockdown.get_value(Some("ProductType"), None).await;
        if found == ecid && kind.is_ok_and(|v| v.as_string() == Some(model)) {
            Ok(())
        } else {
            Err("A different iPhone is connected than the one chosen. Nothing was changed.".into())
        }
    }

    pub async fn service(&mut self, name: &str) -> Result<idevice::Idevice, String> {
        let open = async {
            let (port, ssl) = self.lockdown.start_service(name).await?;
            let mut conn = self.prov.connect(port).await?;
            if ssl {
                conn.start_session(&self.record, false).await?;
            }
            Ok::<_, Fail>(conn)
        };
        open.await.map_err(|e| match e {
            // Seen on an iPhone that was just erased
            Fail::Other(why) if why.contains("InvalidService") => {
                "This iPhone does not allow this yet. If it shows the Hello screen, finish its setup first. Otherwise restart it and try again.".into()
            }
            other => other.message(),
        })
    }
}

// ---------------------------------------------------------------- values

/// iPhones keep battery values at the top level or, newer ones, in BatteryData
fn num(b: &Dictionary, key: &str) -> Option<i64> {
    let as_int = |v: &Value| {
        // Negative currents can arrive as huge unsigned numbers
        v.as_signed_integer().or_else(|| v.as_unsigned_integer().map(|u| u as i64))
    };
    b.get(key)
        .and_then(as_int)
        .or_else(|| b.get("BatteryData")?.as_dictionary()?.get(key).and_then(as_int))
}

fn flag(b: &Dictionary, key: &str) -> bool {
    b.get(key).and_then(|v| v.as_boolean()).unwrap_or(false)
}

fn mah(b: &Dictionary, key: &str) -> Option<i64> {
    num(b, key).filter(|v| (500..=15_000).contains(v))
}

/// Charge level. Current iPhones count to 100; old ones report mAh of mAh.
fn level(b: &Dictionary) -> Option<i64> {
    let cur = num(b, "CurrentCapacity")?;
    let max = num(b, "MaxCapacity").filter(|m| *m > 0)?;
    Some(((cur as f64 / max as f64) * 100.0).round() as i64).filter(|l| (0..=100).contains(l))
}

/// "Maximum Capacity" as iOS Settings shows it. That is Apple's nominal
/// capacity, not the raw one, which reads a few percent higher: an iPhone 11
/// showing 78% reports 2398 nominal, 2485 raw and 3092 mAh design. Without the
/// nominal figure there is no result, rather than one that contradicts Settings.
fn health(b: &Dictionary) -> Option<i64> {
    let full = mah(b, "NominalChargeCapacity")? as f64;
    let design = mah(b, "DesignCapacity")? as f64;
    let pct = (full / design * 100.0).round() as i64;
    (1..=130).contains(&pct).then_some(pct.min(100))
}

fn volts(b: &Dictionary) -> Option<f64> {
    num(b, "Voltage").filter(|v| (2_000..6_000).contains(v)).map(|v| v as f64 / 1000.0)
}

fn current_ma(b: &Dictionary) -> Option<i64> {
    num(b, "Amperage").filter(|v| v.abs() < 15_000)
}

/// Hundredths of a degree Celsius. iOS 27 no longer sends it.
fn celsius(b: &Dictionary) -> Option<f64> {
    let c = num(b, "Temperature")? as f64 / 100.0;
    (c != 0.0 && (-30.0..=95.0).contains(&c)).then_some((c * 10.0).round() / 10.0)
}

fn status(b: &Dictionary) -> &'static str {
    if flag(b, "FullyCharged") {
        "Full"
    } else if flag(b, "IsCharging") {
        "Charging"
    } else if flag(b, "ExternalConnected") {
        "Not Charging"
    } else {
        "Discharging"
    }
}

fn power_source(b: &Dictionary) -> &'static str {
    if flag(b, "ExternalConnected") {
        "USB"
    } else {
        "Battery"
    }
}

fn charge_mah(b: &Dictionary) -> Option<i64> {
    num(b, "AppleRawCurrentCapacity").filter(|v| (1..=15_000).contains(v))
}

fn telemetry(info: &Dictionary, disk: &Dictionary, b: &Dictionary) -> Telemetry {
    let text = |k: &str| {
        info.get(k)
            .and_then(|v| v.as_string())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    };
    let product = text("ProductType").unwrap_or_default();
    let name = marketing_name(&product);
    let bytes = |k: &str| disk.get(k).and_then(|v| v.as_unsigned_integer()).map(|v| v as f64 / 1e9);
    let total = bytes("TotalDiskCapacity").filter(|t| *t > 0.0);
    let free = bytes("TotalDataAvailable");
    let round1 = |v: f64| (v * 10.0).round() / 10.0;
    let used = total.zip(free).map(|(t, f)| (t - f).max(0.0));

    Telemetry {
        device_brand: BRAND.to_string(),
        scan_mode: "iPhone USB".to_string(),
        data_source: "iPhone USB".to_string(),
        // Sales code, as under Settings > General > About: MWL82VC/A
        model_number: text("ModelNumber").map(|m| m + &text("RegionInfo").unwrap_or_default()),
        screen_model: Some(name.clone()),
        marketing_name: Some(name),
        color: text("DeviceEnclosureColor").and_then(|c| crate::models::iphone_color(&product, &c)).map(String::from),
        device_codename: (!product.is_empty()).then_some(product),
        firmware_version: text("BuildVersion"),
        meid_or_serial: text("SerialNumber"),
        android_version: text("ProductVersion"),
        battery_asoc: health(b),
        battery_cycles: num(b, "CycleCount").filter(|c| (0..20_000).contains(c)).map(|c| c as f64),
        battery_capacity_mah: mah(b, "NominalChargeCapacity"),
        battery_design_mah: mah(b, "DesignCapacity"),
        battery_charge_counter_mah: charge_mah(b),
        battery_current_level: level(b),
        battery_voltage_v: volts(b),
        battery_current_ma: current_ma(b),
        battery_temp_c: celsius(b),
        battery_status: Some(status(b).to_string()),
        power_source: Some(power_source(b).to_string()),
        storage_summary: total.map(format_storage_tier),
        storage_used_gb: used.map(round1),
        storage_free_gb: free.map(round1),
        storage_used_pct: used.zip(total).map(|(u, t)| ((u / t * 100.0).round() as i64).clamp(0, 100)),
        ..Default::default()
    }
}

fn live_sample(b: &Dictionary) -> LiveSample {
    let (volts, ma, level, charge) = (volts(b), current_ma(b), level(b), charge_mah(b));
    let full = mah(b, "AppleRawMaxCapacity").or_else(|| mah(b, "NominalChargeCapacity"));
    let time = |mah: i64, ma: i64| {
        let mins = (mah as f64 / ma as f64 * 60.0).round() as i64;
        (mins > 0 && mins < 10_000).then(|| format!("Est. {} h {} m", mins / 60, mins % 60))
    };
    let eta = match (charge, full, ma) {
        _ if status(b) == "Full" || level == Some(100) => Some("Battery Full".to_string()),
        (Some(c), Some(f), Some(a)) if a > 50 && f > c => time(f - c, a).map(|t| t + " to full"),
        (Some(c), _, Some(a)) if a < -50 => time(c, -a).map(|t| t + " left"),
        _ => None,
    };
    LiveSample {
        level,
        voltage_v: volts,
        temp_c: celsius(b),
        status: status(b).to_string(),
        power_source: power_source(b).to_string(),
        charge_counter_mah: charge,
        current_ma: ma,
        power_w: volts.zip(ma).map(|(v, a)| (v * a as f64 / 10.0).round() / 100.0 + 0.0),
        eta_text: eta.unwrap_or_else(|| "-".to_string()),
        ..Default::default()
    }
}

/// iPhone 15 and later, also models newer than this list
fn has_usb_c(product_type: &str) -> bool {
    let Some((major, minor)) = product_type.strip_prefix("iPhone").and_then(|v| v.split_once(',')) else {
        return false;
    };
    match major.parse::<u32>() {
        Ok(15) => matches!(minor, "4" | "5"), // 15,2 and 15,3 are the iPhone 14 Pro models
        Ok(m) => m >= 16,
        Err(_) => false,
    }
}

/// Restarts Apple's Windows service, which sometimes stops seeing iPhones. Windows
/// asks for permission first. Nothing on a phone is changed.
#[cfg(windows)]
pub fn restart_service() -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let done = std::process::Command::new(format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", include_str!("../windows/restart-apple-service.ps1")])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Windows PowerShell could not be started. ({e})"))?;
    service_result(done.code())
}

#[cfg(not(windows))]
pub fn restart_service() -> Result<String, String> {
    service_result(Some(3))
}

/// The exit codes of restart-apple-service.ps1
fn service_result(code: Option<i32>) -> Result<String, String> {
    match code {
        Some(0) => Ok("Apple's service is running again. If the iPhone does not show up, unplug it and plug it back in.".into()),
        Some(3) => Err("Apple's software is not installed on this PC. Install Apple Devices from the Microsoft Store, or iTunes, and open it once.".into()),
        Some(5) => Err("Nothing was restarted, because Windows did not get permission. Press the button again and choose Yes.".into()),
        _ => Err("Apple's service did not start again. Restart the PC, or install Apple Devices or iTunes again.".into()),
    }
}

/// Unknown (newer) models keep Apple's code, for example "iPhone99,1".
pub fn marketing_name(product_type: &str) -> String {
    let name = match product_type {
        "iPhone6,1" | "iPhone6,2" => "iPhone 5s",
        "iPhone7,2" => "iPhone 6",
        "iPhone7,1" => "iPhone 6 Plus",
        "iPhone8,1" => "iPhone 6s",
        "iPhone8,2" => "iPhone 6s Plus",
        "iPhone8,4" => "iPhone SE (1st gen)",
        "iPhone9,1" | "iPhone9,3" => "iPhone 7",
        "iPhone9,2" | "iPhone9,4" => "iPhone 7 Plus",
        "iPhone10,1" | "iPhone10,4" => "iPhone 8",
        "iPhone10,2" | "iPhone10,5" => "iPhone 8 Plus",
        "iPhone10,3" | "iPhone10,6" => "iPhone X",
        "iPhone11,2" => "iPhone XS",
        "iPhone11,4" | "iPhone11,6" => "iPhone XS Max",
        "iPhone11,8" => "iPhone XR",
        "iPhone12,1" => "iPhone 11",
        "iPhone12,3" => "iPhone 11 Pro",
        "iPhone12,5" => "iPhone 11 Pro Max",
        "iPhone12,8" => "iPhone SE (2nd gen)",
        "iPhone13,1" => "iPhone 12 mini",
        "iPhone13,2" => "iPhone 12",
        "iPhone13,3" => "iPhone 12 Pro",
        "iPhone13,4" => "iPhone 12 Pro Max",
        "iPhone14,4" => "iPhone 13 mini",
        "iPhone14,5" => "iPhone 13",
        "iPhone14,2" => "iPhone 13 Pro",
        "iPhone14,3" => "iPhone 13 Pro Max",
        "iPhone14,6" => "iPhone SE (3rd gen)",
        "iPhone14,7" => "iPhone 14",
        "iPhone14,8" => "iPhone 14 Plus",
        "iPhone15,2" => "iPhone 14 Pro",
        "iPhone15,3" => "iPhone 14 Pro Max",
        "iPhone15,4" => "iPhone 15",
        "iPhone15,5" => "iPhone 15 Plus",
        "iPhone16,1" => "iPhone 15 Pro",
        "iPhone16,2" => "iPhone 15 Pro Max",
        "iPhone17,1" => "iPhone 16 Pro",
        "iPhone17,2" => "iPhone 16 Pro Max",
        "iPhone17,3" => "iPhone 16",
        "iPhone17,4" => "iPhone 16 Plus",
        "iPhone17,5" => "iPhone 16e",
        "iPhone18,1" => "iPhone 17 Pro",
        "iPhone18,2" => "iPhone 17 Pro Max",
        "iPhone18,3" => "iPhone 17",
        "iPhone18,4" => "iPhone Air",
        "iPhone18,5" => "iPhone 17e",
        "iPhone19,2" => "iPhone 18 Pro",
        "iPhone19,3" | "iPhone19,7" => "iPhone 18 Pro Max",
        "iPhone19,4" => "iPhone Duo",
        "" => "iPhone",
        other => other,
    };
    name.to_string()
}

// ---------------------------------------------------------------- Windows

/// True for the USB IDs Apple gives iPhones in normal use (not iPads,
/// keyboards or recovery mode).
fn is_iphone_usb_id(id: &str) -> bool {
    let id = id.to_ascii_uppercase();
    let Some(pid) = id.strip_prefix("USB\\VID_05AC&PID_").and_then(|r| r.get(..4)) else {
        return false;
    };
    matches!(u16::from_str_radix(pid, 16), Ok(0x1290 | 0x1292 | 0x1294 | 0x1297 | 0x129C | 0x12A0 | 0x12A8))
}

/// Windows lists a plugged-in iPhone even when no Apple software is installed.
#[cfg(windows)]
fn iphone_on_usb() -> bool {
    #[link(name = "cfgmgr32")]
    extern "system" {
        fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> u32;
        fn CM_Get_Device_ID_ListW(filter: *const u16, buf: *mut u16, len: u32, flags: u32) -> u32;
    }
    const ENUMERATOR_PRESENT: u32 = 0x1 | 0x100;
    let filter: Vec<u16> = "USB\0".encode_utf16().collect();
    let mut len = 0u32;
    // SAFETY: the filter ends in a zero, and the second call gets a buffer of
    // exactly the length passed with it.
    let buf = unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut len, filter.as_ptr(), ENUMERATOR_PRESENT) != 0 || len == 0 {
            return false;
        }
        let mut buf = vec![0u16; len as usize];
        if CM_Get_Device_ID_ListW(filter.as_ptr(), buf.as_mut_ptr(), len, ENUMERATOR_PRESENT) != 0 {
            return false;
        }
        buf
    };
    buf.split(|c| *c == 0).any(|id| is_iphone_usb_id(&String::from_utf16_lossy(id)))
}

#[cfg(not(windows))]
fn iphone_on_usb() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict(pairs: &[(&str, Value)]) -> Dictionary {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    /// Values read from a real iPhone 11 on iOS 27.3 showing 78% in Settings
    fn iphone11() -> Dictionary {
        let data = dict(&[
            ("AppleRawCurrentCapacity", 2201.into()),
            ("AppleRawMaxCapacity", 2485.into()),
            ("NominalChargeCapacity", 2398.into()),
            ("DesignCapacity", 3092.into()),
        ]);
        dict(&[
            ("BatteryData", Value::Dictionary(data)),
            ("CurrentCapacity", 93.into()),
            ("MaxCapacity", 100.into()),
            ("CycleCount", 393.into()),
            ("Voltage", 4155.into()),
            ("Amperage", (-34).into()),
            ("IsCharging", false.into()),
            ("FullyCharged", false.into()),
            ("ExternalConnected", true.into()),
        ])
    }

    #[test]
    fn iphone_11_matches_its_settings_screen() {
        let info = dict(&[
            ("ProductType", "iPhone12,1".into()),
            ("ProductVersion", "27.3".into()),
            ("BuildVersion", "24C65".into()),
            ("ModelNumber", "MWL82".into()),
            ("RegionInfo", "VC/A".into()),
            ("SerialNumber", "TESTSERIAL11".into()),
        ]);
        let disk = dict(&[
            ("TotalDiskCapacity", 64_000_000_000u64.into()),
            ("TotalDataAvailable", 45_530_136_576u64.into()),
        ]);
        let t = telemetry(&info, &disk, &iphone11());
        assert_eq!(t.battery_asoc, Some(78)); // raw capacity would give 80
        assert_eq!((t.battery_capacity_mah, t.battery_design_mah), (Some(2398), Some(3092)));
        assert_eq!(t.battery_cycles, Some(393.0));
        assert_eq!(t.battery_current_level, Some(93));
        assert_eq!(t.battery_voltage_v, Some(4.155));
        assert_eq!(t.battery_status.as_deref(), Some("Not Charging"));
        assert_eq!(t.battery_temp_c, None); // iOS 27 does not send it
        assert_eq!(t.marketing_name.as_deref(), Some("iPhone 11"));
        assert_eq!(t.model_number.as_deref(), Some("MWL82VC/A"));
        assert_eq!(t.storage_summary.as_deref(), Some("64 GB"));
        assert_eq!((t.storage_used_gb, t.storage_used_pct), (Some(18.5), Some(29)));

        // What ends up in the TXT report and on the customer's PDF
        let txt = crate::parser::format_diagnostic_report("Default", "iPhone 11", &t);
        assert!(txt.contains("78% (REPLACE)") && txt.contains("iPhone USB"), "{txt}");
        let scan = crate::report::SavedScan {
            label: "Default".into(),
            phone_name: "iPhone 11".into(),
            parsed: t,
            scanned_at: chrono::Local::now(),
            dir: ".".into(),
        };
        let pdf = serde_json::to_string(&crate::report::build_customer_report(&scan, None, "")).unwrap();
        assert!(pdf.contains("iPhone 11") && pdf.contains("2,398 of 3,092 mAh when new"), "{pdf}");
        assert!(!pdf.contains("TESTSERIAL11"));
    }

    #[test]
    fn live_reading() {
        let mut b = iphone11();
        let s = live_sample(&b);
        assert_eq!((s.level, s.current_ma, s.power_w), (Some(93), Some(-34), Some(-0.14)));
        assert_eq!((s.temp_c, s.cpu_pct, s.eta_text.as_str()), (None, None, "-"));

        b.insert("IsCharging".into(), true.into());
        b.insert("Amperage".into(), 1000.into());
        let s = live_sample(&b);
        assert_eq!(s.status, "Charging");
        assert_eq!(s.power_w, Some(4.16));
        assert_eq!(s.eta_text, "Est. 0 h 17 m to full"); // 284 mAh at 1000 mA
    }

    #[test]
    fn missing_values_stay_missing() {
        let t = telemetry(&Dictionary::new(), &Dictionary::new(), &Dictionary::new());
        assert_eq!((t.battery_asoc, t.battery_cycles, t.battery_current_level), (None, None, None));
        assert_eq!((t.battery_voltage_v, t.battery_current_ma, t.battery_temp_c), (None, None, None));
        assert_eq!((t.storage_used_gb, t.storage_summary.clone()), (None, None));
        // Raw capacity alone would disagree with Settings, so it gives no result
        let raw = dict(&[("AppleRawMaxCapacity", 2485.into()), ("DesignCapacity", 3092.into())]);
        assert_eq!(health(&raw), None);
        assert_eq!(health(&dict(&[("NominalChargeCapacity", 2398.into()), ("DesignCapacity", 0.into())])), None);
        // A new battery above its design capacity is 100%
        assert_eq!(health(&dict(&[("NominalChargeCapacity", 3200.into()), ("DesignCapacity", 3092.into())])), Some(100));
    }

    #[test]
    fn older_number_formats() {
        // mAh instead of percent, and a negative current sent as unsigned
        let b = dict(&[
            ("CurrentCapacity", 900.into()),
            ("MaxCapacity", 1800.into()),
            ("Amperage", Value::from(u64::MAX - 299)),
            ("Temperature", 2950.into()),
        ]);
        assert_eq!(level(&b), Some(50));
        assert_eq!(current_ma(&b), Some(-300));
        assert_eq!(celsius(&b), Some(29.5));
    }

    fn phone(udid: &str, link: Link) -> Phone {
        Phone {
            udid: udid.into(),
            device_id: 1,
            product_type: "iPhone12,1".into(),
            serial: String::new(),
            link,
        }
    }

    #[test]
    fn phone_list() {
        let mut reg = Registry::default();
        reg.set(phone("A", Link::Trust));
        reg.set(phone("B", Link::Ready));
        reg.set(phone("PAD", Link::NotAPhone));
        let v = reg.version;
        reg.set(phone("B", Link::Ready));
        assert_eq!(reg.version, v); // nothing changed
        let devs = reg.devices();
        let got: Vec<_> = devs.iter().map(|d| (d.serial.as_str(), d.name.as_str(), d.authorized)).collect();
        assert_eq!(got, [("B", "iPhone 11", true), ("A", "iPhone 11 #2", false)]);

        // An answer to the Trust prompt of an earlier plug-in is ignored
        reg.set_link("A", 99, Link::Denied);
        assert_eq!(reg.version, v);
        reg.set_link("A", 1, Link::Denied);
        assert!(reg.version > v);
        reg.retain(|p| p.udid != "A");
        assert_eq!(reg.devices().len(), 1);
    }

    #[test]
    fn every_waiting_state_tells_the_user_what_to_do() {
        for l in [Link::Trust, Link::Locked, Link::Denied, Link::Failed, Link::NoService, Link::NotListed, Link::UsbC] {
            let (short, full) = l.hint();
            assert!(!short.is_empty() && short.len() < 40 && full.ends_with('.'), "{l:?}");
        }
        assert!(Fail::Gone.message().contains("cable"));
        assert_eq!(Fail::from(IdeviceError::UserDeniedPairing), Fail::Denied);
        assert_eq!(Fail::from(IdeviceError::InvalidHostID), Fail::Untrusted);
    }

    #[test]
    fn only_iphones_count_as_an_unreadable_iphone() {
        assert!(is_iphone_usb_id("USB\\VID_05AC&PID_12A8\\TEST"));
        assert!(!is_iphone_usb_id("USB\\VID_05AC&PID_12AB\\TEST")); // iPad
        assert!(!is_iphone_usb_id("USB\\VID_05AC&PID_0250\\TEST")); // keyboard
        assert!(!is_iphone_usb_id("USB\\VID_04E8&PID_6860\\TEST")); // Samsung
        assert!(!is_iphone_usb_id("USB\\VID_05AC&PID_"));
    }

    #[test]
    fn usb_c_models() {
        for t in ["iPhone7,2", "iPhone10,4", "iPhone12,1", "iPhone14,8", "iPhone15,2", "iPhone15,3", "iPad13,1", ""] {
            assert!(!has_usb_c(t), "{t}");
        }
        for t in ["iPhone15,4", "iPhone15,5", "iPhone16,1", "iPhone17,5", "iPhone18,3", "iPhone99,1"] {
            assert!(has_usb_c(t), "{t}");
        }
    }

    #[test]
    fn host_ids_are_unique_uuids() {
        let (a, b) = (new_host_id(), new_host_id());
        assert_ne!(a, b);
        assert_eq!(a.split('-').map(str::len).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
    }
}
