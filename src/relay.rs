//! Connection relay: a connect-time destination check for local mode (S5).
//!
//! **Why.** The origin policy (`crate::policy`) is enforced on requests the
//! browser's `Fetch` interception sees. WebSocket handshakes never reach it, so
//! in local mode a granted page could open a socket to any loopback port, such
//! as another service on the machine (docs/s5.md#remaining-limits). The host
//! boundary closes that with a firewall, but local mode has none. This relay
//! is the local-mode equivalent of the boundary's firewall, scoped to the
//! browser: every TCP connection the browser makes goes through it, and it
//! connects only to the exact (host, port) pairs of granted origins.
//!
//! **How.** The browser is started with `--proxy-server=socks5://RELAY` and
//! `--proxy-bypass-list=<-loopback>`, which removes Chromium's implicit
//! loopback bypass, so loopback destinations are proxied too. Chromium's
//! network service then routes every connection (documents, subresources,
//! WebSockets, workers, service workers, downloads) through this SOCKS5
//! listener. WebRTC is held to proxied TCP by a profile preference
//! (`engine::launch`), so it cannot send UDP past the relay either. QUIC is
//! already off. The relay speaks only the no-authentication SOCKS5 `CONNECT`
//! subset Chromium uses.
//!
//! **What it admits.** A destination is admitted only if its host and port
//! are those of a granted origin, at any access level. In local mode the
//! policy admits only loopback addresses and `localhost`
//! (`crate::boundary::require`), so the relay never resolves a name: an
//! address literal is used as it is, `localhost` means the loopback
//! addresses, and every address it would connect to must be loopback. The
//! request policy still decides, per request, what kind of access an origin
//! has; the relay only guarantees that nothing reaches any other destination.
//!
//! **Who may use it.** The relay is a listening socket, so any local process
//! could connect to it. It grants nothing a same-user process lacks: it
//! reaches only granted loopback destinations, which such a process can reach
//! directly. A process of another user, though, would borrow Schlub's user
//! identity, which matters where a firewall filters loopback by user. So the
//! relay serves only clients whose socket belongs to Schlub's own user,
//! checked in `/proc/net/tcp` before reading a byte ([`peer_is_same_user`]),
//! and closes any other connection unanswered. Chromium speaks SOCKS5 without
//! authentication and cannot use a Unix socket as a proxy, so this is the
//! narrowest check available.
//!
//! **Failure behaviour.** If the relay cannot start, the launch fails: there
//! is no fallback to direct connections. If it stops, the browser's
//! connections fail. Refused destinations are recorded for the operator's
//! blocked report (`OriginPolicy::record_connection_refused`).
//!
//! **Bounds.** At most [`MAX_RELAY_TUNNELS`] connections at once (more are
//! closed at once), a handshake deadline and a connect deadline. Dropping the
//! [`Relay`] stops the listener and closes every tunnel.
//!
//! **Address.** The relay listens on its own loopback address,
//! [`RELAY_IP`], not on `127.0.0.1`, so a packet capture can tell Schlub's
//! own hop from a connection to anything else (the S1 gate's capture check).
//! A page cannot use the relay to reach it: a connection the browser makes to
//! the relay's address is itself relayed, and refused like any other
//! ungranted destination.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

use crate::policy::OriginPolicy;

/// The relay's own loopback address (see the module comment). Linux routes
/// all of `127.0.0.0/8` to the loopback interface.
pub const RELAY_IP: Ipv4Addr = Ipv4Addr::new(127, 83, 0, 1);

/// Most tunnels open at once. Chromium keeps at most 32 sockets per proxy for
/// ordinary requests, with WebSockets counted separately; this leaves room
/// for both and bounds what a page can hold open.
pub const MAX_RELAY_TUNNELS: usize = 256;

/// Time a client has to finish the SOCKS5 handshake.
const HANDSHAKE_DEADLINE: Duration = Duration::from_secs(5);
/// Time to connect to an admitted destination.
const CONNECT_DEADLINE: Duration = Duration::from_secs(5);

