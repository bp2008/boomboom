//! Many games at once on a relay, to see what they cost it and how long messages take. They are as long
//! and as frequent as real ones. Only for your own servers.
//!
//! `cargo run --release -p boomboom-relay --example crowd -- PORT|ADDRESS:PORT GAMES GUESTS SECONDS`

use boomboom_net::{
    relay::{Client, Status, the_host},
    version,
};
use std::{
    net::{Ipv4Addr, ToSocketAddrs, UdpSocket},
    time::{Duration, Instant},
};

struct Peer {
    socket: UdpSocket,
    client: Client,
    /// The guests that a host has heard of.
    others: Vec<std::net::SocketAddr>,
    is_host: bool,
    id: u32,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let relay = args.next().expect("PORT or ADDRESS:PORT");
    let relay = if relay.contains(':') { relay } else { format!("127.0.0.1:{relay}") };
    let relay = relay.to_socket_addrs().expect("an address").find(|a| a.is_ipv4()).expect("an IPv4 address");
    let own = if relay.ip().is_loopback() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    let args: Vec<usize> = args.map(|a| a.parse().expect("a number")).collect();
    let [games, guests, seconds] = args[..] else { panic!("PORT|ADDRESS:PORT GAMES GUESTS SECONDS") };
    version();
    let start = Instant::now();
    let new = |i: usize, is_host| {
        let socket = UdpSocket::bind((own, 0)).expect("a socket");
        socket.connect(relay).expect("the relay");
        socket.set_nonblocking(true).expect("a socket");
        let mut client = Client::new(0.0);
        if is_host {
            client.host([(i * 7 % 40) as u8, (i * 13 % 37) as u8], 0.0);
        }
        Peer { socket, client, others: vec![], is_host, id: 0 }
    };
    let mut peers: Vec<Peer> = (0..games * (guests + 1)).map(|i| new(i, i % (guests + 1) == 0)).collect();
    let (mut sent, mut got, mut slowest) = (0u64, 0u64, 0f64);
    let mut buffer = [0; 1500];
    // The first part of a message is the time it was sent, to see how long it took.
    let mut message = [7u8; 110];
    let mut due = 0.0;
    let mut waits = vec![];
    while start.elapsed().as_secs_f64() < seconds as f64 {
        let now = start.elapsed().as_secs_f64();
        let is_time = now >= due;
        if is_time {
            due = now.max(due) + 0.0095;
        }
        for i in 0..peers.len() {
            let host_id = peers[i - i % (guests + 1)].client.id();
            let p = &mut peers[i];
            while let Ok(length) = p.socket.recv(&mut buffer) {
                if let Some((from, bytes)) = p.client.receive(&buffer[..length], now) {
                    got += 1;
                    let wait = now - f64::from_le_bytes(bytes[..8].try_into().expect("8 bytes"));
                    slowest = slowest.max(wait);
                    waits.push(wait);
                    if p.is_host && !p.others.contains(&from) {
                        p.others.push(from);
                    }
                }
            }
            if !is_time {
                continue;
            }
            message[..8].copy_from_slice(&start.elapsed().as_secs_f64().to_le_bytes());
            if p.is_host {
                p.client.set_status(Status { players: 1 + p.others.len() as u8, has_room: true, is_playing: true, is_locked: false, ping: 0 });
                for to in &p.others {
                    p.client.send(*to, &message);
                }
            } else if let Some(id) = host_id.filter(|_| p.id == 0) {
                p.id = id;
                p.client.join(id, now);
            } else {
                p.client.send(the_host(), &message);
            }
            p.client.tell(now);
            for bytes in p.client.take_messages() {
                sent += 1;
                _ = p.socket.send(&bytes);
            }
        }
        std::thread::sleep(Duration::from_micros(300));
    }
    waits.sort_by(f64::total_cmp);
    let at = |share: f64| waits.get((waits.len() as f64 * share) as usize).map_or(0.0, |w| w * 1000.0);
    let is_in = peers.iter().filter(|p| p.client.is_in()).count();
    println!(
        "{is_in} of {} in; {sent} sent, {got} passed on; on the way {:.2} ms, 99% under {:.2} ms, at most {:.1} ms",
        peers.len(),
        at(0.5),
        at(0.99),
        slowest * 1000.0
    );
    if let Some(trouble) = peers.iter().find_map(|p| p.client.trouble()) {
        println!("Trouble: {trouble:?}");
    }
}
