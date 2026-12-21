//! Narrow Linux hidraw transport for a user-authorized Bluetooth D100H.
use super::KEEP_ALIVE;
use anyhow::{bail, ensure, Context, Result};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

pub(super) struct Transport(File);

// Walk up from the selected evdev endpoint, never probe unrelated HID devices.
// The udev link is an opt-in marker, not a path to open for output.
fn candidate(sys: &Path, dev: &Path, keyboard: &Path) -> Result<Option<PathBuf>> {
    let markers = dev.join("neuzot-dial");
    if !markers.try_exists()? {
        return Ok(None);
    }
    let event = keyboard.file_name().context("D100H 키보드 경로 오류")?;
    let input = sys.join(event).join("device").canonicalize()?;
    let hid = input.ancestors().nth(2).context("D100H HID 경로 오류")?;
    let entries = match fs::read_dir(hid.join("hidraw")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let mut selected = None;
    for entry in entries {
        let name = entry?.file_name();
        if name
            .to_str()
            .and_then(|s| s.strip_prefix("hidraw"))
            .and_then(|s| s.parse::<u32>().ok())
            .is_some()
            && markers.join(&name).is_symlink()
        {
            ensure!(selected.is_none(), "D100H 전용 포트가 여러 개입니다");
            selected = Some(dev.join(name));
        }
    }
    Ok(selected)
}

// Exact D100H vendor collection: usage page FFFD, report FB, 64 bytes each
// of input and output. Fail closed on unverified report layouts.
const VENDOR_COLLECTION: &[u8] = &[
    0x06, 0xfd, 0xff, 0x09, 0x01, 0xa1, 0x01, 0x85, 0xfb, 0x09, 0x02, 0x15, 0x00, 0x26, 0xff, 0x00,
    0x75, 0x08, 0x95, 0x40, 0x81, 0x02, 0x09, 0x03, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95,
    0x40, 0x91, 0x02, 0xc0,
];

fn matches_endpoint(
    id: &str,
    info: (u32, u16, u16),
    name: &[u8],
    uniq: &[u8],
    desc: &[u8],
) -> bool {
    matches!(info, (5, 0, 0) | (5, 0xfff1, 0x82))
        && name == b"Ulanzi Dial"
        && !id.is_empty()
        && uniq.eq_ignore_ascii_case(id.as_bytes())
        && desc.ends_with(VENDOR_COLLECTION)
}

// linux/hidraw.h. Only HIDIOCGRDESC requires an initialized input field.
fn query<const N: usize>(file: &File, number: u32, mut buf: [u8; N]) -> io::Result<[u8; N]> {
    let request = libc::_IOR::<[u8; N]>(b'H'.into(), number);
    // SAFETY: All requests below use their exact ABI size. The buffer is
    // initialized, writable for N bytes and alive throughout this ioctl.
    if unsafe { libc::ioctl(file.as_raw_fd(), request, buf.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(buf)
}

fn verify(file: &File, id: &str) -> Result<()> {
    let [a, b, c, d, e, f, g, h] = query(file, 3, [0; 8])?;
    let info = (
        u32::from_ne_bytes([a, b, c, d]),
        u16::from_ne_bytes([e, f]),
        u16::from_ne_bytes([g, h]),
    );
    let name = query(file, 4, [0; 128])?;
    let uniq = query(file, 8, [0; 128])?;
    let size = query(file, 1, [0; 4])?;
    let len = u32::from_ne_bytes(size) as usize;
    ensure!((1..4096).contains(&len), "잘못된 HID 설명자 길이");
    let mut descriptor = [0; 4 + 4096];
    descriptor[..4].copy_from_slice(&size);
    let descriptor = query(file, 2, descriptor)?;
    let name = std::ffi::CStr::from_bytes_until_nul(&name)?.to_bytes();
    let uniq = std::ffi::CStr::from_bytes_until_nul(&uniq)?.to_bytes();
    ensure!(
        matches_endpoint(id, info, name, uniq, &descriptor[4..4 + len]),
        "선택한 D100H와 다른 장치 또는 지원하지 않는 HID 형식입니다"
    );
    Ok(())
}

impl Transport {
    pub(super) fn open(id: &str, keyboard: &Path) -> Result<Option<Self>> {
        let dev = Path::new("/dev");
        let Some(path) = candidate(Path::new("/sys/class/input"), dev, keyboard)? else {
            return Ok(None);
        };
        let marker = dev.join("neuzot-dial").join(path.file_name().unwrap());
        let target = marker.metadata()?;
        ensure!(
            target.file_type().is_char_device(),
            "잘못된 D100H 전용 포트 링크"
        );
        let file = File::options()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(&path)
            .context("D100H 전용 포트 연결과 접근 권한을 확인하세요")?;
        let meta = file.metadata()?;
        ensure!(
            meta.file_type().is_char_device() && meta.rdev() == target.rdev(),
            "D100H 전용 포트가 달라졌습니다"
        );
        verify(&file, id)?;
        Ok(Some(Self(file)))
    }

    pub(super) fn send(&mut self, packet: &[u8; 65]) -> Result<()> {
        ensure!(packet == &KEEP_ALIVE, "허용되지 않은 D100H 명령");
        // Every write is one HID report. Never send a short write's tail.
        ensure!(
            self.0.write(packet)? == packet.len(),
            "D100H 연결 유지 신호 전송 실패"
        );
        Ok(())
    }

    pub(super) fn recv(&mut self, budget: &mut usize) -> Result<Option<[u8; 65]>> {
        let mut packet = [0; 66]; // detect oversized reports, too
        for _ in 0..64 {
            match self.0.read(&mut packet) {
                Ok(0) => bail!("D100H 전용 포트 연결이 끊어졌습니다"),
                Ok(len) => {
                    // A full hidraw ring can silently drop the next release.
                    ensure!(*budget > 1, "D100H 입력 대기열이 가득 찼습니다");
                    *budget -= 1;
                    if len != 65 || packet[0] != 0xfb {
                        continue;
                    }
                    // The unused trailer may contain unrelated device data.
                    let mut report = [0; 65];
                    report[..17].copy_from_slice(&packet[..17]);
                    return Ok(Some(report));
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::{
        fd::OwnedFd,
        unix::{
            fs::symlink,
            net::{UnixDatagram, UnixStream},
        },
    };

    #[test]
    fn only_a_marked_sibling_of_the_selected_keyboard_qualifies() -> Result<()> {
        let root = tempfile::tempdir()?;
        let sys = root.path().join("sys");
        let dev = root.path().join("dev");
        let keyboard = dev.join("input/event20");
        fs::create_dir_all(sys.join("event20"))?;
        fs::create_dir_all(sys.join("dial/input/input19"))?;
        fs::create_dir_all(sys.join("dial/hidraw/hidraw3"))?;
        symlink("../dial/input/input19", sys.join("event20/device"))?;
        fs::create_dir_all(dev.join("neuzot-dial"))?;
        symlink("../hidraw4", dev.join("neuzot-dial/hidraw4"))?;
        assert!(candidate(&sys, &dev, &keyboard)?.is_none());
        fs::write(dev.join("neuzot-dial/hidraw3"), b"")?;
        assert!(candidate(&sys, &dev, &keyboard)?.is_none());
        fs::remove_file(dev.join("neuzot-dial/hidraw3"))?;
        symlink("../hidraw3", dev.join("neuzot-dial/hidraw3"))?;
        assert_eq!(candidate(&sys, &dev, &keyboard)?, Some(dev.join("hidraw3")));
        fs::create_dir_all(sys.join("dial/hidraw/hidraw4"))?;
        assert!(candidate(&sys, &dev, &keyboard).is_err());
        Ok(())
    }

    #[test]
    fn reject_other_units_or_incompatible_report_layouts() {
        let descriptor = [
            0x06, 0xfd, 0xff, 0x09, 0x01, 0xa1, 0x01, 0x85, 0xfb, 0x09, 0x02, 0x15, 0x00, 0x26,
            0xff, 0x00, 0x75, 0x08, 0x95, 0x40, 0x81, 0x02, 0x09, 0x03, 0x15, 0x00, 0x26, 0xff,
            0x00, 0x75, 0x08, 0x95, 0x40, 0x91, 0x02, 0xc0,
        ];
        let name = b"Ulanzi Dial";
        let uniq = b"02:03:04:05:06:ba";
        let selected = "02:03:04:05:06:BA";
        let info = (5, 0, 0);
        let ok = |id: &str, hw, label: &[u8]| matches_endpoint(id, hw, label, uniq, &descriptor);
        assert!(ok(selected, info, name));
        assert!(ok(selected, (5, 0xfff1, 0x82), name));
        assert!(!ok(selected, (3, 0, 0), name));
        assert!(!ok(selected, (5, 0, 1), name));
        assert!(!ok(selected, info, b"Other"));
        assert!(!ok("02:03:04:05:06:bb", info, name));
        for i in [8, 19, 20, 32, 33] {
            let mut wrong = descriptor;
            wrong[i] ^= 1;
            assert!(!matches_endpoint(selected, info, name, uniq, &wrong));
        }
    }

    #[test]
    fn only_keep_alive_can_be_sent() -> Result<()> {
        let (local, peer) = UnixDatagram::pair()?;
        peer.set_nonblocking(true)?;
        let mut port = Transport(File::from(OwnedFd::from(local)));
        let mut wrong = KEEP_ALIVE;
        wrong[1] ^= 1;
        assert!(port.send(&wrong).is_err());
        port.send(&KEEP_ALIVE)?;
        let mut packet = [0; 65];
        assert_eq!(peer.recv(&mut packet)?, 65);
        assert_eq!(packet, KEEP_ALIVE);
        assert_eq!(
            peer.recv(&mut packet).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        Ok(())
    }

    #[test]
    fn reject_a_full_hidraw_backlog_even_if_it_includes_standard_packets() -> Result<()> {
        let (local, peer) = UnixDatagram::pair()?;
        local.set_nonblocking(true)?;
        let mut port = Transport(File::from(OwnedFd::from(local)));
        for _ in 0..62 {
            peer.send(&[2, 0xe9, 0])?;
        }
        peer.send(&[0xfb; 65])?;
        let mut budget = 63;
        assert!(port.recv(&mut budget).is_err());
        Ok(())
    }

    #[test]
    fn skip_standard_and_malformed_packets_and_detect_disconnect() -> Result<()> {
        let (local, peer) = UnixDatagram::pair()?;
        local.set_nonblocking(true)?;
        let mut port = Transport(File::from(OwnedFd::from(local)));
        peer.send(&[2, 0xe9, 0])?;
        peer.send(&[0xfc; 65])?;
        peer.send(&[0xfb; 66])?;
        peer.send(&[0xfb; 65])?;
        let mut expected = [0; 65];
        expected[..17].fill(0xfb);
        assert_eq!(port.recv(&mut 63usize)?, Some(expected));
        assert_eq!(port.recv(&mut 63usize)?, None);
        let (local, peer) = UnixStream::pair()?;
        drop(peer);
        assert!(Transport(File::from(OwnedFd::from(local)))
            .recv(&mut 63usize)
            .is_err());
        Ok(())
    }
}
