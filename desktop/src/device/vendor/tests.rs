use super::*;
use Input::{Down, HeldTurn, Turn, Up};

fn packet(code: u64) -> [u8; 65] {
    let mut p = [0x5a; 65]; // trailing payload must be ignored
    p[0] = 0xfb;
    p[1..9].copy_from_slice(&code.to_be_bytes());
    p[9..17].copy_from_slice(&[0x38, 0x90, 0xc4, 0x99, 0xa3, 0x60, 0xaa, 0xad]);
    p
}

fn ready() -> Link {
    let mut link = Link::default();
    link.sent(0);
    assert_eq!(link.receive(20, &packet(0x21f45eb71c3587ab)), None);
    link
}

#[test]
fn only_keepalive_can_be_sent_and_missing_responses_expire_the_session() {
    assert_eq!(&KEEP_ALIVE[..17], &packet(0x24569ef228e145a1)[..17]);
    assert_eq!(KEEP_ALIVE[17..], [0; 48]);
    let mut link = Link::default();
    assert!(link.due(0).unwrap());
    link.sent(0);
    assert!(!link.due(1019).unwrap());
    assert!(link.due(1020).unwrap());
    link.sent(1020);
    assert!(link.due(3100).is_err());
    let mut link = ready();
    link.receive(2050, &packet(0x21f45eb71c3587ab));
    assert!(link.due(3100).is_ok());
    assert!(link.due(5200).is_err());
}

#[test]
fn reject_unacknowledged_malformed_and_unrecognized_reports() {
    let cw = packet(0x3edd5f9e876af42c);
    assert_eq!(Link::default().receive(0, &cw), None);
    let mut link = ready();
    for byte in [0, 1, 9, 16] {
        let mut bad = cw;
        bad[byte] ^= 1;
        assert_eq!(link.receive(50, &bad), None);
    }
    assert_eq!(link.receive(70, &packet(0xe66dcb46acbe19b7)), None);
    assert_eq!(link.receive(90, &cw), Some(Turn(1)));
}

#[test]
fn observed_dial_sequence_never_synthesizes_a_click_around_a_held_turn() {
    let mut link = ready();
    for (code, expected) in [
        (0x3edd5f9e876af42c, Turn(1)),
        (0xb06be536dbe92e9d, Turn(-1)),
        (0x838cc9ca145c72ed, Down("tap".into())),
        (0x85138e54a3497900, Up("tap".into())),
        (0x719b15f1c58517fe, HeldTurn(1)),
        (0x014b14c8d0069800, HeldTurn(-1)),
    ] {
        assert_eq!(link.receive(50, &packet(code)), Some(expected));
    }
}

#[test]
fn seven_keys_follow_workbench_positions_instead_of_vendor_numbering() {
    let mut link = ready();
    for (i, (down, up)) in [
        (0x3d2e482ac73d9006, 0x446e3a0ed925a0a2),
        (0x2e426bb625bb36dd, 0x250846c7e37615f9),
        (0x8e8f5e16ec67281e, 0x028db3660224d0c7),
        (0x22d73cfa751ffbc7, 0x96f6b51a60f4ff67),
        (0x983ae16d833a42a4, 0xabc5377eda49be8b),
        (0xe6ae57c883933971, 0xdc24a2910177965f),
        (0xff79b4421864a3f1, 0x73d198d9c446dfb2),
    ]
    .into_iter()
    .enumerate()
    {
        let key = format!("b{}", i + 1);
        assert_eq!(link.receive(50, &packet(down)), Some(Down(key.clone())));
        assert_eq!(link.receive(60, &packet(up)), Some(Up(key)));
    }
}
