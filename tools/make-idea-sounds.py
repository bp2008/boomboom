"""Makes the sounds of the experiments and of the graveyard, in assets/sounds/ideas. Needs nothing but Python."""
import math, random
from sound_kit import RATE, buzz, curve, drive, echo, high, into, level, low, mix, noise, resonate, shaped, throat

save = into("ideas")


def tone(seconds, pitch, shape="sine"):
    pitch = pitch if callable(pitch) else (lambda _, p=pitch: p)
    out, phase = [], 0.0
    for i in range(int(seconds * RATE)):
        phase = (phase + pitch(i / RATE) / RATE) % 1.0
        if shape == "sine":
            out.append(math.sin(2 * math.pi * phase))
        elif shape == "square":
            out.append(0.6 if phase < 0.5 else -0.6)
        elif shape == "thin":
            out.append(0.6 if phase < 0.25 else -0.3)
        else:
            out.append(4 * abs(phase - 0.5) - 1)
    return out


def dies_down(x, speed):
    return [v * math.exp(-i / RATE * speed) for i, v in enumerate(x)]


def bell(seconds, pitch, speed):
    return mix(*[(k, dies_down(tone(seconds, pitch * r), speed * (0.6 + r * 0.4))) for r, k in [(1, 1.0), (2.76, 0.5), (5.4, 0.28), (8.9, 0.12)]])


def thud(seconds, top, bottom, speed):
    return dies_down(tone(seconds, lambda t: bottom + (top - bottom) * math.exp(-t * 22)), speed)


def crumbs(seconds, seed, count, lowest, highest, start=0.0):
    """Small stones."""
    dice = random.Random(seed)
    parts = []
    for k in range(count):
        at = start + dice.random() ** 1.6 * seconds
        bit = resonate(noise(0.035, seed + 10 + k), dice.uniform(lowest, highest), 180)
        parts.append((dice.uniform(0.25, 1.0) * math.exp(-at * 1.5), shaped(level(bit), [(0, 1), (0.010, 0.5), (0.035, 0)]), at))
    return mix(*parts)


def chips(notes, length, shape="square"):
    """A little tune, as old computers played them. Notes are pitches, or 0 for none."""
    parts = []
    for k, pitch in enumerate(notes):
        if pitch:
            parts.append((1.0, shaped(tone(length * 0.95, pitch, shape), [(0, 0), (0.004, 1), (length * 0.6, 0.6), (length * 0.95, 0)]), k * length))
    return low(mix(*parts), 5200)


# --- Stopwatch ---

def ticks(times):
    parts = []
    for k, at in enumerate(times):
        tick = resonate(noise(0.03, 1000 + k), 2600 if k % 2 == 0 else 1900, 160)
        parts.append((1.0, shaped(level(tick), [(0, 1), (0.006, 0.5), (0.03, 0)]), at))
    return mix(*parts)


def time_stops():
    slows = ticks([0.0, 0.09, 0.20, 0.34, 0.53, 0.80])
    sinks = shaped(tone(1.1, curve([(0, 620), (0.5, 210), (1.1, 48)]), "soft"), [(0, 0), (0.03, 0.8), (0.7, 0.7), (1.1, 0)])
    air = shaped(level(resonate(noise(1.1, 1020), curve([(0, 3400), (1.1, 240)]), 500)), [(0, 0), (0.1, 0.8), (1.1, 0)])
    save("time-stops", echo(mix((0.8, slows), (0.6, sinks), (0.35, air), (0.7, bell(0.8, 330, 5), 0.80)), 0.6, 0.30), 0.8)


def time_goes_on():
    rises = shaped(tone(0.55, curve([(0, 60), (0.55, 680)]), "soft"), [(0, 0), (0.4, 0.8), (0.55, 0)])
    air = shaped(level(resonate(noise(0.55, 1030), curve([(0, 260), (0.55, 3600)]), 500)), [(0, 0), (0.45, 1), (0.55, 0)])
    save("time-goes-on", echo(mix((0.8, rises), (0.45, air), (0.7, ticks([0.55, 0.62, 0.69]))), 0.3, 0.22), 0.8)


