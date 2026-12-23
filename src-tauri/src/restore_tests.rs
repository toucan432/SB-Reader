//! Restore tests with a stand-in phone. No real phone is ever contacted.

use super::*;
use idevice::restore::recovery::{ControlSetup, RecoveryFuture};
use std::collections::VecDeque;
use std::io::Read;
use std::net::{TcpListener, TcpStream};

const ECID: u64 = 0x0011_2233_4455_AABB;

fn phone() -> Target {
    Target {
        mode: Mode::Normal,
        model: "iPhone10,4".into(),
        ecid: ECID,
        chip: 0x8015,
        board: 0x0A,
        serial: Some("TESTSERIAL12".into()),
        imei: Some("000000000000000".into()),
        udid: Some("test".into()),
        ios: Some("16.7.16".into()),
        battery: Some(80),
        find_my: Some(false),
    }
}

const ID: &str = "001122334455AABB";

#[test]
fn an_erase_needs_the_phone_on_screen_and_a_yes() {
    assert_eq!(phone().serial_end().as_deref(), Some("AL12"));
    assert!(allowed(&phone(), ID, Choice::Erase, true).is_ok());
    assert!(allowed(&phone(), ID, Choice::Erase, false).is_err());
    assert!(allowed(&phone(), ID, Choice::Update, false).is_ok());
    for choice in [Choice::Erase, Choice::Update] {
        assert!(allowed(&phone(), "001122334455AABC", choice, true).is_err());
    }
    // In DFU mode only the chip number is known
    let dfu = Target { mode: Mode::Dfu, serial: None, find_my: None, battery: None, ..phone() };
    assert_eq!(dfu.serial_end(), None);
    assert!(allowed(&dfu, ID, Choice::Erase, true).is_ok());
}

#[test]
fn unsafe_phones_are_refused() {
    let no = |t: Target, c| allowed(&t, ID, c, true).is_err();
    assert!(no(Target { battery: Some(29), ..phone() }, Choice::Erase));
    assert!(no(Target { battery: None, ..phone() }, Choice::Update));
    assert!(no(Target { find_my: Some(true), ..phone() }, Choice::Erase));
    assert!(no(Target { mode: Mode::Recovery, ..phone() }, Choice::Update));
    assert!(no(Target { model: "iPhone15,4".into(), chip: 0x8120, board: 0x08, ..phone() }, Choice::Erase));
    assert!(no(Target { model: "iPhone12,1".into(), ..phone() }, Choice::Erase));
    assert!(!no(Target { find_my: Some(true), ..phone() }, Choice::Update));
}

#[test]
fn an_iphone_6s_works_with_either_of_its_chips() {
    let six = |chip| Target { model: "iPhone8,1".into(), chip, board: 0x04, ..phone() };
    for chip in [0x8000, 0x8003] {
        assert!(allowed(&six(chip), ID, Choice::Erase, true).is_ok());
        assert_eq!(model_of(chip, 0x04), Some("iPhone8,1"));
        assert_eq!(model_of(chip, 0x06), Some("iPhone8,2"));
    }
    // The first iPhone SE has the same chips on another board, and is not taken for a 6s
    assert!(allowed(&Target { model: "iPhone8,4".into(), board: 0x02, ..six(0x8003) }, ID, Choice::Erase, true).is_ok());
    assert!(allowed(&Target { board: 0x02, ..six(0x8003) }, ID, Choice::Erase, true).is_err());

    // Both chips are in one iOS file, and each phone gets the part for its own
    let made_for = |chip: &str| {
        let mut id = build_identity(Choice::Erase, "Customer Erase Install (IPSW)").into_dictionary().unwrap();
        id.insert("ApChipID".into(), chip.into());
        id.insert("ApBoardID".into(), "0x04".into());
        id
    };
    let file = manifest(vec![made_for("0x8000").into(), made_for("0x8003").into()]);
    for (chip, name) in [(0x8000, "0x8000"), (0x8003, "0x8003")] {
        let job = Job { chip, board: 0x04, ..job(&format!("six-{name}"), Choice::Erase) };
        let part = identity(&file, &job).unwrap();
        assert_eq!(part.get("ApChipID").and_then(|v| v.as_string()), Some(name));
        std::fs::remove_file(&job.file).unwrap();
    }
}