/// A running relay. Dropping it stops the listener and closes every tunnel.
#[derive(Debug)]
pub struct Relay {
    addr: SocketAddr,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Relay {
    fn drop(&mut self) {
        // The accept loop owns the tunnels' JoinSet; aborting it drops the
        // set, which aborts every tunnel task and closes their sockets.
        self.task.abort();
    }
}

/// A destination the relay may connect to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Dest {
    Ip(IpAddr),
    /// `localhost`: the loopback addresses, whatever `/etc/hosts` says.
    Localhost,
}

/// Where a client asked to go.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Ip(IpAddr),
    Name(String),
}

impl Target {
    fn display(&self, port: u16) -> String {
        match self {
            Target::Ip(IpAddr::V6(a)) => format!("[{a}]:{port}"),
            Target::Ip(a) => format!("{a}:{port}"),
            Target::Name(n) => format!("{n}:{port}"),
        }
    }
}

/// The admitted (destination, port) pairs, from the policy's grants.
#[derive(Debug, Clone, Default)]
struct Admitted(Vec<(Dest, u16)>);

impl Admitted {
    fn from_policy(policy: &OriginPolicy) -> Admitted {
        let mut v = Vec::new();
        for (host, port) in policy.destinations() {
            let d = match host {
                url::Host::Ipv4(a) => Dest::Ip(IpAddr::V4(a)),
                url::Host::Ipv6(a) => Dest::Ip(IpAddr::V6(a)),
                url::Host::Domain(d) if d == "localhost" => Dest::Localhost,
                // Local mode admits no other names (`boundary::require`); a
                // name here would need DNS, which the relay never uses.
                url::Host::Domain(_) => continue,
            };
            if !v.contains(&(d.clone(), port)) {
                v.push((d, port));
            }
        }
        Admitted(v)
    }

    /// The loopback addresses to try for `target:port`, or `None` when the
    /// destination is not granted.
    fn addresses(&self, target: &Target, port: u16) -> Option<Vec<SocketAddr>> {
        let ip = match target {
            Target::Ip(a) => Some(*a),
            Target::Name(n) if n.parse::<IpAddr>().is_ok() => n.parse().ok(),
            Target::Name(_) => None,
        };
        let granted = |d: &Dest| self.0.iter().any(|(x, p)| x == d && *p == port);
        let addrs: Vec<IpAddr> = match (ip, target) {
            (Some(a), _) if granted(&Dest::Ip(a)) => vec![a],
            (None, Target::Name(n)) if n.eq_ignore_ascii_case("localhost") && granted(&Dest::Localhost) => {
                vec![IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)]
            }
            _ => return None,
        };
        // Never anything but loopback, whatever the grants say.
        let addrs: Vec<SocketAddr> = addrs.into_iter().filter(IpAddr::is_loopback).map(|a| SocketAddr::new(a, port)).collect();
        (!addrs.is_empty()).then_some(addrs)
    }
}

impl Relay {
    /// Bind the relay on [`RELAY_IP`] (a free port) and start serving.
    pub async fn start(policy: Arc<OriginPolicy>) -> std::io::Result<Relay> {
        let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(RELAY_IP), 0)).await?;
        let addr = listener.local_addr()?;
        let admitted = Arc::new(Admitted::from_policy(&policy));
        let task = tokio::spawn(serve(listener, admitted, policy));
        Ok(Relay { addr, task })
    }

    /// Where the browser should send its connections.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
}