# --- The feast ---

def feast():
    # A growl out of an empty stomach, then two bites of the air. Fits into the moment before anybody may move.
    growl = throat(drive(level(buzz(0.75, curve([(0, 62), (0.35, 104), (0.75, 48)]), 1300, 0.14, 0.2, (0.03, 23))), 2.2), [(340, 120, 1.0), (760, 180, 0.6), (1900, 400, 0.2)])
    growl = shaped(level(growl), [(0, 0), (0.12, 0.8), (0.5, 1), (0.75, 0)])
    save("feast-begins", echo(mix((1.0, growl), (0.9, snap(1310, 1.0), 0.70), (1.0, snap(1320, 0.85), 0.90)), 0.35, 0.22), 0.8)
    # Everybody wakes up: a gong, and a burp from far away.
    burp = throat(level(buzz(0.42, curve([(0, 96), (0.15, 128), (0.42, 58)]), 1330, 0.25, 0.1)), [(430, 110, 1.0), (980, 180, 0.6)])
    save("feast-ends", echo(mix((0.7, bell(1.2, 196, 3)), (0.5, bell(1.0, 293, 4)), (0.9, shaped(level(burp), [(0, 0), (0.05, 1), (0.34, 0.9), (0.42, 0)]), 0.22)), 0.5, 0.25), 0.75)
    # Sugar between teeth.
    for k, seed in enumerate([1340, 1350, 1360], 1):
        crack = shaped(level(resonate(noise(0.05, seed), 1500 + 350 * k, 700)), [(0, 1), (0.012, 0.5), (0.05, 0)])
        save(f"munch-{k}", low(mix((1.0, crack), (0.8, crumbs(0.13, seed + 1, 7, 900, 3200, 0.018)), (0.6, thud(0.08, 190, 90, 40))), 5200), 0.42)
    # Fire goes up its nose.
    rises = shaped(tone(0.5, curve([(0, 180), (0.5, 940)]), "saw"), [(0, 0), (0.3, 0.6), (0.46, 1), (0.5, 0)])
    fire = shaped(level(resonate(noise(0.95, 1370), curve([(0, 300), (0.45, 2400), (0.95, 700)]), 900)), [(0, 0), (0.42, 0.5), (0.5, 1), (0.95, 0)])
    roar = throat(drive(level(buzz(0.5, curve([(0, 90), (0.2, 150), (0.5, 80)]), 1371, 0.12, 0.2)), 2.5), [(500, 150, 1.0), (1150, 220, 0.7)])
    save("chili", echo(mix((0.35, low(rises, 3000)), (0.8, fire), (0.9, shaped(level(roar), [(0, 0), (0.06, 1), (0.36, 0.8), (0.5, 0)]), 0.45)), 0.3, 0.2), 0.85)
    # A squeal that is cut short, and a gulp.
    squeal = shaped(tone(0.26, lambda t: 1250 + 900 * t + 190 * math.sin(2 * math.pi * 31 * t), "thin"), [(0, 0), (0.02, 1), (0.22, 0.9), (0.26, 0)])
    gulp = shaped(tone(0.22, curve([(0, 130), (0.10, 330), (0.22, 90)]), "soft"), [(0, 0), (0.03, 1), (0.16, 0.8), (0.22, 0)])
    save("imp-eaten", echo(mix((0.45, low(squeal, 4200)), (1.0, snap(1380, 0.9), 0.24), (0.9, gulp, 0.42)), 0.2, 0.15), 0.8)
    # Many small claws at once, and all the air goes out of it.
    claws = mix(*[(0.8, shaped(level(high(noise(0.07, 1390 + k), 1500 + 300 * k)), [(0, 0), (0.01, 1), (0.07, 0)]), 0.075 * k) for k in range(4)])
    air = shaped(level(resonate(noise(1.0, 1396), curve([(0, 1900), (1.0, 260)]), 420)), [(0, 0), (0.08, 1), (0.7, 0.5), (1.0, 0)])
    whine = shaped(tone(1.0, lambda t: 640 * (1 - 0.72 * t) + 60 * math.sin(2 * math.pi * 11 * t), "soft"), [(0, 0), (0.08, 0.8), (0.8, 0.6), (1.0, 0)])
    save("glutton-caught", echo(mix((0.9, claws), (0.6, air, 0.22), (0.6, whine, 0.22), (0.9, thud(0.4, 110, 40, 9), 1.05)), 0.4, 0.25), 0.85)