#[test]
fn only_the_picked_phones_are_flashed_and_all_or_none() {
    let second = Target { ecid: ECID + 1, udid: Some("other".into()), ..phone() };
    let third = Target { ecid: ECID + 2, find_my: Some(true), ..phone() };
    let found = [phone(), second.clone(), third.clone()];
    let try_with = |ids: &[&Target], choice, yes| {
        let ids: Vec<String> = ids.iter().map(|t| t.id()).collect();
        pick(&found, &ids, choice, yes)
    };
    assert_eq!(try_with(&[&second], Choice::Erase, true).unwrap(), [second.clone()]);
    assert_eq!(try_with(&[&second], Choice::Update, false).unwrap(), [second.clone()]);
    assert_eq!(try_with(&[&second, &phone()], Choice::Erase, true).unwrap(), [second.clone(), phone()]);
    assert!(try_with(&[&second, &phone()], Choice::Erase, false).is_err());
    // One phone at a time with its data
    assert!(try_with(&[&second, &phone()], Choice::Update, true).is_err());
    // One that may not be erased stops both
    assert!(try_with(&[&phone(), &third], Choice::Erase, true).unwrap_err().contains("Find My"));
    // and with more phones the message says which one it is
    let why = try_with(&[&phone(), &third], Choice::Erase, true).unwrap_err();
    assert!(why.contains("ending in AL12: "), "{why}");
    assert!(!try_with(&[&third], Choice::Erase, true).unwrap_err().contains("ending in"));
    assert!(try_with(&[], Choice::Erase, true).is_err());
    assert!(try_with(&[&second, &second], Choice::Erase, true).is_err());
    let many: Vec<Target> = (0..=MAX_PHONES as u64).map(|n| Target { ecid: ECID + 20 + n, ..phone() }).collect();
    let ids: Vec<String> = many.iter().map(Target::id).collect();
    assert_eq!(pick(&many, &ids[1..], Choice::Erase, true).unwrap(), many[1..]);
    assert!(pick(&many, &ids, Choice::Erase, true).unwrap_err().contains("at a time"));
    let gone = Target { ecid: ECID + 9, ..phone() };
    assert!(try_with(&[&phone(), &gone], Choice::Erase, true).unwrap_err().contains("not connected"));
    // The same number twice cannot be told apart
    assert!(pick(&[phone(), phone()], &[phone().id()], Choice::Erase, true).is_err());
}

#[test]
fn phones_that_look_the_same_are_not_guessed_at() {
    let dfu = |n| Target { mode: Mode::Dfu, ecid: ECID + n, serial: None, udid: None, battery: None, find_my: None, ..phone() };
    let (a, b) = (dfu(30), dfu(31));
    let erase = |found: &[Target], ids: &[String]| pick(found, ids, Choice::Erase, true);
    assert!(erase(&[a.clone(), b.clone()], &[a.id()]).unwrap_err().contains("look the same"));
    // Both, or the only one, cannot be mixed up
    assert!(erase(&[a.clone(), b.clone()], &[a.id(), b.id()]).is_ok());
    assert!(erase(&[a.clone(), phone()], &[a.id()]).is_ok());
}

#[test]
fn keep_data_never_guesses_and_never_starts_with_an_erase() {
    assert_eq!(needs_passcode(Ok(true.into())), Ok(true));
    assert_eq!(needs_passcode(Ok(false.into())), Ok(false));
    assert_eq!(needs_passcode(Err(IdeviceError::UnknownErrorType("MissingValue".into()))), Ok(false));
    assert!(needs_passcode(Err(IdeviceError::NoEstablishedConnection)).is_err());
    assert!(needs_passcode(Ok("yes".into())).is_err());
    let advice = Stage::Installing.next(Choice::Update);
    assert!(advice.find("Exit recovery").unwrap() < advice.find("Erase everything").unwrap());
}