async fn serve(listener: TcpListener, admitted: Arc<Admitted>, policy: Arc<OriginPolicy>) {
    let mut tunnels = JoinSet::new();
    loop {
        tokio::select! {
            a = listener.accept() => match a {
                Ok((s, peer)) if tunnels.len() < MAX_RELAY_TUNNELS => {
                    // Another user's client: closed unanswered (module comment).
                    if !peer_is_same_user(peer, s.local_addr().ok()) {
                        drop(s);
                        continue;
                    }
                    let (admitted, policy) = (admitted.clone(), policy.clone());
                    tunnels.spawn(async move { tunnel(s, &admitted, &policy).await });
                }
                // Over the bound: closed at once; the browser sees a failed connection.
                Ok((s, _)) => drop(s),
                // Out of descriptors and the like: wait instead of spinning.
                Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            },
            Some(_) = tunnels.join_next(), if !tunnels.is_empty() => {}
        }
    }
}

/// Whether the client socket at `peer`, connected to the relay at `local`,
/// belongs to this process's effective user. Read from the kernel's socket
/// table (`/proc/net/tcp`, IPv4 only: the relay listens on [`RELAY_IP`]).
/// Anything unreadable or unmatched counts as another user: the check fails
/// closed.
fn peer_is_same_user(peer: SocketAddr, local: Option<SocketAddr>) -> bool {
    let (SocketAddr::V4(peer), Some(SocketAddr::V4(local))) = (peer, local) else { return false };
    let Ok(table) = std::fs::read_to_string("/proc/net/tcp") else { return false };
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    socket_owner(&table, peer, local) == Some(me)
}

/// The owner of the socket whose local end is `peer` and remote end is
/// `local`, in `/proc/net/tcp` format: addresses are `%08X:%04X`, the address
/// as the kernel stores it (network order read as a native integer).
fn socket_owner(table: &str, peer: std::net::SocketAddrV4, local: std::net::SocketAddrV4) -> Option<u32> {
    let hex = |a: std::net::SocketAddrV4| format!("{:08X}:{:04X}", u32::from_ne_bytes(a.ip().octets()), a.port());
    let (want_local, want_remote) = (hex(peer), hex(local));
    table.lines().skip(1).find_map(|line| {
        let cols: Vec<&str> = line.split_whitespace().collect();
        (cols.len() > 7 && cols[1] == want_local && cols[2] == want_remote).then(|| cols[7].parse().ok()).flatten()
    })
}

/// SOCKS5 reply codes used here (RFC 1928 §6).
const REP_OK: u8 = 0;
const REP_NOT_ALLOWED: u8 = 2;
const REP_HOST_UNREACHABLE: u8 = 4;
const REP_COMMAND_UNSUPPORTED: u8 = 7;
const REP_ADDRESS_UNSUPPORTED: u8 = 8;

async fn reply(s: &mut TcpStream, code: u8) -> std::io::Result<()> {
    // The bound address is not used by browsers; report 0.0.0.0:0.
    s.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0]).await
}

/// Read a client's SOCKS5 greeting and `CONNECT` request. `Ok(None)` when
/// the client asked for something this relay does not do (already answered).
async fn read_request(s: &mut TcpStream) -> std::io::Result<Option<(Target, u16)>> {
    let mut h = [0u8; 2];
    s.read_exact(&mut h).await?;
    if h[0] != 5 {
        return Ok(None);
    }
    let mut methods = vec![0u8; usize::from(h[1])];
    s.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        s.write_all(&[5, 0xff]).await?;
        return Ok(None);
    }
    s.write_all(&[5, 0]).await?;
    let mut r = [0u8; 4];
    s.read_exact(&mut r).await?;
    if r[0] != 5 {
        return Ok(None);
    }
    if r[1] != 1 {
        reply(s, REP_COMMAND_UNSUPPORTED).await?;
        return Ok(None);
    }
    let target = match r[3] {
        1 => {
            let mut a = [0u8; 4];
            s.read_exact(&mut a).await?;
            Target::Ip(IpAddr::V4(Ipv4Addr::from(a)))
        }
        3 => {
            let mut n = [0u8; 1];
            s.read_exact(&mut n).await?;
            let mut name = vec![0u8; usize::from(n[0])];
            s.read_exact(&mut name).await?;
            Target::Name(String::from_utf8_lossy(&name).to_ascii_lowercase())
        }
        4 => {
            let mut a = [0u8; 16];
            s.read_exact(&mut a).await?;
            Target::Ip(IpAddr::V6(Ipv6Addr::from(a)))
        }
        _ => {
            reply(s, REP_ADDRESS_UNSUPPORTED).await?;
            return Ok(None);
        }
    };
    let mut p = [0u8; 2];
    s.read_exact(&mut p).await?;
    Ok(Some((target, u16::from_be_bytes(p))))
}