def snap(seed, loud):
    """Teeth that meet."""
    clack = shaped(level(resonate(noise(0.05, seed), 2100, 500)), [(0, 1), (0.008, 0.45), (0.05, 0)])
    return [v * loud for v in mix((1.0, clack), (0.8, thud(0.14, 230, 90, 26)), (0.35, bell(0.10, 1330, 45)))]


# --- Holes ---

def holes():
    for name, seed in [("cracks-1", 1100), ("cracks-2", 1140)]:
        split = shaped(level(mix((1, resonate(noise(0.12, seed), 620, 200)), (0.6, high(noise(0.12, seed + 1), 2000)))), [(0, 1), (0.02, 0.4), (0.12, 0)])
        save(name, echo(mix((0.8, split), (0.8, crumbs(0.35, seed + 2, 11, 500, 2300, 0.03))), 0.12, 0.10), 0.6)
    boom = thud(0.7, 120, 38, 6)
    slide = shaped(level(low(noise(1.0, 1180), curve([(0, 1500), (1.0, 220)]))), [(0, 0), (0.05, 1), (0.4, 0.5), (1.0, 0)])
    save("breaks", echo(mix((0.9, boom), (0.6, slide), (0.8, crumbs(0.8, 1190, 26, 300, 1700, 0.03))), 0.4, 0.25, 1500), 0.85)
    # Somebody gets further and further away.
    long = 1.15
    shout = mix((1, buzz(long, curve([(0, 330), (0.12, 390), (long, 135)]), 1200, 0.03, 0.2, (0.02, 6.5))), (0.2, noise(long, 1201)))
    shout = throat(shout, [(820, 140, 1.0), (1250, 200, 0.7), (2700, 380, 0.25)])
    far = low(shaped(drive(level(shout), 1.6), [(0, 0), (0.04, 1), (0.4, 0.6), (long, 0.04)]), curve([(0, 6000), (long, 500)]))
    save("fall", echo(mix((1, far), (0.5, thud(0.3, 90, 40, 12), long)), 0.5, 0.32, 1500), 0.8)


# --- The bunker buster ---