#[test]
fn a_download_shows_its_speed_and_the_time_left() {
    let (start, mut pace) = (Instant::now(), Pace::default());
    let at = |s| start + Duration::from_secs(s);
    assert_eq!(pace.speed(at(0), 0), None);
    assert_eq!(pace.speed(at(4), 40_000_000), Some(10_000_000));
    // Only the last seconds count
    assert_eq!(pace.speed(at(20), 40_000_000), Some(0));
    assert_eq!(download_detail(3_000_000_000, 9_000_000_000, Some(20_000_000)), "3.00 of 9.00 GB, 20.0 MB/s, about 5 minutes left");
    assert!(download_detail(0, 9_000_000_000, Some(1_000_000)).ends_with("about 2 h 30 min left"));
    assert_eq!(download_detail(1, 9_000_000_000, Some(0)), "0.00 of 9.00 GB");
}

#[test]
fn stop_always_wins_before_the_erase() {
    // Pressed while the file was still being checked
    stop_download();
    assert!(last_chance_to_stop(|| ()).unwrap_err().contains("stopped"));
    // Pressed just as the button was going away
    STOP_DOWNLOAD.store(false, Ordering::SeqCst);
    let late = || {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(400));
            stop_download();
        });
    };
    assert!(last_chance_to_stop(late).unwrap_err().contains("stopped"));
    // Not pressed
    STOP_DOWNLOAD.store(false, Ordering::SeqCst);
    assert!(last_chance_to_stop(|| ()).is_ok());
}

#[test]
fn every_iphone_from_the_6_can_be_erased_but_new_ones_keep_no_data_yet() {
    for (chip, board, model) in MODELS {
        assert_ne!(apple::marketing_name(model), *model, "{model} has no name");
        let t = Target { model: model.to_string(), chip: *chip, board: *board, ..phone() };
        assert_eq!(t.problem(Choice::Erase), None, "{model}");
        assert_eq!(t.problem(Choice::Update).is_some(), erase_only(model), "{model}");
    }
    for model in ["iPhone7,1", "iPhone7,2", "iPhone8,4", "iPhone9,1", "iPhone9,2", "iPhone9,3", "iPhone9,4", "iPhone15,2", "iPhone15,3"] {
        assert!(MODELS.iter().any(|m| m.2 == model) && erase_only(model), "{model}");
    }
    let mut kinds: Vec<_> = MODELS.iter().map(|m| (m.0, m.1)).collect();
    kinds.sort();
    kinds.dedup();
    assert_eq!(kinds.len(), MODELS.len());
    assert_eq!(phone().payload()["tried"], TRIED.contains(&phone().model.as_str()));
}

#[test]
fn a_silent_phone_does_not_hold_up_the_others() {
    let silent = within(Duration::from_millis(50), std::future::pending::<Result<(), String>>(), same);
    let done = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(silent);
    assert!(done.unwrap_err().contains("stopped answering"));
}

#[test]
fn one_phone_is_never_restored_twice_at_the_same_time() {
    let folder = std::env::temp_dir().join(format!("sbr-hold-{}", std::process::id()));
    let first = hold(&folder, ECID).unwrap();
    assert!(hold(&folder, ECID).is_none());
    let second = hold(&folder, ECID + 1).unwrap();
    drop(first);
    // Still busy until the last one is done
    assert!(locked(&folder.join("restore.lock")));
    drop(second);
    assert!(!locked(&folder.join("restore.lock")));
    std::fs::remove_dir_all(folder).unwrap();
}

// ---------------------------------------------------------------- a small iOS file

fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    assert!(body.len() < 128);
    [&[tag, body.len() as u8], body].concat()
}

fn part(name: &str) -> Vec<u8> {
    let inner = [tlv(0x16, b"IM4P"), tlv(0x16, b"test"), tlv(0x16, b"1"), tlv(0x04, name.as_bytes())].concat();
    tlv(0x30, &inner)
}

const PARTS: &[&str] = &[
    "iBSS", "iBEC", "RestoreLogo", "RestoreRamDisk", "RestoreDeviceTree", "RestoreSEP", "RestoreKernelCache", "StaticTrustCache",
];

