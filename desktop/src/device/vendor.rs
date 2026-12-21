//! D100H session protocol. Only the transient keep-alive is sent.
//! Protocol reference: https://github.com/ftl/hamdial/blob/master/doc/protocol.md
//! Held rotation and the seven physical positions were measured on the D100H.
mod transport;
use super::Event;
use crate::model::Input;
use anyhow::{ensure, Result};
use std::path::Path;
use transport::Transport;

const KEEP_ALIVE: [u8; 65] = {
    let prefix = [
        0xfb, 0x24, 0x56, 0x9e, 0xf2, 0x28, 0xe1, 0x45, 0xa1, 0x38, 0x90, 0xc4, 0x99, 0xa3, 0x60,
        0xaa, 0xad,
    ];
    let mut report = [0; 65];
    report.split_at_mut(prefix.len()).0.copy_from_slice(&prefix);
    report
};

#[derive(Default)]
struct Link {
    next_send: u64,
    first_send: Option<u64>,
    last_ack: Option<u64>,
}

impl Link {
    fn due(&self, now: u64) -> Result<bool> {
        if let Some(since) = self.last_ack.or(self.first_send) {
            ensure!(
                now.saturating_sub(since) < 3_060,
                "D100H 전용 모드 응답이 없습니다"
            );
        }
        Ok(now >= self.next_send)
    }

    fn sent(&mut self, now: u64) {
        self.first_send.get_or_insert(now);
        self.next_send = now + 1_020;
    }

    fn receive(&mut self, now: u64, packet: &[u8; 65]) -> Option<Input> {
        // Never retain or log the unused bytes after the 16-byte header.
        if packet[0] != 0xfb || packet[9..17] != KEEP_ALIVE[9..17] {
            return None;
        }
        let code = u64::from_be_bytes(packet[1..9].try_into().unwrap());
        if code == 0x21f45eb71c3587ab && self.first_send.is_some() {
            self.last_ack = Some(now);
            return None;
        }
        self.last_ack?;
        match code {
            0x3edd5f9e876af42c => Some(Input::Turn(1)),
            0xb06be536dbe92e9d => Some(Input::Turn(-1)),
            // The firmware sends a distinct report per detent and no tap.
            0x719b15f1c58517fe => Some(Input::HeldTurn(1)),
            0x014b14c8d0069800 => Some(Input::HeldTurn(-1)),
            _ => BUTTONS.iter().find_map(|&(key, down, up)| {
                if code == down {
                    Some(Input::Down(key.into()))
                } else if code == up {
                    Some(Input::Up(key.into()))
                } else {
                    None
                }
            }),
        }
    }
}

// Workbench physical positions, independent of the standalone HID keymap.
const BUTTONS: [(&str, u64, u64); 8] = [
    ("tap", 0x838cc9ca145c72ed, 0x85138e54a3497900),
    ("b1", 0x3d2e482ac73d9006, 0x446e3a0ed925a0a2),
    ("b2", 0x2e426bb625bb36dd, 0x250846c7e37615f9),
    ("b3", 0x8e8f5e16ec67281e, 0x028db3660224d0c7),
    ("b4", 0x22d73cfa751ffbc7, 0x96f6b51a60f4ff67),
    ("b5", 0x983ae16d833a42a4, 0xabc5377eda49be8b),
    ("b6", 0xe6ae57c883933971, 0xdc24a2910177965f),
    ("b7", 0xff79b4421864a3f1, 0x73d198d9c446dfb2),
];

pub(super) struct Vendor {
    port: Transport,
    link: Link,
}

impl Vendor {
    pub(super) fn open(id: &str, keyboard: &Path) -> Result<Option<Self>> {
        Ok(Transport::open(id, keyboard)?.map(|port| Self {
            port,
            link: Link::default(),
        }))
    }

    pub(super) fn ready(&self) -> bool {
        self.link.last_ack.is_some()
    }

    pub(super) fn poll(&mut self, now: u64) -> Result<Vec<(u64, Event)>> {
        if self.link.due(now)? {
            self.port.send(&KEEP_ALIVE)?;
            self.link.sent(now);
        }
        let mut out = Vec::new();
        let mut budget = 63;
        while let Some(report) = self.port.recv(&mut budget)? {
            if let Some(input) = self.link.receive(now, &report) {
                out.push((now, Event::Mapped(input)));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