def buster():
    # A heavy thing is put down, clamps shut, and starts up.
    clamp = lambda at, pitch, loud: (loud, mix((0.8, bell(0.30, pitch, 22)), (0.7, shaped(level(high(noise(0.03, int(pitch)), 1800)), [(0, 1), (0.03, 0)]))), at)
    starts = shaped(low(buzz(0.42, curve([(0, 40), (0.42, 170)]), 1700, 0.05), 1600), [(0, 0), (0.1, 0.6), (0.36, 1), (0.42, 0)])
    save("buster-laid", echo(mix((1, thud(0.35, 150, 46, 12)), clamp(0.02, 420, 0.5), clamp(0.13, 610, 0.6), (0.7, level(starts), 0.14)), 0.15, 0.12, 1800), 0.8)
    # Hammers and grinds deeper and deeper, for as long as it takes. The end is there in case something holds it up.
    long = 3.3
    speed = curve([(0, 15), (1.5, 21), (long, 34)])
    beat, phase = [], 0.0
    for i in range(int(long * RATE)):
        phase = (phase + speed(i / RATE) / RATE) % 1.0
        beat.append(math.exp(-phase * 5.0))
    grind = mix((1, level(resonate(noise(long, 1710), curve([(0, 900), (long, 380)]), 420))), (0.8, level(low(noise(long, 1711), curve([(0, 1300), (long, 480)])))))
    blows = [v * b for v, b in zip(grind, beat)]
    motor = level(low(buzz(long, curve([(0, 85), (0.5, 128), (long, 176)]), 1712, 0.06, 0.1), 950))
    whine = tone(long, curve([(0, 420), (0.6, 760), (long, 1240)]), "soft")
    drill = mix((1.0, level(blows)), (0.38, motor), (0.07, whine))
    save("buster-drills", shaped(level(drill), [(0, 0), (0.05, 0.8), (long - 0.15, 1), (long, 0)]), 0.6)
    # The blast is below the ground: a blow in the stomach, and then everything comes down.
    long = 2.0
    blow = mix((1.0, thud(0.9, 95, 27, 4.0)), (0.6, thud(0.4, 190, 60, 10)))
    burst = shaped(level(low(noise(long, 1720), curve([(0, 2400), (0.12, 700), (long, 110)]))), [(0, 0), (0.012, 1), (0.25, 0.55), (long, 0)])
    slab = lambda at, seed, pitch: (0.55, shaped(level(resonate(noise(0.22, seed), pitch, 160)), [(0, 1), (0.04, 0.4), (0.22, 0)]), at)
    save("buster-blast", echo(mix((1.0, drive(blow, 1.8)), (0.9, burst), slab(0.24, 1721, 260), slab(0.42, 1722, 190), slab(0.66, 1723, 320), (0.7, crumbs(1.3, 1724, 34, 260, 1500, 0.15))), 0.6, 0.32, 900), 0.97)


# --- The alien ---

def alien():
    squelch = lambda seconds, seed, top: shaped(level(resonate(noise(seconds, seed), curve([(0, 300), (seconds * 0.4, top), (seconds, 260)]), 170)), [(0, 0), (0.03, 1), (seconds, 0)])
    save("egg-laid", echo(mix((0.9, squelch(0.28, 1300, 900)), (0.7, squelch(0.22, 1301, 600), 0.16), (0.6, thud(0.2, 130, 60, 16), 0.02)), 0.3, 0.2), 0.7)
    peel = mix(*[(0.6, squelch(0.16, 1310 + k, 700 + 260 * k), 0.10 * k) for k in range(5)])
    hiss = shaped(level(high(noise(0.5, 1320), 3000)), [(0, 0), (0.06, 1), (0.5, 0)])
    save("egg-hatches", echo(mix((0.9, peel), (0.4, hiss, 0.42), (0.6, crumbs(0.3, 1321, 8, 900, 3000))), 0.3, 0.2), 0.75)
    cry = lambda long, seed, pitch, rough: throat(mix((1, buzz(long, pitch, seed, rough)), (0.5, high(noise(long, seed + 1), 1800))), [(1150, 160, 1.0), (2300, 260, 0.9), (3700, 420, 0.5)])
    caught = shaped(drive(level(cry(0.5, 1330, curve([(0, 700), (0.1, 1250), (0.5, 820)]), 0.12)), 2.2), [(0, 0), (0.02, 1), (0.5, 0)])
    save("caught", echo(mix((0.8, caught), (0.8, squelch(0.25, 1332, 800), 0.10)), 0.2, 0.15), 0.8)
    long = 1.5
    born = shaped(drive(level(cry(long, 1340, curve([(0, 180), (0.35, 260), (0.6, 940), (1.0, 780), (long, 320)]), 0.16)), 2.8), [(0, 0), (0.1, 0.5), (0.5, 0.7), (0.65, 1), (1.1, 0.8), (long, 0)])
    burst = mix((1, squelch(0.4, 1343, 1200)), (0.9, thud(0.4, 150, 45, 9)))
    save("alien-born", echo(mix((1, born), (0.9, burst, 0.05)), 0.6, 0.30), 0.95)
    snap = lambda seed: shaped(level(resonate(noise(0.05, seed), 2500, 260)), [(0, 1), (0.006, 0.8), (0.05, 0)])
    for name, seed in [("alien-bites-1", 1350), ("alien-bites-2", 1370)]:
        hiss = shaped(level(high(noise(0.24, seed), 2500)), [(0, 0), (0.08, 1), (0.24, 0)])
        save(name, echo(mix((0.5, hiss), (1, snap(seed + 1), 0.13), (0.6, squelch(0.12, seed + 2, 1100), 0.14)), 0.12, 0.1), 0.75)
    hurt = shaped(drive(level(cry(0.4, 1380, curve([(0, 900), (0.05, 1500), (0.4, 600)]), 0.10)), 2.2), [(0, 0), (0.015, 1), (0.4, 0)])
    save("alien-hurt", echo(hurt, 0.2, 0.18), 0.7)
    long = 1.7
    dies = shaped(drive(level(cry(long, 1390, curve([(0, 1300), (0.3, 1050), (1.0, 520), (long, 130)]), 0.20)), 2.6), [(0, 0), (0.02, 1), (0.7, 0.8), (long, 0)])
    save("alien-dies", echo(mix((1, dies), (0.6, squelch(0.6, 1393, 700), 1.0), (0.7, thud(0.4, 100, 40, 9), 1.3)), 0.6, 0.3), 0.9)