fn build_identity(choice: Choice, variant: &str) -> plist::Value {
    let mut parts = Dictionary::new();
    for name in PARTS.iter().chain(&["OS"]) {
        let mut info = Dictionary::new();
        info.insert("Path".into(), format!("parts/{name}").into());
        if *name == "StaticTrustCache" {
            info.insert("IsLoadedByiBoot".into(), true.into());
        }
        let mut entry = Dictionary::new();
        entry.insert("Info".into(), info.into());
        parts.insert(name.to_string(), entry.into());
    }
    let mut info = Dictionary::new();
    info.insert("RestoreBehavior".into(), choice.behavior().into());
    info.insert("Variant".into(), variant.into());
    let mut id = Dictionary::new();
    id.insert("ApChipID".into(), "0x8015".into());
    id.insert("ApBoardID".into(), "0x0A".into());
    id.insert("Info".into(), info.into());
    id.insert("Manifest".into(), parts.into());
    id.into()
}

fn manifest(identities: Vec<plist::Value>) -> Dictionary {
    let mut m = Dictionary::new();
    m.insert("ProductBuildVersion".into(), "20H392".into());
    m.insert("BuildIdentities".into(), identities.into());
    m
}

fn both() -> Dictionary {
    manifest(vec![
        build_identity(Choice::Erase, "Research Customer Erase Install (IPSW)"),
        build_identity(Choice::Erase, "Customer Erase Install (IPSW)"),
        build_identity(Choice::Update, "Customer Upgrade Install (IPSW)"),
    ])
}

fn job(name: &str, choice: Choice) -> Job {
    use sha2::Digest;
    let path = std::env::temp_dir().join(format!("sbr-restore-{}-{name}.ipsw", std::process::id()));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let packed = zip::write::SimpleFileOptions::default();
    let mut list = Vec::new();
    plist::Value::Dictionary(both()).to_writer_xml(&mut list).unwrap();
    zip.start_file("BuildManifest.plist", packed).unwrap();
    zip.write_all(&list).unwrap();
    for name in PARTS {
        zip.start_file(format!("parts/{name}"), packed).unwrap();
        zip.write_all(&part(name)).unwrap();
    }
    zip.start_file("parts/OS", packed.compression_method(zip::CompressionMethod::Stored)).unwrap();
    zip.write_all(&system()).unwrap();
    zip.finish().unwrap();
    let bytes = std::fs::read(&path).unwrap();
    Job {
        choice,
        release: Release {
            model: "iPhone10,4".into(),
            version: "16.7.16".into(),
            build: "20H392".into(),
            url: String::new(),
            size: bytes.len() as u64,
            sha1: None,
            sha256: Some(format!("{:x}", sha2::Sha256::digest(&bytes))),
        },
        file: path,
        model: "iPhone10,4".into(),
        ecid: ECID,
        chip: 0x8015,
        board: 0x0A,
        udid: None,
        trust: None,
    }
}

fn system() -> Vec<u8> {
    (0..300_000u32).map(|n| (n % 253) as u8).collect()
}

#[test]
fn an_update_never_turns_into_an_erase() {
    let (up, erase) = (job("choice-u", Choice::Update), job("choice-e", Choice::Erase));
    let variant = |id: Dictionary| {
        id.get("Info").unwrap().as_dictionary().unwrap().get("Variant").unwrap().as_string().unwrap().to_string()
    };
    assert_eq!(variant(identity(&both(), &up).unwrap()), "Customer Upgrade Install (IPSW)");
    assert_eq!(variant(identity(&both(), &erase).unwrap()), "Customer Erase Install (IPSW)");
    let erase_only = manifest(vec![build_identity(Choice::Erase, "Customer Erase Install (IPSW)")]);
    assert!(identity(&erase_only, &up).unwrap_err().contains("Nothing was changed"));
    // Another phone's file, or another version
    assert!(identity(&both(), &Job { board: 0x02, ..job("choice-b", Choice::Erase) }).is_err());
    let mut other = both();
    other.insert("ProductBuildVersion".into(), "20H1".into());
    assert!(identity(&other, &erase).is_err());
}

#[test]
fn the_system_is_read_in_place() {
    let job = job("image", Choice::Erase);
    let mut image = Image::find(&job.file, &identity(&both(), &job).unwrap()).unwrap();
    let all = system();
    tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
        assert_eq!(image.size().await.unwrap(), all.len() as u64);
        assert_eq!(image.read_at(1000, 5000).await.unwrap(), all[1000..6000]);
        assert_eq!(image.read_at(299_990, 5000).await.unwrap(), all[299_990..]);
        assert!(image.read_at(400_000, 10).await.unwrap().is_empty());
    });
}

