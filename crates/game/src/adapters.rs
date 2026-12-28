//! The network adapters of this computer and their addresses, those that matter most first.

use crate::wire::STAYS_HERE;
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket},
    thread::JoinHandle,
};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Adapter {
    /// Stays the same, whatever somebody calls it.
    pub key: String,
    /// As the system shows it.
    pub name: String,
    /// The way to everything that is not close by leads through it.
    pub has_gateway: bool,
    pub addresses: Vec<Address>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Address {
    pub ip: IpAddr,
    /// How many of its bits all neighbours have in common.
    pub prefix: u8,
    /// The number of the adapter, without which some addresses make no sense.
    pub scope: u32,
}

impl Address {
    pub fn with_port(&self, port: u16) -> SocketAddr {
        match self.ip {
            IpAddr::V6(ip) if ip.is_unicast_link_local() => SocketAddrV6::new(ip, port, 0, self.scope).into(),
            ip => (ip, port).into(),
        }
    }
    /// Reaches all neighbours at once.
    pub fn broadcast(&self) -> Option<Ipv4Addr> {
        let IpAddr::V4(ip) = self.ip else { return None };
        // Networks for two or one have no such thing.
        (1..31).contains(&self.prefix).then(|| Ipv4Addr::from_bits(ip.to_bits() | u32::MAX >> self.prefix))
    }
    pub fn is_link_local(&self) -> bool {
        match self.ip {
            IpAddr::V4(ip) => ip.is_link_local(),
            IpAddr::V6(ip) => ip.is_unicast_link_local(),
        }
    }
    fn holds(&self, other: IpAddr) -> bool {
        match (self.ip, other) {
            (IpAddr::V4(own), IpAddr::V4(other)) => self.prefix > 0 && (own.to_bits() ^ other.to_bits()).checked_shr(32 - self.prefix.min(32) as u32).unwrap_or(0) == 0,
            (IpAddr::V6(own), IpAddr::V6(other)) => self.prefix > 0 && (own.to_bits() ^ other.to_bits()).checked_shr(128 - self.prefix.min(128) as u32).unwrap_or(0) == 0,
            _ => false,
        }
    }
}

/// What the system says about an adapter.
struct Raw {
    adapter: Adapter,
    gateways: Vec<IpAddr>,
    metric: u32,
}

/// Those for private networks often claim to have a gateway, but it is not one that a neighbour could be.
fn sort(mut all: Vec<Raw>, way_out: Option<IpAddr>) -> Vec<Adapter> {
    for raw in &mut all {
        let own = &raw.adapter.addresses;
        raw.adapter.has_gateway = raw.gateways.iter().any(|g| match g {
            IpAddr::V6(ip) if ip.is_unicast_link_local() => true,
            g => !g.is_unspecified() && own.iter().any(|a| a.holds(*g)),
        });
        // What people can type comes first.
        raw.adapter.addresses.sort_by_key(|a| (a.is_link_local(), a.ip.is_ipv6()));
    }
    all.retain(|raw| !raw.adapter.addresses.is_empty());
    let is_way_out = |raw: &Raw| raw.adapter.addresses.iter().any(|a| Some(a.ip) == way_out);
    all.sort_by_key(|raw| (!raw.adapter.has_gateway, !is_way_out(raw), raw.metric));
    all.into_iter().map(|raw| raw.adapter).collect()
}

/// The address of this computer that is used for everything far away. Nothing is sent to find out.
fn way_out() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Reserved for examples, so nobody has it. This only asks which way it would go.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    socket.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
}

pub fn list() -> Vec<Adapter> {
    if STAYS_HERE {
        let addresses = vec![Address { ip: Ipv4Addr::LOCALHOST.into(), prefix: 8, scope: 1 }];
        return vec![Adapter { key: "here".into(), name: "This Computer".into(), has_gateway: false, addresses }];
    }
    let mut all = sort(ask_system(), way_out());
    if all.is_empty() {
        // Better than nothing.
        all.extend(way_out().map(|ip| Adapter { key: "network".into(), name: "Network".into(), has_gateway: true, addresses: vec![Address { ip, prefix: 24, scope: 0 }] }));
    }
    all
}

#[cfg(not(windows))]
fn ask_system() -> Vec<Raw> {
    vec![]
}