# --- Firefighters ---

def firefighters():
    long = 0.75
    foam = mix((1, level(high(noise(long, 1400), 1400))), (0.6, level(resonate(noise(long, 1401), curve([(0, 1500), (long, 900)]), 900))))
    click = shaped(level(resonate(noise(0.03, 1402), 1700, 200)), [(0, 1), (0.03, 0)])
    save("spray", mix((0.7, shaped(foam, [(0, 0), (0.04, 1), (0.45, 0.8), (long, 0)])), (0.5, click)), 0.55)
    long = 2.6
    # Two notes in turn, softened as if from round a corner.
    horn = tone(long, lambda t: 466 if (t / 0.42) % 2 < 1 else 622, "square")
    horn = low(mix((1, horn), (0.5, tone(long, lambda t: 468 if (t / 0.42) % 2 < 1 else 625, "thin"))), curve([(0, 700), (0.8, 2600), (long, 600)]))
    save("siren", echo(shaped(level(horn), [(0, 0), (0.5, 0.9), (1.7, 1), (long, 0)]), 0.4, 0.25), 0.55)


# --- The others ---

def others():
    wail = tone(0.95, lambda t: 420 + 330 * math.sin(math.pi * min(t / 0.9, 1)) + 26 * math.sin(2 * math.pi * 7 * t))
    breath = level(resonate(noise(0.95, 1500), curve([(0, 700), (0.45, 1700), (0.95, 700)]), 260))
    laugh = mix(*[(0.8, shaped(tone(0.10, curve([(0, 760 - 60 * k), (0.10, 560 - 60 * k)]), "soft"), [(0, 0), (0.02, 1), (0.10, 0)]), 0.13 * k) for k in range(4)])
    ghost = shaped(mix((0.8, wail), (0.5, breath)), [(0, 0), (0.25, 1), (0.95, 0)])
    save("steal", echo(mix((0.8, ghost), (0.55, laugh, 0.62)), 0.5, 0.35), 0.75)
    drum = lambda at, k, top: (k, thud(0.3, top, 75, 13), at)
    rattle = [(0.35, shaped(level(high(noise(0.06, 1510 + k), 3500)), [(0, 0), (0.01, 1), (0.06, 0)]), 0.40 + 0.055 * k) for k in range(6)]
    save("mommet", echo(mix(drum(0, 1, 170), drum(0.17, 0.7, 210), drum(0.28, 0.9, 150), *rattle), 0.3, 0.2), 0.75)
    rip = shaped(level(resonate(high(noise(0.35, 1530), 900), curve([(0, 1200), (0.35, 3200)]), 900)), [(0, 0), (0.03, 0.7), (0.25, 1), (0.35, 0)])
    puff = shaped(level(low(noise(0.35, 1531), 700)), [(0, 0), (0.03, 1), (0.35, 0)])
    save("mommet-gone", echo(mix((0.8, rip), (0.8, puff, 0.26)), 0.2, 0.15), 0.7)
    for name, pitch in [("clank-1", 1180), ("clank-2", 980)]:
        hit = shaped(level(high(noise(0.02, int(pitch)), 2500)), [(0, 1), (0.02, 0)])
        save(name, mix((0.8, bell(0.55, pitch, 11)), (0.5, hit), (0.5, thud(0.15, 260, 120, 22))), 0.65)