// ---------------------------------------------------------------- the stand-in phone

type Log = Arc<Mutex<Vec<String>>>;

/// A phone in recovery mode that writes down everything it is told.
#[derive(Debug)]
struct FakeUsb {
    log: Log,
    product_id: u16,
    ecid: u64,
    nonce: u8,
    /// Upload that fails
    fail_at: Option<&'static str>,
    upload: Vec<u8>,
}

impl FakeUsb {
    fn finish_upload(&mut self) -> bool {
        if self.upload.is_empty() {
            return true;
        }
        let bytes = std::mem::take(&mut self.upload);
        let name = PARTS.iter().find(|p| bytes.windows(p.len()).any(|w| w == p.as_bytes())).unwrap_or(&"?");
        self.log.lock().unwrap().push(format!("upload {name}"));
        self.fail_at != Some(*name)
    }
}

impl RecoveryTransport for FakeUsb {
    fn control_out<'a>(&'a mut self, setup: ControlSetup, data: &'a [u8], _: u32) -> RecoveryFuture<'a, usize> {
        Box::pin(async move {
            // DFU sends files in control transfers, recovery mode does not
            if setup.request_type == 0x21 && !data.is_empty() {
                self.upload.extend_from_slice(data);
                return Ok(data.len());
            }
            if !self.finish_upload() {
                return Err(IdeviceError::NoEstablishedConnection);
            }
            if setup.request_type == 0x40 {
                let text = String::from_utf8_lossy(data).trim_end_matches('\0').to_string();
                if !text.starts_with("getenv") {
                    self.log.lock().unwrap().push(text);
                }
            }
            Ok(data.len())
        })
    }

    fn control_in<'a>(&'a mut self, setup: ControlSetup, _: u16, _: u32) -> RecoveryFuture<'a, Vec<u8>> {
        Box::pin(async move {
            Ok(match (setup.request_type, setup.request) {
                (0x80, 6) => {
                    let text = format!("NONC:{:02X} SNON:01", self.nonce);
                    let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
                    [&[units.len() as u8 + 2, 3][..], &units].concat()
                }
                (0xA1, 5) => vec![2],
                (0xA1, _) => vec![0, 0, 0, 0, 5, 0],
                _ => b"iBoot-test".to_vec(),
            })
        })
    }

    fn bulk_out<'a>(&'a mut self, _: u8, data: &'a [u8], _: u32) -> RecoveryFuture<'a, usize> {
        Box::pin(async move {
            self.upload.extend_from_slice(data);
            Ok(data.len())
        })
    }

    fn serial_number(&mut self) -> RecoveryFuture<'_, String> {
        let text = format!("CPID:8015 BDID:0A ECID:{:016X} IBFL:3D", self.ecid);
        Box::pin(async move { Ok(text) })
    }

    fn product_id(&self) -> u16 {
        self.product_id
    }
    fn set_configuration(&mut self, _: u8) -> RecoveryFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn claim_interface(&mut self, _: u8, _: u8) -> RecoveryFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn reset(&mut self) -> RecoveryFuture<'_, ()> {
        self.finish_upload();
        self.log.lock().unwrap().push("reset".into());
        Box::pin(async { Ok(()) })
    }
}

struct Fake {
    log: Log,
    /// Mode of the phone at each connection; empty means it is gone
    modes: Mutex<VecDeque<u16>>,
    ecid: u64,
    fail_at: Option<&'static str>,
    refuse: bool,
    mux: UsbmuxdAddr,
    turn: PathBuf,
}

impl Fake {
    fn new(modes: &[u16], mux: u16) -> Self {
        Fake {
            log: Log::default(),
            modes: Mutex::new(modes.iter().copied().collect()),
            ecid: ECID,
            fail_at: None,
            refuse: false,
            mux: UsbmuxdAddr::TcpSocket(([127, 0, 0, 1], mux).into()),
            turn: turn_path(),
        }
    }

