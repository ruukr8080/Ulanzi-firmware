use super::{discovery, serve, Key};
use socket2::{Domain, Socket, Type};
use std::{
    io,
    net::{IpAddr, Ipv4Addr, Shutdown, SocketAddrV4, TcpListener},
    num::NonZeroU32,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

pub fn select(addresses: &[Ipv4Addr]) -> Option<Ipv4Addr> {
    match addresses {
        [ip] if ip.is_private() => Some(*ip),
        _ => None,
    }
}

pub fn candidate(interface: &str, i: &if_addrs::Interface) -> Option<Ipv4Addr> {
    match i.ip() {
        IpAddr::V4(ip) if i.name == interface && i.is_oper_up() && ip.is_private() => Some(ip),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Endpoint {
    pub addr: SocketAddrV4,
    pub index: NonZeroU32,
}

fn snapshot(interface: &str, entries: &[if_addrs::Interface]) -> Option<Endpoint> {
    let (ips, indices): (Vec<_>, Vec<_>) = entries
        .iter()
        .filter_map(|i| candidate(interface, i).map(|ip| (ip, i.index)))
        .unzip();
    let ip = select(&ips)?;
    Some(Endpoint {
        addr: SocketAddrV4::new(ip, 39170),
        index: NonZeroU32::new(indices.first().copied().flatten()?)?,
    })
}

pub fn current(interface: &str) -> Option<Endpoint> {
    snapshot(interface, &if_addrs::get_if_addrs().ok()?)
}

fn reconcile<T: Eq + Copy, L, A>(
    active: &mut Option<(T, L, Option<A>)>,
    next: Option<T>,
    bind: impl FnOnce(T) -> io::Result<L>,
    publish: impl FnOnce(T) -> io::Result<A>,
) -> io::Result<()> {
    if active.as_ref().map(|a| a.0) != next {
        *active = None;
        if let Some(addr) = next {
            *active = Some((addr, bind(addr)?, None));
        }
    }
    if let Some((addr, _, ad @ None)) = active {
        *ad = Some(publish(*addr)?);
    }
    Ok(())
}

struct Receiver {
    socket: Socket,
    valid: Arc<AtomicBool>,
}

impl Drop for Receiver {
    fn drop(&mut self) {
        self.valid.store(false, Ordering::Release);
        // Wake the Linux accept loop even if no more clients connect.
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

fn bind(interface: &str, endpoint: Endpoint, key: Key, live: bool) -> io::Result<Receiver> {
    let addr = endpoint.addr;
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None)?;
    socket.bind_device_by_index_v4(Some(endpoint.index))?;
    socket.set_reuse_address(true)?;
    socket.bind(&addr.into())?;
    socket.listen(32)?;
    let listener: TcpListener = socket.try_clone()?.into();
    let interface = interface.to_owned();
    let valid = Arc::new(AtomicBool::new(true));
    let receiver = Receiver {
        socket,
        valid: valid.clone(),
    };
    thread::Builder::new().spawn(move || {
        let fresh = || current(&interface) == Some(endpoint) && valid.load(Ordering::Acquire);
        for stream in listener.incoming() {
            if !fresh() {
                break;
            }
            match stream {
                Ok(socket) => {
                    let _ = serve(socket, &key, live, fresh);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        valid.store(false, Ordering::Release);
    })?;
    println!("{}-lan {addr}", if live { "run" } else { "check" });
    Ok(receiver)
}

pub fn run(interface: &str, key: Key, live: bool) -> ! {
    let mut active: Option<(_, Receiver, _)> = None;
    loop {
        if active
            .as_ref()
            .is_some_and(|(_, r, _)| !r.valid.load(Ordering::Acquire))
        {
            active = None;
        }
        let addr = current(interface);
        if let Err(e) = reconcile(
            &mut active,
            addr,
            |a| bind(interface, a, key, live),
            |a| {
                let ad = discovery::publish(interface, a.addr)?;
                if ad.index != a.index {
                    return Err(io::ErrorKind::AddrNotAvailable.into());
                }
                Ok(ad)
            },
        ) {
            let stage = if active.is_none() {
                "bind"
            } else {
                "advertise"
            };
            eprintln!("LAN {stage}: {e}");
        }
        thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn interface_entry() -> if_addrs::Interface {
        use if_addrs::{IfAddr, IfOperStatus, Ifv4Addr, Interface};
        let ip = Ipv4Addr::new(10, 0, 0, 1);
        Interface {
            name: "lan0".into(),
            addr: IfAddr::V4(Ifv4Addr {
                ip,
                netmask: Ipv4Addr::new(255, 255, 255, 0),
                prefixlen: 24,
                broadcast: None,
            }),
            index: Some(1),
            oper_status: IfOperStatus::Up,
            is_p2p: false,
        }
    }

    #[test]
    fn same_ip_on_recreated_interface_rebinds_and_republishes() {
        let events = RefCell::new(Vec::new());
        let mut active = None;
        let mut entry = interface_entry();
        for (index, label) in [(1, 'A'), (1, 'A'), (2, 'B')] {
            entry.index = Some(index);
            let next = snapshot("lan0", std::slice::from_ref(&entry)).unwrap();
            reconcile(
                &mut active,
                Some(next),
                |_| {
                    events.borrow_mut().push(format!("bind {label}"));
                    Ok(())
                },
                |_| {
                    events.borrow_mut().push(format!("publish {label}"));
                    Ok(Ad(&events, label))
                },
            )
            .unwrap();
        }
        assert_eq!(
            *events.borrow(),
            ["bind A", "publish A", "withdraw A", "bind B", "publish B"]
        );
        entry.index = None;
        assert!(snapshot("lan0", &[entry]).is_none());
    }

    #[test]
    fn selection_and_advertising_require_exact_operational_interface() {
        use if_addrs::IfOperStatus;
        let mut entry = interface_entry();
        assert_eq!(candidate("lan0", &entry), Some(Ipv4Addr::new(10, 0, 0, 1)));
        assert_eq!(candidate("lan1", &entry), None);
        entry.oper_status = IfOperStatus::Down;
        assert_eq!(candidate("lan0", &entry), None);
    }

    #[test]
    fn one_private_address_only() {
        let old = Ipv4Addr::new(10, 0, 0, 1);
        let new = Ipv4Addr::new(192, 168, 0, 2);
        assert_eq!(select(&[]), None);
        assert_eq!(select(&[old, new]), None);
        assert_eq!(select(&[old]), Some(old));
        assert_eq!(select(&[Ipv4Addr::LOCALHOST]), None);
        assert_eq!(select(&[Ipv4Addr::new(8, 8, 8, 8)]), None);
    }

    struct Ad<'a>(&'a RefCell<Vec<String>>, char);
    impl Drop for Ad<'_> {
        fn drop(&mut self) {
            self.0.borrow_mut().push(format!("withdraw {}", self.1));
        }
    }

    #[test]
    fn rebind_order() {
        let events = RefCell::new(Vec::new());
        let mut active = None;
        for addr in ['A', 'A', 'B'] {
            reconcile(
                &mut active,
                Some(addr),
                |a| {
                    events.borrow_mut().push(format!("bind {a}"));
                    Ok(())
                },
                |a| {
                    events.borrow_mut().push(format!("publish {a}"));
                    Ok(Ad(&events, a))
                },
            )
            .unwrap();
        }
        let events = events.borrow().clone();
        assert_eq!(
            events,
            ["bind A", "publish A", "withdraw A", "bind B", "publish B"]
        );
    }

    #[test]
    fn failed_bind_clears_previous_service() {
        let mut active = Some(('A', (), Some(())));
        assert!(reconcile(
            &mut active,
            Some('B'),
            |_| Err(io::ErrorKind::AddrInUse.into()),
            |_| panic!("published")
        )
        .is_err());
        assert!(active.is_none());
    }

    #[test]
    fn failed_advertising_preserves_listener_until_address_loss() {
        let mut active = None;
        assert!(reconcile(
            &mut active,
            Some('A'),
            |_| Ok(1),
            |_| Err::<(), _>(io::ErrorKind::Unsupported.into())
        )
        .is_err());
        assert_eq!(active, Some(('A', 1, None)));
        reconcile(&mut active, None, |_| unreachable!(), |_| unreachable!()).unwrap();
        assert!(active.is_none());
    }
}
