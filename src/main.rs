mod discovery;
mod lan;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::{
    env, fs,
    io::{self, Read, Write},
    net::{SocketAddrV4, TcpListener, TcpStream},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    process::Command,
    time::{Duration, Instant},
};

type Key = [u8; 32];

fn random() -> Key {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("OS random");
    bytes
}

fn mac(key: &Key, nonce: &Key, role: u8, value: u8) -> Hmac<Sha256> {
    let mut h = Hmac::<Sha256>::new_from_slice(key).unwrap();
    h.update(b"ND1");
    h.update(nonce);
    h.update(&[role, value]);
    h
}

fn command(id: u8) -> Option<(&'static str, &'static [&'static str])> {
    Some(match id {
        1 => ("neuzot-drawer", &["ipc", "volume", "up"]),
        2 => ("neuzot-drawer", &["ipc", "volume", "down"]),
        3 => ("neuzot-drawer", &["ipc", "volume", "mute"]),
        4 => ("neuzot-d100h", &["previous"]),
        5 => ("neuzot-d100h", &["play-pause"]),
        6 => ("neuzot-d100h", &["next"]),
        _ => return None,
    })
}

fn serve(
    mut socket: TcpStream,
    key: &Key,
    live: bool,
    fresh: impl FnOnce() -> bool,
) -> io::Result<()> {
    let start = Instant::now();
    let limit = Duration::from_secs(2);
    socket.set_read_timeout(Some(limit))?;
    socket.set_write_timeout(Some(limit))?;
    let nonce = random();
    let mut hello = [0; 64];
    hello[..32].copy_from_slice(&nonce);
    hello[32..].copy_from_slice(&mac(key, &nonce, 0, 0).finalize().into_bytes());
    socket.write_all(&hello)?;
    let mut frame = [0; 33];
    let mut rest = &mut frame[..];
    while !rest.is_empty() {
        let n = socket.read(rest)?;
        if n == 0 || start.elapsed() > limit {
            return Ok(());
        }
        rest = &mut rest[n..];
    }
    let id = frame[0];
    if mac(key, &nonce, 1, id).verify_slice(&frame[1..]).is_err() {
        return Ok(());
    }
    let Some((program, args)) = command(id) else {
        return Ok(());
    };
    if !fresh() {
        return Ok(());
    }
    let status = if !live {
        println!("dry-run {program} {}", args.join(" "));
        2
    } else if Command::new("timeout")
        .args(["-k", "1", "2", program])
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
    {
        1
    } else {
        0
    };
    if live && env::var_os("NEUZOT_DIAL_DIAGNOSTICS").is_some() {
        eprintln!("action={id} result={status}");
    }
    socket.write_all(&[status])?;
    socket.write_all(&mac(key, &nonce, 2, status).finalize().into_bytes())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let (addr, path, live) =
        match args.as_slice() {
            [op, path] if op == "init" => {
                let mut file = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(path)?;
                writeln!(file, "{}", hex::encode(random()))?;
                return Ok(());
            }
            [op, addr, path] if op == "check" || op == "run" => {
                (Some(addr.parse::<SocketAddrV4>()?), path, op == "run")
            }
            [op, interface, path]
                if (op == "check-lan" || op == "run-lan") && !interface.is_empty() =>
            {
                (None, path, op == "run-lan")
            }
            _ => return Err(
                "init KEYFILE | check|run IPv4:PORT KEYFILE | check-lan|run-lan INTERFACE KEYFILE"
                    .into(),
            ),
        };
    if addr.is_some_and(|a| !a.ip().is_private() && !a.ip().is_loopback()) {
        return Err("use a private or loopback IPv4 address".into());
    }
    let file = fs::File::open(path)?;
    if file.metadata()?.permissions().mode() & 0o077 != 0 {
        return Err("key file must be private".into());
    }
    let mut s = String::new();
    file.take(66).read_to_string(&mut s)?;
    let mut key = [0; 32];
    hex::decode_to_slice(s.trim_end(), &mut key)?;
    let Some(addr) = addr else {
        lan::run(&args[1], key, live)
    };
    let server = TcpListener::bind(addr)?;
    println!("{} {}", args[0], server.local_addr()?);
    for stream in server.incoming() {
        let _ = serve(stream?, &key, live, || true);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authenticated_frame_from_stale_listener_is_discarded() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let key = random();
        let server = std::thread::spawn(move || {
            serve(listener.accept().unwrap().0, &key, false, || false).unwrap()
        });
        let mut hello = [0; 64];
        client.read_exact(&mut hello).unwrap();
        let nonce = hello[..32].try_into().unwrap();
        let tag = mac(&key, &nonce, 1, 1).finalize().into_bytes();
        client.write_all(&[1]).unwrap();
        client.write_all(&tag).unwrap();
        assert_eq!(client.read(&mut [0; 33]).unwrap(), 0);
        server.join().unwrap();
    }

    #[test]
    fn only_six_actions() {
        for id in 0..=255 {
            assert_eq!(command(id).is_some(), (1..=6).contains(&id))
        }
    }
    #[test]
    fn rejects_changed_frames() {
        let tag = mac(&[1; 32], &[2; 32], 1, 3).finalize().into_bytes();
        for (key, nonce, role, id) in [(0, 2, 1, 3), (1, 0, 1, 3), (1, 2, 2, 3), (1, 2, 1, 4)] {
            assert!(mac(&[key; 32], &[nonce; 32], role, id)
                .verify_slice(&tag)
                .is_err());
        }
    }
}