    fn told(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

impl Reach for Fake {
    fn usb<'a>(
        &'a self,
        _: u64,
        _: Duration,
    ) -> Pin<Box<dyn Future<Output = Result<Box<dyn RecoveryTransport>, IdeviceError>> + Send + 'a>> {
        Box::pin(async move {
            let mut modes = self.modes.lock().unwrap();
            let product_id = modes.pop_front().ok_or(IdeviceError::DeviceNotFound)?;
            Ok(Box::new(FakeUsb {
                log: self.log.clone(),
                product_id,
                ecid: self.ecid,
                nonce: modes.len() as u8,
                fail_at: self.fail_at,
                upload: Vec::new(),
            }) as Box<dyn RecoveryTransport>)
        })
    }

    fn ticket<'a>(&'a self, ask: &'a TicketFor<'a>) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, String>> + Send + 'a>> {
        Box::pin(async move {
            if self.refuse {
                return Err("Apple no longer allows this iOS version on this iPhone.".into());
            }
            self.log.lock().unwrap().push(format!("ticket {:?}", ask.ap_nonce.as_deref().unwrap_or_default()));
            Ok(vec![0x30, 0])
        })
    }

    fn mux(&self) -> UsbmuxdAddr {
        self.mux.clone()
    }

    fn turn_file(&self) -> Result<PathBuf, String> {
        Ok(self.turn.clone())
    }

    fn pause(&self) -> Duration {
        Duration::from_millis(10)
    }
}

/// A new one each time, so tests do not wait for each other
fn turn_path() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("sbr-turn-{}-{n}.lock", std::process::id()))
}

fn run(job: &Job, reach: &Fake) -> (Result<(), String>, Stage, Vec<Value>) {
    let (mut stage, mut turn, seen) = (Stage::Untouched, None, Mutex::new(Vec::new()));
    let say = |v: Value| seen.lock().unwrap().push(v);
    let result = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
        .block_on(restore(job, reach, &mut stage, &mut turn, &say));
    // Kept only while the phone may still have to be started normally again
    assert_eq!(turn.is_some(), stage == Stage::Recovery);
    drop(turn);
    let _ = std::fs::remove_file(&job.file);
    let _ = std::fs::remove_file(&reach.turn);
    (result, stage, seen.into_inner().unwrap())
}

// ---------------------------------------------------------------- Apple's service and the installer

fn read_mux(s: &mut TcpStream) -> Option<(u32, Dictionary)> {
    let mut head = [0u8; 16];
    s.read_exact(&mut head).ok()?;
    let word = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap());
    let mut body = vec![0u8; word(0) as usize - 16];
    s.read_exact(&mut body).ok()?;
    Some((word(12), plist::from_bytes(&body).ok()?))
}

fn write_mux(s: &mut TcpStream, tag: u32, value: Dictionary) {
    let mut body = Vec::new();
    plist::Value::Dictionary(value).to_writer_xml(&mut body).unwrap();
    for word in [body.len() as u32 + 16, 1, 8, tag] {
        s.write_all(&word.to_le_bytes()).unwrap();
    }
    s.write_all(&body).unwrap();
}

fn read_msg(s: &mut TcpStream) -> Option<Dictionary> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len).ok()?;
    let mut body = vec![0u8; u32::from_be_bytes(len) as usize];
    s.read_exact(&mut body).ok()?;
    plist::from_bytes(&body).ok()
}

fn write_msg(s: &mut TcpStream, value: Dictionary) {
    let mut body = Vec::new();
    plist::Value::Dictionary(value).to_writer_xml(&mut body).unwrap();
    s.write_all(&(body.len() as u32).to_be_bytes()).unwrap();
    s.write_all(&body).unwrap();
}

fn dict<const N: usize>(items: [(&str, plist::Value); N]) -> Dictionary {
    items.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// Stands in for Apple's service. Phone 3 is there from the start, busy with its own
/// restore. After the first look, two more phones in the installer appear. Only
/// the second one is the right one. `ending` is what it reports after "installing".
fn installer(ending: Option<Dictionary>) -> (u16, Log) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let log = Log::default();
    let told = log.clone();
    let looks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let (ending, told, looks) = (ending.clone(), told.clone(), looks.clone());
            std::thread::spawn(move || serve(s, ending, told, &looks));
        }
    });
    (port, log)
}