# --- The graveyard ---

def moan(name, seed, base, long, loud=0.7):
    pitch = curve([(0, base * 0.85), (long * 0.3, base * 1.15), (long * 0.6, base * 1.02), (long, base * 0.66)])
    x = mix((1, buzz(long, pitch, seed, 0.13, 0.05, (0.03, 3.1))), (0.45, noise(long, seed + 1)))
    mouth = curve([(0, 330), (long * 0.35, 640), (long * 0.7, 520), (long, 300)])
    x = throat(x, [(mouth, 110, 1.0), (curve([(0, 850), (long * 0.4, 1080), (long, 760)]), 170, 0.6), (2350, 380, 0.15)])
    x = shaped(drive(level(x), 1.8), [(0, 0), (long * 0.25, 1), (long * 0.65, 0.8), (long, 0)])
    save(name, echo(x, 0.5, 0.28, 1600), loud)


def graveyard():
    long = 2.4
    # A bell far away, the earth, and somebody in it.
    earth = shaped(level(low(noise(long, 1600), 320)), [(0, 0), (0.6, 1), (1.6, 0.8), (long, 0)])
    groan = throat(buzz(1.8, curve([(0, 62), (0.9, 98), (1.8, 70)]), 1601, 0.15), [(curve([(0, 300), (1.0, 620), (1.8, 380)]), 120, 1.0), (980, 180, 0.5)])
    groan = shaped(drive(level(groan), 2.0), [(0, 0), (0.7, 1), (1.8, 0)])
    save("dead-rise", echo(mix((0.8, bell(long, 155, 1.5)), (0.7, earth), (0.8, groan, 0.5), (0.6, crumbs(1.4, 1602, 24, 250, 1300, 0.4))), 0.9, 0.35, 1400), 0.9)
    moan("moans-1", 1620, 92, 1.5)
    moan("moans-2", 1630, 78, 1.9)
    moan("moans-3", 1640, 110, 1.2)
    long = 0.9
    x = throat(mix((1, buzz(long, curve([(0, 140), (0.1, 165), (long, 48)]), 1650, 0.18)), (0.4, noise(long, 1651))), [(curve([(0, 700), (long, 300)]), 130, 1.0), (1100, 200, 0.5)])
    x = shaped(drive(level(x), 2.2), [(0, 0), (0.03, 1), (0.5, 0.6), (long, 0)])
    save("zombie-dies", echo(mix((0.9, x), (0.8, thud(0.35, 110, 45, 11), 0.62), (0.5, crumbs(0.3, 1652, 9, 500, 1600, 0.62))), 0.3, 0.22, 1700), 0.8)


time_stops()
time_goes_on()
feast()
holes()
buster()
alien()
firefighters()
others()
graveyard()
