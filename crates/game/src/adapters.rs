//! The network adapters of this computer and their addresses, those that matter most first.

use crate::wire::STAYS_HERE;
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV6, UdpSocket},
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

#[cfg(not(any(windows, target_os = "linux")))]
fn ask_system() -> Vec<Raw> {
    vec![]
}

#[cfg(target_os = "linux")]
fn ask_system() -> Vec<Raw> {
    use std::ffi::CStr;
    let mut found: Vec<Raw> = vec![];
    let mut first = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut first) } != 0 {
        return found;
    }
    let mut next = first.cast_const();
    // SAFETY: this is a list that ends with null, and stays there until it is given back.
    while let Some(a) = unsafe { next.as_ref() } {
        next = a.ifa_next;
        let is_up = a.ifa_flags & (libc::IFF_UP | libc::IFF_RUNNING) as u32 == (libc::IFF_UP | libc::IFF_RUNNING) as u32;
        if !is_up || a.ifa_flags & libc::IFF_LOOPBACK as u32 != 0 {
            continue;
        }
        let name = unsafe { CStr::from_ptr(a.ifa_name) }.to_string_lossy().into_owned();
        let at = found.iter().position(|raw| raw.adapter.name == name).unwrap_or_else(|| {
            found.push(Raw { adapter: Adapter { key: name.clone(), name, has_gateway: false, addresses: vec![] }, gateways: vec![], metric: u32::MAX });
            found.len() - 1
        });
        if a.ifa_addr.is_null() || a.ifa_netmask.is_null() || i32::from(unsafe { (*a.ifa_addr).sa_family }) != libc::AF_INET {
            continue;
        }
        let bits = |place: *mut libc::sockaddr| u32::from_be(unsafe { (*place.cast::<libc::sockaddr_in>()).sin_addr.s_addr });
        let ip = Ipv4Addr::from_bits(bits(a.ifa_addr)).into();
        found[at].adapter.addresses.push(Address { ip, prefix: bits(a.ifa_netmask).count_ones() as u8, scope: 0 });
    }
    unsafe { libc::freeifaddrs(first) };
    let read = |name: &str| std::fs::read_to_string(format!("/proc/net/{name}")).unwrap_or_default();
    for (name, address) in linux::addresses(&read("if_inet6")) {
        if let Some(raw) = found.iter_mut().find(|raw| raw.adapter.name == name) {
            raw.adapter.addresses.push(address);
        }
    }
    for (name, gateway, metric) in linux::gateways(&read("route"), &read("ipv6_route")) {
        if let Some(raw) = found.iter_mut().find(|raw| raw.adapter.name == name) {
            raw.gateways.push(gateway);
            raw.metric = raw.metric.min(metric);
        }
    }
    found
}

/// The tables that Linux has as files.
#[cfg(any(target_os = "linux", test))]
mod linux {
    use super::*;
    use std::net::Ipv6Addr;

    fn number(text: &str) -> Option<u32> {
        u32::from_str_radix(text, 16).ok()
    }
    fn long(text: &str) -> Option<IpAddr> {
        (text.len() == 32).then(|| u128::from_str_radix(text, 16).ok()).flatten().map(|bits| Ipv6Addr::from_bits(bits).into())
    }

    /// Those of version 6, from /proc/net/if_inet6.
    pub fn addresses(table: &str) -> Vec<(&str, Address)> {
        table
            .lines()
            .filter_map(|line| {
                let [ip, scope, prefix, _, flags, name] = line.split_whitespace().collect::<Vec<_>>()[..] else { return None };
                // Others are not ready yet, taken by somebody else, or about to go away.
                const DEPRECATED: u32 = 0x20;
                const TENTATIVE: u32 = 0x40;
                const FAILED: u32 = 0x08;
                let is_good = number(flags)? & (DEPRECATED | TENTATIVE | FAILED) == 0;
                is_good.then_some((name, Address { ip: long(ip)?, prefix: number(prefix)? as u8, scope: number(scope)? }))
            })
            .collect()
    }

    /// The ways to everywhere, from /proc/net/route and /proc/net/ipv6_route: adapter, gateway and metric.
    pub fn gateways<'a>(four: &'a str, six: &'a str) -> Vec<(&'a str, IpAddr, u32)> {
        let four = four.lines().filter_map(|line| {
            let [name, to, gateway, _, _, _, metric, mask, ..] = line.split_whitespace().collect::<Vec<_>>()[..] else { return None };
            // As it is in the memory of this computer.
            let gateway = Ipv4Addr::from(number(gateway)?.to_ne_bytes());
            (number(to)? == 0 && number(mask)? == 0 && !gateway.is_unspecified()).then_some((name, gateway.into(), metric.parse().ok()?))
        });
        let six = six.lines().filter_map(|line| {
            let [_, length, _, _, gateway, metric, _, _, _, name] = line.split_whitespace().collect::<Vec<_>>()[..] else { return None };
            let gateway = long(gateway)?;
            (number(length)? == 0 && !gateway.is_unspecified()).then_some((name, gateway, number(metric)?))
        });
        four.chain(six).collect()
    }
}

#[cfg(windows)]
fn ask_system() -> Vec<Raw> {
    use std::net::Ipv6Addr;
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

    #[test]
    fn tables_of_linux_are_understood() {
        let table = "fe8000000000000005b2f9fffeb94aa7 02 40 20 80     eth0\n\
                     20010db8000000000000000000000005 02 40 00 00     eth0\n\
                     20010db8000000000000000000000006 02 40 00 20     eth0\n\
                     00000000000000000000000000000001 01 80 10 80       lo\n";
        let shown: Vec<_> = linux::addresses(table).into_iter().map(|(n, a)| format!("{n} {}/{} {}", a.ip, a.prefix, a.scope)).collect();
        assert_eq!(shown, ["eth0 fe80::5b2:f9ff:feb9:4aa7/64 2", "eth0 2001:db8::5/64 2", "lo ::1/128 1"]);
        let four = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                    eth0\t00000000\t01001E0A\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
                    eth0\t00001E0A\t00000000\t0001\t0\t0\t100\t00FCFFFF\t0\t0\t0\n";
        let six = "00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000064 00000001 00000000 00450003     eth0\n\
                   00000000000000000000000000000000 00 00000000000000000000000000000000 00 00000000000000000000000000000000 ffffffff 00000001 00000000 00200200       lo\n";
        let shown: Vec<_> = linux::gateways(four, six).into_iter().map(|(n, g, m)| format!("{n} {g} {m}")).collect();
        assert_eq!(shown, ["eth0 10.30.0.1 100", "eth0 fe80::1 100"]);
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