/// One client connection: handshake, check, connect, then copy both ways
/// until either side closes. Errors only end this tunnel.
async fn tunnel(mut s: TcpStream, admitted: &Admitted, policy: &OriginPolicy) {
    let Ok(Ok(Some((target, port)))) = tokio::time::timeout(HANDSHAKE_DEADLINE, read_request(&mut s)).await else { return };
    let Some(addrs) = admitted.addresses(&target, port) else {
        policy.record_connection_refused(&target.display(port));
        let _ = reply(&mut s, REP_NOT_ALLOWED).await;
        return;
    };
    let mut up = None;
    for a in addrs {
        if let Ok(Ok(c)) = tokio::time::timeout(CONNECT_DEADLINE, TcpStream::connect(a)).await {
            up = Some(c);
            break;
        }
    }
    let Some(mut up) = up else {
        let _ = reply(&mut s, REP_HOST_UNREACHABLE).await;
        return;
    };
    if reply(&mut s, REP_OK).await.is_err() {
        return;
    }
    let _ = up.set_nodelay(true);
    let _ = s.set_nodelay(true);
    let _ = tokio::io::copy_bidirectional(&mut s, &mut up).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(origins: &[&str]) -> Arc<OriginPolicy> {
        Arc::new(OriginPolicy::new(origins.iter().map(|s| OriginPolicy::parse_grant(s).unwrap()).collect()))
    }

    #[test]
    fn only_granted_loopback_pairs_are_admitted() {
        let a = Admitted::from_policy(&policy(&["http://127.0.0.1:8400", "http://localhost:3000", "https://[::1]:9443"]));
        let ip = |s: &str| Target::Ip(s.parse().unwrap());
        assert_eq!(a.addresses(&ip("127.0.0.1"), 8400), Some(vec!["127.0.0.1:8400".parse().unwrap()]));
        // Another port on the same host, another loopback address: refused.
        assert_eq!(a.addresses(&ip("127.0.0.1"), 8401), None);
        assert_eq!(a.addresses(&ip("127.0.0.2"), 8400), None);
        // An address written as a name is the address.
        assert!(a.addresses(&Target::Name("127.0.0.1".into()), 8400).is_some());
        // `localhost` is the loopback addresses, never a lookup.
        assert_eq!(a.addresses(&Target::Name("localhost".into()), 3000).map(|v| v.len()), Some(2));
        assert_eq!(a.addresses(&Target::Name("localhost".into()), 8400), None);
        assert_eq!(a.addresses(&Target::Name("example.com".into()), 80), None);
        // The default port of a scheme counts as the origin's port.
        assert!(a.addresses(&ip("::1"), 9443).is_some());
        // The relay's own address is never a destination.
        assert_eq!(a.addresses(&Target::Ip(IpAddr::V4(RELAY_IP)), 8400), None);
    }

    #[test]
    fn the_client_socket_owner_is_read_from_the_kernel_table() {
        let peer: std::net::SocketAddrV4 = "127.0.0.1:40000".parse().unwrap();
        let relay: std::net::SocketAddrV4 = "127.83.0.1:41000".parse().unwrap();
        let row = |l: std::net::SocketAddrV4, r: std::net::SocketAddrV4, uid: u32| {
            let h = |a: std::net::SocketAddrV4| format!("{:08X}:{:04X}", u32::from_ne_bytes(a.ip().octets()), a.port());
            format!("   1: {} {} 01 00000000:00000000 00:00000000 00000000  {uid}        0 12345 1 0 20 4 30 10 -1", h(l), h(r))
        };
        let head = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode";
        // The relay's own accepted end (reversed addresses) must not match.
        let t = format!("{head}\n{}\n{}", row(relay, peer, 0), row(peer, relay, 1000));
        assert_eq!(socket_owner(&t, peer, relay), Some(1000));
        assert_eq!(socket_owner(&format!("{head}\n{}", row(relay, peer, 0)), peer, relay), None);
        // A real loopback connection from this process is ours.
        let l = std::net::TcpListener::bind((RELAY_IP, 0)).unwrap();
        let c = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (_s, from) = l.accept().unwrap();
        assert_eq!(from, c.local_addr().unwrap());
        assert!(peer_is_same_user(from, l.local_addr().ok()));
        assert!(!peer_is_same_user("127.0.0.1:1".parse().unwrap(), l.local_addr().ok()));
    }

    /// A SOCKS5 CONNECT through a running relay, as Chromium sends it.
    async fn connect_via(relay: SocketAddr, host: &[u8], port: u16) -> (u8, TcpStream) {
        let mut c = TcpStream::connect(relay).await.unwrap();
        c.write_all(&[5, 1, 0]).await.unwrap();
        let mut m = [0u8; 2];
        c.read_exact(&mut m).await.unwrap();
        assert_eq!(m, [5, 0]);
        let mut req = vec![5, 1, 0, 3, host.len() as u8];
        req.extend_from_slice(host);
        req.extend_from_slice(&port.to_be_bytes());
        c.write_all(&req).await.unwrap();
        let mut r = [0u8; 10];
        c.read_exact(&mut r).await.unwrap();
        (r[1], c)
    }

    #[tokio::test]
    async fn the_relay_tunnels_granted_destinations_and_refuses_others() {
        let allowed = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let denied = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (ap, dp) = (allowed.local_addr().unwrap().port(), denied.local_addr().unwrap().port());
        let p = policy(&[&format!("http://127.0.0.1:{ap}")]);
        let relay = Relay::start(p.clone()).await.unwrap();
        assert_eq!(relay.addr().ip(), IpAddr::V4(RELAY_IP));
        let echo = tokio::spawn(async move {
            let (mut s, _) = allowed.accept().await.unwrap();
            let mut b = [0u8; 4];
            s.read_exact(&mut b).await.unwrap();
            s.write_all(&b).await.unwrap();
        });
        let (code, mut c) = connect_via(relay.addr(), b"127.0.0.1", ap).await;
        assert_eq!(code, REP_OK);
        c.write_all(b"ping").await.unwrap();
        let mut b = [0u8; 4];
        c.read_exact(&mut b).await.unwrap();
        assert_eq!(&b, b"ping");
        echo.await.unwrap();
        // Another port on the granted host: refused, nothing reaches it.
        let (code, _c) = connect_via(relay.addr(), b"127.0.0.1", dp).await;
        assert_eq!(code, REP_NOT_ALLOWED);
        let arrived = tokio::time::timeout(Duration::from_millis(200), denied.accept()).await;
        assert!(arrived.is_err(), "nothing connected to the denied port");
        assert_eq!(p.connections_refused(), (vec![(format!("127.0.0.1:{dp}"), 1)], 0));
        // The relay's own address, through itself: refused.
        let (code, _c) = connect_via(relay.addr(), RELAY_IP.to_string().as_bytes(), relay.addr().port()).await;
        assert_eq!(code, REP_NOT_ALLOWED);
        // Dropping the relay stops it.
        let a = relay.addr();
        drop(relay);
        tokio::task::yield_now().await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(TcpStream::connect(a).await.is_err(), "the listener is gone");
    }
}