fn serve(mut s: TcpStream, ending: Option<Dictionary>, told: Log, looks: &std::sync::atomic::AtomicUsize) {
    let device = loop {
        let Some((tag, ask)) = read_mux(&mut s) else { return };
        if ask.get("MessageType").and_then(|v| v.as_string()) == Some("ListDevices") {
            let entry = |id: u64| {
                let props = dict([
                    ("ConnectionType", "USB".into()),
                    ("DeviceID", id.into()),
                    ("SerialNumber", format!("phone{id}").into()),
                ]);
                plist::Value::Dictionary(dict([("DeviceID", id.into()), ("Properties", props.into())]))
            };
            let first = looks.fetch_add(1, Ordering::SeqCst) == 0;
            let list = if first { vec![entry(3)] } else { vec![entry(3), entry(1), entry(2)] };
            write_mux(&mut s, tag, dict([("DeviceList", list.into())]));
            continue;
        }
        let id = ask.get("DeviceID").and_then(|v| v.as_unsigned_integer()).unwrap();
        if id == 3 {
            told.lock().unwrap().push("disturbed 3".into());
        }
        let port = ask.get("PortNumber").and_then(|v| v.as_unsigned_integer()).unwrap() as u16;
        let open = port.to_be() == 62078;
        write_mux(&mut s, tag, dict([("Number", if open { 0u64 } else { 3 }.into())]));
        if open {
            break id;
        }
        return;
    };
    while let Some(ask) = read_msg(&mut s) {
        match ask.get("Request").and_then(|v| v.as_string()) {
            Some("QueryType") => write_msg(
                &mut s,
                dict([("Type", "com.apple.mobile.restored".into()), ("RestoreProtocolVersion", 15u64.into())]),
            ),
            Some("QueryValue") => {
                let ecid = if device == 2 { ECID } else { ECID + 1 };
                let info = dict([("UniqueChipID", ecid.into())]);
                write_msg(&mut s, dict([("HardwareInfo", info.into())]));
            }
            Some("StartRestore") => {
                told.lock().unwrap().push(format!("install on {device}"));
                let progress = dict([
                    ("MsgType", "ProgressMsg".into()),
                    ("Operation", 11u64.into()),
                    ("Progress", 40u64.into()),
                ]);
                write_msg(&mut s, progress);
                // A real phone takes its time between two messages
                std::thread::sleep(Duration::from_millis(200));
                match ending.clone() {
                    Some(end) => write_msg(&mut s, end),
                    None => return, // cable pulled
                }
            }
            _ => write_msg(&mut s, Dictionary::new()),
        }
    }
}

fn good_ending() -> Option<Dictionary> {
    Some(dict([("MsgType", "StatusMsg".into()), ("Status", 0u64.into())]))
}

#[test]
fn a_whole_restore_reaches_only_the_chosen_phone() {
    let (port, installs) = installer(good_ending());
    let reach = Fake::new(&[0x1281, 0x1281], port);
    let (result, stage, seen) = run(&job("whole", Choice::Erase), &reach);
    assert_eq!(result, Ok(()));
    assert_eq!(stage, Stage::Installing);
    assert_eq!(*installs.lock().unwrap(), ["install on 2"]);
    let wanted = [
        "ticket [1]",
        "upload iBEC",
        "go",
        "ticket [0]",
        "setenv auto-boot false",
        "saveenv",
        "upload RestoreLogo",
        "setpicture 4",
        "bgcolor 0 0 0",
        "upload StaticTrustCache",
        "firmware",
        "upload RestoreRamDisk",
        "ramdisk",
        "upload RestoreDeviceTree",
        "devicetree",
        "upload RestoreSEP",
        "rsepfirmware",
        "upload RestoreKernelCache",
        &format!("setenvnp boot-args {BOOT_ARGS}"),
        "bootx",
    ];
    assert_eq!(reach.told(), wanted);
    assert!(seen.iter().any(|v| v["text"] == "Installing iOS" && v["percent"] == 40));
}

#[test]
fn a_second_phone_waits_for_its_turn_before_it_is_touched() {
    let (port, _) = installer(good_ending());
    let reach = Fake::new(&[0x1281, 0x1281], port);
    let other = std::fs::File::create(&reach.turn).unwrap();
    other.try_lock().unwrap();
    let log = reach.log.clone();
    let restoring = std::thread::spawn(move || run(&job("turn", Choice::Erase), &reach));
    std::thread::sleep(Duration::from_millis(1500));
    assert!(log.lock().unwrap().is_empty());
    drop(other);
    let (result, stage, seen) = restoring.join().unwrap();
    assert_eq!((result, stage), (Ok(()), Stage::Installing));
    assert!(seen.iter().any(|v| v["text"].as_str().is_some_and(|t| t.starts_with("Waiting for another"))));
}