#[cfg(windows)]
fn ask_system() -> Vec<Raw> {
    use windows_sys::Win32::{
        Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS},
        NetworkManagement::{
            IpHelper::{GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH},
            Ndis::IfOperStatusUp,
        },
        Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, IpDadStatePreferred, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS},
    };
    /// # Safety
    /// It must come from the system, or be null.
    unsafe fn ip(address: &SOCKET_ADDRESS) -> Option<IpAddr> {
        let place = address.lpSockaddr;
        if place.is_null() {
            return None;
        }
        unsafe {
            match (*place).sa_family {
                AF_INET => Some(Ipv4Addr::from((*place.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr.to_ne_bytes()).into()),
                AF_INET6 => Some(Ipv6Addr::from((*place.cast::<SOCKADDR_IN6>()).sin6_addr.u.Byte).into()),
                _ => None,
            }
        }
    }
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 32 * 1024u32;
    let mut found = vec![];
    for _ in 0..4 {
        // Numbers of 8 bytes, so that everything in there is where it may be.
        let mut buffer = vec![0u64; size as usize / 8 + 1];
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        match unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), first, &mut size) } {
            ERROR_BUFFER_OVERFLOW => continue,
            ERROR_SUCCESS => {}
            _ => break,
        }
        let mut next = first.cast_const();
        // SAFETY: these are lists in the buffer, which end with null.
        while let Some(a) = unsafe { next.as_ref() } {
            next = a.Next;
            const LOOPBACK: u32 = 24;
            if a.IfType == LOOPBACK || a.OperStatus != IfOperStatusUp {
                continue;
            }
            let mut addresses = vec![];
            let mut place = a.FirstUnicastAddress.cast_const();
            while let Some(u) = unsafe { place.as_ref() } {
                place = u.Next;
                // Others are not ready yet, or about to go away.
                if let Some(ip) = unsafe { ip(&u.Address) }.filter(|_| u.DadState == IpDadStatePreferred) {
                    addresses.push(Address { ip, prefix: u.OnLinkPrefixLength, scope: a.Ipv6IfIndex });
                }
            }
            let mut gateways = vec![];
            let mut place = a.FirstGatewayAddress.cast_const();
            while let Some(g) = unsafe { place.as_ref() } {
                place = g.Next;
                gateways.extend(unsafe { ip(&g.Address) });
            }
            let name = unsafe {
                let length = (0..256).take_while(|i| *a.FriendlyName.add(*i) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(a.FriendlyName, length))
            };
            let key = unsafe { std::ffi::CStr::from_ptr(a.AdapterName.cast()) }.to_string_lossy().into_owned();
            found.push(Raw { adapter: Adapter { key, name, has_gateway: false, addresses }, gateways, metric: a.Ipv4Metric.min(a.Ipv6Metric) });
        }
        break;
    }
    found
}

/// Keeps an eye on them. Asking the system can take a while, so another thread does it.
pub struct Watch {
    pub all: Vec<Adapter>,
    asked: f64,
    answer: Option<JoinHandle<Vec<Adapter>>>,
}

impl Watch {
    pub fn new(now: f64) -> Self {
        Watch { all: list(), asked: now, answer: None }
    }
    /// Whether anything is different.
    pub fn look(&mut self, now: f64) -> bool {
        if let Some(answer) = self.answer.take_if(|a| a.is_finished()) {
            let new = answer.join().unwrap_or_default();
            // Nothing at all is what comes back between two networks, too.
            return new != self.all && { self.all = new; true };
        }
        if self.answer.is_none() && now - self.asked > 3.0 {
            self.asked = now;
            self.answer = std::thread::Builder::new().name("adapters".into()).spawn(list).ok();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(text: &str) -> Address {
        let (ip, prefix) = text.split_once('/').unwrap();
        Address { ip: ip.parse().unwrap(), prefix: prefix.parse().unwrap(), scope: 7 }
    }
    fn raw(name: &str, addresses: &[&str], gateways: &[&str], metric: u32) -> Raw {
        let addresses = addresses.iter().map(|a| address(a)).collect();
        Raw { adapter: Adapter { key: name.into(), name: name.into(), has_gateway: false, addresses }, gateways: gateways.iter().map(|g| g.parse().unwrap()).collect(), metric }
    }

    #[test]
    fn the_real_gateway_comes_first() {
        let all = vec![
            raw("ZeroTier", &["fe80::1/64", "172.28.5.6/16"], &["25.255.255.254"], 5),
            raw("wt0", &["100.115.97.246/16"], &[], 5),
            raw("Empty", &[], &["10.0.0.1"], 1),
            raw("Second", &["192.168.7.2/24"], &["192.168.7.1"], 20),
            raw("LAN", &["fe80::2/64", "2001:db8::5/64", "10.30.0.183/22"], &["10.30.0.1"], 25),
        ];
        let all = sort(all, Some("10.30.0.183".parse().unwrap()));
        assert_eq!(all.iter().map(|a| (a.name.as_str(), a.has_gateway)).collect::<Vec<_>>(), [("LAN", true), ("Second", true), ("ZeroTier", false), ("wt0", false)]);
        assert_eq!(all[0].addresses.iter().map(|a| a.ip.to_string()).collect::<Vec<_>>(), ["10.30.0.183", "2001:db8::5", "fe80::2"]);
    }

    #[test]
    fn neighbours_can_be_reached_at_once() {
        let show = |a: &str| address(a).broadcast().map(|b| b.to_string());
        assert_eq!(show("10.30.0.183/22").as_deref(), Some("10.30.3.255"));
        assert_eq!(show("192.168.1.5/24").as_deref(), Some("192.168.1.255"));
        assert_eq!([show("100.79.168.7/32"), show("10.0.0.0/31"), show("fe80::1/64")], [None, None, None]);
        assert_eq!(address("fe80::1/64").with_port(5).to_string(), "[fe80::1%7]:5");
        assert_eq!(address("2001:db8::5/64").with_port(5).to_string(), "[2001:db8::5]:5");
    }

    /// Whatever this computer has, asking must not go wrong.
    #[test]
    fn the_system_can_be_asked() {
        for raw in ask_system() {
            assert!(!raw.adapter.key.is_empty() && raw.adapter.addresses.iter().all(|a| !a.ip.is_loopback()));
        }
    }

    #[test]
    #[ignore = "only shows what this computer has"]
    fn show_all() {
        for a in sort(ask_system(), None) {
            println!("{} {} {:?}", a.has_gateway, a.name, a.addresses.iter().map(|a| format!("{}/{}", a.ip, a.prefix)).collect::<Vec<_>>());
        }
    }
}
