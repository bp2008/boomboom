# The relay server

A small server that lists games and connects players who cannot reach each other directly, so that nobody has to change their router.  Anybody can run one.  `crates/relay` is the server, `crates/net/src/relay.rs` has the messages and the game's side of them, and `crates/game/src/line.rs` connects the game.

## Playing

1. Open "Network Game", then "Online Games".
2. Choose "Server" and type its address, such as `play.example.com`.  The game remembers it.  Once there is a server for everybody, its name goes into `SERVER` in `crates/game/src/settings.rs`, and nobody has to type it.
3. Choose "Host a Game", or join one from the list.  Games have made-up names such as "Explosive Angels".
4. A host can keep the game off the list.  Others then need its six-digit number, and join with "Join Number".

A host can remove people: open "Players", and press the bomb button twice on one of theirs.  That removes everybody at that computer, and the server does not let anybody with the same internet address into this game again.

## Running it on Windows

Start `BoomBoom-Relay.exe`, which `build-relay-windows.cmd` makes.  "Start" runs the server for as long as the window is open.  "Install Service" makes it run all the time, also when nobody is logged in, and lets it through the Windows firewall.  It then runs from Program Files with an account that has few rights.  "Settings" opens the settings file.  They count from the next start.

## Running it on Linux

For Debian, Ubuntu and others with systemd.  `build-relay-linux.cmd` makes `boomboom-relay-linux-x86_64.tar.gz` on Windows, or the one for `aarch64` with `-Arm`.  Copy it to the server, and there:

```
tar -xzf boomboom-relay-linux-x86_64.tar.gz
cd boomboom-relay-linux-x86_64
sudo ./install.sh
```

It asks whether to install, update or remove the server.  `-i` and `-u` do that without asking.  Then open UDP port 26270:

* With ufw: `sudo ufw allow 26270/udp`
* With iptables, as on Ubuntu servers from Oracle Cloud: add `-A INPUT -p udp -m udp --dport 26270 -j ACCEPT` to `/etc/iptables/rules.v4`, above the line with `REJECT`, and the same as a command with `sudo iptables -I INPUT 1 -p udp --dport 26270 -j ACCEPT` to have it at once
* Many hosting companies have a firewall of their own in front of the server, which needs the same port

* Program: `/opt/boomboom-relay/boomboom-relay`, with `status` to see what it is doing
* Settings: `/etc/boomboom-relay.conf`
* Log: `journalctl -u boomboom-relay`

The program needs no other packages.  It runs as a user that only exists while it runs, sees almost nothing of the system, and may use at most 256 MB of memory.

## What it costs

Measured on a desktop computer, with messages of the usual size and number:

| Games | Computers | Processor | Memory |
|---|---|---|---|
| 13 | 26 | 2% of one core | 7 MB |
| about 180 | about 700 | 35% of one core | 7 MB |

It takes about 1 ms to pass on a message.  Traffic is what to look at when choosing a server: expect about 100 MB per hour for every computer that joins somebody else's game.  Hosts cost nothing extra.

## Decisions

**1. It only passes messages on.**  The host's computer still runs the round, as described in [network-play.md](network-play.md).  A server that runs the rules itself would need far more processor time per game, and an update for every new version of the game.  It would also only make a difference for cheating by hosts.

**2. It works for every version of the game.**  It doesn't look into the messages.  Only a change to the list and to joining needs a new server, and both sides then say so.

**3. Versions don't mix.**  Every game says which rules it has, by the same number that the computers compare anyway.  The list only shows games one can join, and how many there are of other versions.  Joining a game of another version by its number is refused with that reason.

**4. Everything goes through the server,** also if two computers could reach each other.  That is simpler and works everywhere, and nobody learns the address of anybody else.  The price is a longer way.  On the same network, "Network Game" still finds the game directly, also if it is on a server.

**5. One UDP port,** 26270.  There is no website, database or account.

**6. Names are made up** from two lists of 40 words, so nobody can write anything nasty into a public list.

**7. Nothing about people is stored.**  Addresses are only kept in memory while they are needed.  The log only has starts, stops and errors.

**8. After a restart** games go on.  Hosts and guests introduce themselves again, and keep their number.

## Protection

* Before the server does anything for an address, that address has to send back a number it got.  So nobody can use the server to flood somebody else.  Its answer to strangers is never longer than their question.
* Each guest can send about twice what the game needs, and the rest is thrown away.  Requests are limited to 20 per second and address, and games to 10 per address.
* Trying numbers to find private games is limited to 10, and then one every 10 seconds.
* A host can have at most 12 computers waiting.
* The code that handles messages is entirely safe Rust, and messages of any content are tested.
* Messages are **not encrypted**.  Whoever runs the server, or listens on the way, could see and change what players press.  There is nothing else in them.

## What was tried

The server has run on Windows with real copies of the game on the same computer, and with simulated delay.  The Linux version runs on a small ARM server with Ubuntu 24.04.  Nine simulated players in three games, and then two real copies of the game, played through it over the internet from one computer.  With 80 ms to the server and back, a guest had a ping of about 180 ms, as every message takes that way twice.  The automatic build on GitHub installs it for a try with every push.

Not tried yet are players in different places, and the service on Windows.