#[test]
fn a_restore_from_dfu_starts_the_phone_first_and_asks_apple_again() {
    let (port, _) = installer(good_ending());
    let reach = Fake::new(&[0x1227, 0x1281, 0x1281], port);
    let (result, ..) = run(&job("dfu", Choice::Erase), &reach);
    assert_eq!(result, Ok(()));
    let told = reach.told();
    assert_eq!(told[..5], ["ticket [2]", "upload iBSS", "reset", "ticket [1]", "upload iBEC"]);
}

#[test]
fn a_damaged_file_or_a_refusal_never_reaches_the_phone() {
    let reach = Fake::new(&[0x1281], 1);
    let bad = job("damaged", Choice::Erase);
    let mut bytes = std::fs::read(&bad.file).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&bad.file, bytes).unwrap();
    let (result, stage, _) = run(&bad, &reach);
    assert!(result.unwrap_err().contains("checksum"));
    assert_eq!((stage, reach.told().len()), (Stage::Untouched, 0));

    let reach = Fake { refuse: true, ..Fake::new(&[0x1281], 1) };
    let (result, stage, _) = run(&job("refused", Choice::Erase), &reach);
    assert!(result.unwrap_err().contains("no longer allows"));
    assert_eq!((stage, reach.told().len()), (Stage::Recovery, 0));
}

#[test]
fn a_different_phone_in_recovery_gets_nothing() {
    let reach = Fake { ecid: ECID + 1, ..Fake::new(&[0x1281], 1) };
    let (result, stage, _) = run(&job("other", Choice::Erase), &reach);
    assert!(result.unwrap_err().contains("not the chosen iPhone"));
    assert_eq!((stage, reach.told().len()), (Stage::Recovery, 0));
}

#[test]
fn trouble_before_installing_leaves_the_phone_able_to_start() {
    let reach = Fake { fail_at: Some("RestoreRamDisk"), ..Fake::new(&[0x1281, 0x1281, 0x1281], 1) };
    let (result, stage, _) = run(&job("early", Choice::Erase), &reach);
    assert!(result.is_err());
    assert_eq!(stage, Stage::Recovery);
    assert!(!reach.told().iter().any(|t| t == "bootx"));
    // What the worker does next
    let before = reach.told().len();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(leave_recovery(&reach, ECID, Duration::from_secs(10)))
        .unwrap();
    assert_eq!(reach.told()[before..], ["setenv auto-boot true", "saveenv", "reboot"]);

    // The phone never comes back
    let reach = Fake::new(&[0x1281], 1);
    let (result, stage, _) = run(&job("gone", Choice::Erase), &reach);
    assert!(result.unwrap_err().contains("did not come back"));
    assert_eq!(stage, Stage::Recovery);
}

#[test]
fn trouble_while_installing_says_another_restore_is_needed() {
    // Pulled cable, and an error from the phone itself
    let failed = dict([("MsgType", "StatusMsg".into()), ("Status", 1u64.into()), ("AMRError", 14u64.into())]);
    for (name, ending) in [("cable", None), ("error", Some(failed))] {
        let (port, _) = installer(ending);
        let (result, stage, _) = run(&job(name, Choice::Erase), &Fake::new(&[0x1281, 0x1281], port));
        assert!(result.is_err(), "{name}");
        assert_eq!(stage, Stage::Installing);
        assert!(stage.next(Choice::Erase).contains("another restore"));
    }
}

#[test]
fn a_running_restore_is_noticed_from_outside() {
    let path = std::env::temp_dir().join(format!("sbr-lock-{}", std::process::id()));
    assert!(!locked(&path));
    let file = std::fs::File::create(&path).unwrap();
    assert!(!locked(&path));
    file.try_lock().unwrap();
    assert!(locked(&path));
    drop(file);
    assert!(!locked(&path));
    std::fs::remove_file(path).unwrap();
}
