"""Makes the sounds of the cove, the keep, the express, the valley, the toy room, the factory, the temple, the sky and the carnival, in assets/sounds/saga. Needs nothing but Python."""
import math, random
from sound_kit import RATE, buzz, curve, drive, echo, high, into, level, low, mix, noise, resonate, shaped, throat

save = into("saga")


def tone(seconds, pitch, overtones=((1, 1.0),)):
    pitch = pitch if callable(pitch) else (lambda _, p=pitch: p)
    out, phase = [], 0.0
    for i in range(int(seconds * RATE)):
        phase += pitch(i / RATE) / RATE
        out.append(sum(k * math.sin(2 * math.pi * phase * n) for n, k in overtones))
    return out


def dies_down(x, speed):
    return [v * math.exp(-i / RATE * speed) for i, v in enumerate(x)]


def bell(seconds, pitch, speed, bright=1.0):
    return mix(*[(k, dies_down(tone(seconds, pitch * r), speed * (0.6 + r * 0.4))) for r, k in [(1, 1.0), (2.0, 0.45 * bright), (2.76, 0.35 * bright), (5.4, 0.2 * bright)]])


def thud(seconds, top, bottom, speed):
    return dies_down(tone(seconds, lambda t: bottom + (top - bottom) * math.exp(-t * 20)), speed)


def rubble(seconds, seed, count, lowest=220, highest=1300):
    dice, parts = random.Random(seed), []
    for k in range(count):
        at = dice.random() ** 1.5 * seconds
        bit = resonate(noise(0.05, seed + 10 + k), dice.uniform(lowest, highest), 170)
        parts.append((dice.uniform(0.25, 1.0) * math.exp(-at * 1.2), shaped(level(bit), [(0, 1), (0.012, 0.5), (0.05, 0)]), at))
    return mix(*parts)


def horn(seconds, pitch):
    x = tone(seconds, lambda t: pitch * (1 + 0.004 * math.sin(2 * math.pi * 5.2 * t) * min(1, t * 2)), [(n, 1 / n ** 1.1) for n in range(1, 9)])
    x = low(x, curve([(0, 500), (0.07, 3200), (seconds * 0.6, 2200), (seconds, 700)]))
    return shaped(level(x), [(0, 0), (0.03, 1), (seconds * 0.75, 0.75), (seconds, 0)])


def tune(notes, voice):
    """Notes are (start, seconds, pitch...)."""
    return mix(*[(1 / len(p) ** 0.5, voice(s, f), at) for at, s, *p in notes for f in p])


def roar(seconds, seed, top, bottom, open_=1.0):
    pitch = curve([(0, top * 0.6), (seconds * 0.22, top), (seconds * 0.6, top * 0.82), (seconds, bottom)])
    cords = mix((1, buzz(seconds, pitch, seed, 0.30)), (0.8, buzz(seconds, lambda t: pitch(t) * 0.503, seed + 1, 0.35)), (0.55, noise(seconds, seed + 2)))
    mouth = curve([(0, 260), (seconds * 0.25, 720 * open_), (seconds * 0.6, 600 * open_), (seconds, 280)])
    x = throat(cords, [(mouth, 130, 1.0), (lambda t: mouth(t) * 1.9, 210, 0.7), (2500, 500, 0.22)])
    return shaped(drive(mix((1, level(x)), (0.45, tone(seconds, lambda t: pitch(t) * 0.5))), 2.4), [(0, 0), (seconds * 0.10, 1), (seconds * 0.65, 0.85), (seconds, 0)])


def voice(seconds, seed, pitches, mouths, rough=0.12):
    """Somebody says something that has no words."""
    pitch, mouth = curve(pitches), curve(mouths)
    cords = mix((1, buzz(seconds, pitch, seed, rough)), (0.18, noise(seconds, seed + 1)))
    x = throat(cords, [(mouth, 90, 1.0), (lambda t: 900 + mouth(t) * 0.9, 130, 0.6), (2600, 260, 0.3)])
    return shaped(level(x), [(0, 0), (0.02, 1), (seconds * 0.6, 0.8), (seconds, 0)])


def rush(seconds, seed, cut, shape):
    return shaped(level(low(noise(seconds, seed), curve(cut))), shape)


def boom(seconds, seed, deep=46, crack=1.0):
    return mix((1.0, drive(thud(seconds, 210, deep, 4.5 / seconds), 1.8)), (0.8, dies_down(level(low(noise(seconds, seed), curve([(0, 5200), (0.10, 1400), (seconds, 160)]))), 5.5 / seconds)), (0.6 * crack, dies_down(noise(0.05, seed + 1), 70)))


def crack(seconds, seed):
    """Lightning, close by."""
    dice, parts = random.Random(seed), []
    for k in range(9):
        parts.append((dice.uniform(0.4, 1), dies_down(high(noise(0.09, seed + k), 1500), dice.uniform(30, 70)), 0.018 * k + dice.uniform(0, 0.012)))
    return mix((1.0, level(mix(*parts))), (0.9, boom(seconds, seed + 30, 38)), (0.35, shaped(resonate(noise(0.4, seed + 40), lambda t: 5200 - 9000 * t, 500), [(0, 1), (0.4, 0)])))


def shot(seed, deep):
    return mix((1, dies_down(noise(0.35, seed), 22)), (0.9, drive(thud(0.35, 320, deep, 14), 2)), (0.5, dies_down(low(noise(0.6, seed + 1), 900), 7)))


def clink(seconds, pitch, seed):
    dice = random.Random(seed)
    return mix(*[(dice.uniform(0.3, 1), dies_down(tone(seconds, pitch * r * dice.uniform(0.98, 1.02)), dice.uniform(18, 34))) for r in (1, 1.52, 2.27, 3.4, 4.1)])


def bones(seconds, seed, count, late=1.0):
    dice, parts = random.Random(seed), []
    for k in range(count):
        at = dice.random() ** late * seconds
        pitch = dice.uniform(700, 2100)
        parts.append((dice.uniform(0.3, 1), dies_down(mix((1, tone(0.07, pitch)), (0.5, tone(0.07, pitch * 2.7)), (0.3, noise(0.07, seed + k))), 75), at))
    return mix(*parts)


# --- The cove ---
save("cannon-far", echo(mix((1, low(boom(1.0, 500, 40, 0.3), 700)), (0.35, resonate(rush(1.1, 503, [(0, 900), (1.1, 3000)], [(0, 0), (0.5, 0.2), (1.05, 1), (1.1, 0)]), lambda t: 1500 - 800 * t, 260), 0.15)), 0.7, 0.35, 1200), 0.75)
save("tentacle-rises", mix((1, shaped(resonate(noise(1.0, 510), lambda t: 180 + 260 * t + 60 * math.sin(t * 40), 140), [(0, 0), (0.3, 1), (1.0, 0)])), (0.7, rush(1.0, 512, [(0, 300), (0.5, 2400), (1, 600)], [(0, 0), (0.4, 1), (1, 0)])), (0.3, roar(1.0, 513, 70, 48, 0.6))), 0.65)
save("tentacle-slams", mix((1, boom(0.8, 520, 50, 0.4)), (0.8, rush(0.9, 521, [(0, 5000), (0.3, 2500), (0.9, 700)], [(0, 0.2), (0.05, 1), (0.9, 0)])), (0.4, rubble(0.6, 522, 14))), 0.8)
for i, seed in enumerate((530, 540)):
    save(f"foes-come-{i + 1}", echo(tune([(0.0, 0.32, 196, 233.1), (0.30, 0.32, 196, 233.1), (0.60, 0.9, 185, 277.2)] if i == 0 else [(0.0, 0.2, 220), (0.2, 0.2, 220), (0.4, 0.95, 207.7, 311.1)], horn), 0.5, 0.3), 0.6)
for i in range(3):
    top = (165, 140, 190)[i]
    save(f"grunt-{i + 1}", voice(0.28, 550 + i * 5, [(0, top), (0.08, top * 1.25), (0.28, top * 0.7)], [(0, 420), (0.1, 760), (0.28, 380)]), 0.5)
for i in range(2):
    top = (180, 150)[i]
    save(f"falls-{i + 1}", mix((1, voice(0.75, 570 + i * 5, [(0, top), (0.12, top * 1.5), (0.75, top * 0.5)], [(0, 500), (0.15, 900), (0.75, 350)], 0.2)), (0.6, thud(0.25, 160, 60, 16), 0.6)), 0.55)
    save(f"slash-{i + 1}", mix((1, shaped(resonate(noise(0.22, 580 + i), lambda t: 1800 + 9000 * t, 900), [(0, 0), (0.09, 1), (0.22, 0)])), (0.5, clink(0.4, 1900 + 300 * i, 583 + i), 0.10)), 0.45)
save("gun-aims", mix((1, clink(0.12, 1300, 590)), (0.8, clink(0.14, 900, 591), 0.13)), 0.4)
save("gun-fires", mix((1, shot(595, 85)), (0.3, clink(0.2, 700, 597), 0.0)), 0.7)
save("hand-cannon", echo(mix((1, boom(0.9, 600, 44)), (0.4, clink(0.5, 420, 601))), 0.4, 0.25, 1800), 0.9)

# --- The keep ---
save("rock-cracks", mix((1, rubble(0.9, 610, 26, 300, 2600)), (0.5, dies_down(low(noise(0.9, 611), 300), 3))), 0.55)
save("rock-falls", mix((1, boom(0.9, 620, 42, 0.8)), (0.7, rubble(0.9, 621, 34, 160, 1100))), 0.85)
save("breathes-in", mix((1, shaped(level(resonate(noise(1.5, 630), lambda t: 260 + 520 * t, 320)), [(0, 0), (1.35, 1), (1.5, 0)])), (0.5, roar(1.5, 631, 62, 80, 0.5))), 0.6)
save("breathes", mix((1, rush(1.9, 640, [(0, 900), (0.2, 3600), (1.2, 2400), (1.9, 300)], [(0, 0), (0.12, 1), (1.2, 0.85), (1.9, 0)])), (0.8, drive(low(noise(1.9, 641), 160), 6)), (0.7, roar(1.7, 642, 118, 60, 1.2))), 0.9)
save("dragon-hurt", echo(roar(1.5, 650, 210, 88, 1.5), 0.6, 0.3, 2200), 0.85)
save("dragon-dies", echo(mix((1, roar(3.0, 660, 190, 34, 1.3)), (0.9, boom(1.8, 664, 34), 2.5), (0.5, rubble(1.4, 665, 40), 2.55), (0.7, tune([(0, 0.5, 293.7, 349.2), (0.5, 0.5, 349.2, 440), (1.0, 1.8, 440, 587.3, 293.7)], horn), 3.4)), 0.9, 0.3, 2200), 0.9)
for i in range(2):
    save(f"bones-hurt-{i + 1}", bones(0.22, 670 + 20 * i, 7), 0.5)
save("bones-fall", mix((1, bones(0.7, 710, 30, 1.6)), (0.4, thud(0.2, 140, 70, 18))), 0.6)
save("bones-rise", mix((1, bones(0.9, 750, 34, 0.55)), (0.35, shaped(resonate(noise(0.9, 790), lambda t: 300 + 700 * t, 120), [(0, 0), (0.8, 1), (0.9, 0)]))), 0.5)
save("whelp-hurt", voice(0.24, 800, [(0, 620), (0.08, 980), (0.24, 520)], [(0, 900), (0.1, 1500), (0.24, 800)], 0.2), 0.45)
save("whelp-dies", voice(0.7, 805, [(0, 700), (0.12, 1150), (0.7, 240)], [(0, 1000), (0.2, 1600), (0.7, 500)], 0.3), 0.5)
save("whelp-spits", mix((1, rush(0.45, 810, [(0, 1200), (0.1, 4200), (0.45, 700)], [(0, 0), (0.06, 1), (0.45, 0)])), (0.5, voice(0.3, 811, [(0, 480), (0.3, 330)], [(0, 800), (0.3, 1100)], 0.3))), 0.5)
save("thunder", echo(crack(1.3, 820), 0.7, 0.25, 3000), 0.95)

# --- The express ---
whistle = [622.3, 740, 932.3, 1108.7]
save("train-whistles", echo(mix(*[(0.3, shaped(tone(1.5, lambda t, p=p: p * (0.94 + 0.06 * min(1, t * 9)) * (1 + 0.004 * math.sin(38 * t)), ((1, 1), (2, 0.35), (3, 0.12))), [(0, 0), (0.07, 1), (0.42, 0.9), (0.5, 0.05), (0.6, 0.95), (1.25, 0.9), (1.5, 0)])) for p in whistle], (0.22, shaped(high(noise(1.5, 830), 2500), [(0, 0), (0.07, 1), (0.42, 0.9), (0.5, 0.05), (0.6, 0.95), (1.25, 0.9), (1.5, 0)]))), 0.6, 0.3, 2600), 0.55)
save("gantry", mix((1, rush(0.9, 840, [(0, 300), (0.4, 3400), (0.9, 250)], [(0, 0), (0.38, 1), (0.9, 0)])), (0.6, shaped(tone(0.9, lambda t: 120 - 50 * t), [(0, 0), (0.4, 1), (0.9, 0)]))), 0.85)
save("brakes", echo(mix((0.7, shaped(tone(3.2, lambda t: 2350 - 160 * t + 14 * math.sin(90 * t), ((1, 1), (1.51, 0.6), (2.02, 0.3))), [(0, 0), (0.3, 1), (2.4, 0.8), (3.2, 0)])), (0.6, rush(3.2, 850, [(0, 5000), (2.4, 2600), (3.2, 300)], [(0, 0), (0.25, 1), (2.2, 0.7), (3.2, 0)])), (0.9, shaped(drive(low(noise(3.2, 851), 120), 5), [(0, 0.2), (0.4, 1), (3.2, 0)]))), 0.4, 0.2), 0.7)
save("time-runs-out", mix(*[(1 - 0.0 * k, bell(0.5, 880, 9), 0.25 * k) for k in range(6)]), 0.55)
save("revolver", echo(shot(860, 110), 0.35, 0.22, 2600), 0.75)
save("revolver-loads", mix(*[(0.6, clink(0.10, 1500 + 90 * k, 870 + k), 0.16 * k) for k in range(6)], (1, clink(0.2, 760, 880), 1.05)), 0.4)

# --- The valley ---
def screech(seconds, seed, pitches, rough=0.35):
    """A small dinosaur: a hoarse bird with a large mouth."""
    pitch = curve(pitches)
    cords = mix((1, buzz(seconds, pitch, seed, rough)), (0.5, buzz(seconds, lambda t: pitch(t) * 1.013, seed + 1, rough)), (0.35, noise(seconds, seed + 2)))
    x = throat(cords, [(lambda t: pitch(t) * 1.7, 260, 1.0), (2900, 420, 0.8), (4300, 700, 0.35)])
    # It rattles.
    x = [v * (0.72 + 0.28 * math.sin(2 * math.pi * 31 * i / RATE)) for i, v in enumerate(level(x))]
    return shaped(drive(x, 1.6), [(0, 0), (0.02, 1), (seconds * 0.6, 0.8), (seconds, 0)])


def bellow(seconds, seed, top, bottom):
    """A large one: something very deep, with the scream of something else on top of it."""
    pitch = curve([(0, top * 0.55), (seconds * 0.15, top), (seconds * 0.55, top * 0.9), (seconds, bottom)])
    scream = shaped(level(resonate(noise(seconds, seed + 7), lambda t: pitch(t) * 9.5, 420)), [(0, 0), (seconds * 0.15, 1), (seconds * 0.5, 0.5), (seconds, 0)])
    return mix((1, roar(seconds, seed, top, bottom, 1.35)), (0.7, roar(seconds, seed + 20, top * 0.47, bottom * 0.6, 0.8)), (0.35, scream))


def tread(seconds, seed, deep):
    return mix((1, drive(thud(seconds, 120, deep, 5 / seconds), 2.2)), (0.5, low(rubble(seconds * 0.8, seed, 18, 90, 500), 900)), (0.5, dies_down(low(noise(seconds, seed + 60), 160), 6 / seconds)))


save("raptors-call", echo(mix((1, screech(0.5, 1000, [(0, 700), (0.12, 1150), (0.35, 980), (0.5, 620)])), (0.6, screech(0.45, 1005, [(0, 620), (0.1, 980), (0.45, 560)]), 0.55), (0.35, screech(0.4, 1010, [(0, 800), (0.1, 1250), (0.4, 700)]), 0.95)), 0.7, 0.4, 2800), 0.55)
save("raptor-leaps", mix((1, screech(0.45, 1015, [(0, 560), (0.3, 1300), (0.45, 1100)])), (0.5, rush(0.5, 1018, [(0, 500), (0.3, 3000), (0.5, 900)], [(0, 0), (0.3, 1), (0.5, 0)]))), 0.5)
save("raptor-hurt", screech(0.22, 1020, [(0, 900), (0.06, 1350), (0.22, 800)]), 0.45)
save("raptor-dies", mix((1, screech(0.8, 1025, [(0, 1050), (0.12, 1300), (0.8, 260)], 0.5)), (0.7, thud(0.3, 130, 55, 14), 0.62)), 0.5)
save("spits", mix((1, shaped(resonate(noise(0.30, 1030), lambda t: 900 + 5200 * t, 700), [(0, 0), (0.04, 1), (0.30, 0)])), (0.7, dies_down(tone(0.12, lambda t: 420 - 1800 * t), 24)), (0.5, screech(0.25, 1031, [(0, 1100), (0.25, 700)]))), 0.45)
save("nest-hurt", mix((1, dies_down(high(noise(0.12, 1035), 1800), 34)), (0.8, dies_down(resonate(noise(0.2, 1036), 1300, 300), 26), 0.02), (0.5, rubble(0.25, 1037, 9, 900, 3000))), 0.4)
save("nest-lost", echo(mix((1, tune([(0, 0.4, 392, 466.2), (0.4, 0.4, 369.9, 440), (0.8, 0.4, 349.2, 415.3), (1.2, 1.4, 233.1, 277.2, 329.6)], horn)), (0.6, rubble(0.8, 1040, 24, 900, 3200))), 0.6, 0.3), 0.6)
for i in range(2):
    save(f"rex-steps-{i + 1}", tread(0.9, 1050 + 10 * i, (31, 27)[i]), 0.8)
save("rex-roars", echo(bellow(2.4, 1070, 165, 44), 0.8, 0.3, 2000), 0.95)
save("rex-bites", mix((1, boom(0.35, 1100, 60, 1.0)), (0.8, clink(0.16, 480, 1101)), (0.6, roar(0.6, 1102, 130, 60, 0.8), 0.05)), 0.8)
save("beast-snarls", mix((1, roar(0.9, 1110, 88, 58, 0.7)), (0.3, rush(0.9, 1113, [(0, 700), (0.5, 2400), (0.9, 500)], [(0, 0), (0.6, 1), (0.9, 0)]))), 0.6)
save("beast-runs", mix((0.8, bellow(1.0, 1120, 140, 70)), *[(0.9, tread(0.4, 1150 + 9 * k, 34), 0.19 * k) for k in range(5)]), 0.85)
save("beast-crashes", echo(mix((1, boom(1.0, 1200, 36, 1.0)), (0.8, rubble(1.2, 1201, 44, 140, 1500)), (0.4, roar(0.8, 1202, 120, 50, 0.9), 0.15)), 0.5, 0.25, 2400), 0.95)
save("beast-hurt", bellow(0.8, 1210, 200, 90), 0.75)
save("beast-dies", echo(mix((1, bellow(2.6, 1220, 170, 30)), (1.0, boom(1.6, 1250, 30), 2.2), (0.5, rubble(1.4, 1251, 36, 120, 900), 2.25), (0.7, tune([(0, 0.4, 293.7, 370), (0.4, 0.4, 392, 493.9), (0.8, 2.0, 440, 587.3, 740)], horn), 3.2)), 0.9, 0.3, 2200), 0.9)
save("lava-falls", shaped(resonate(noise(1.1, 1260), lambda t: 2400 - 1700 * t, 300), [(0, 0), (0.9, 1), (1.1, 0.2)]), 0.4)
save("lava-lands", mix((1, boom(0.7, 1265, 48, 0.8)), (0.6, shaped(high(noise(1.0, 1267), 3000), [(0, 0), (0.05, 1), (1.0, 0)]))), 0.75)
save("boomerang", shaped([v * (0.35 + 0.65 * max(0, math.sin(2 * math.pi * 11 * i / RATE)) ** 2) for i, v in enumerate(level(resonate(noise(0.8, 1270), lambda t: 700 + 500 * math.sin(4 * t), 260)))], [(0, 0), (0.06, 1), (0.6, 0.7), (0.8, 0)]), 0.45)

# --- The toy room ---
def spring(seconds, pitch, speed=26, deep=0.35):
    """Something that has been let go, and swings."""
    x = tone(seconds, lambda t: pitch * (1 + deep * math.exp(-t * 3) * math.sin(2 * math.pi * speed * t * (1 - 0.25 * t))), [(1, 1.0), (2.02, 0.5), (3.4, 0.35), (5.1, 0.2)])
    return dies_down(x, 3.2 / seconds)


def ratchet(seconds, seed, count, pitch=1900):
    return mix(*[(0.6 + 0.4 * (k % 2), dies_down(mix((1, tone(0.03, pitch * (1 + 0.015 * k))), (0.7, noise(0.03, seed + k))), 160), seconds * k / count) for k in range(count)])


def toy_horn(seconds, pitch):
    """A horn out of tin: thin, and a little out of tune."""
    x = tone(seconds, lambda t: pitch * (1 + 0.006 * math.sin(2 * math.pi * 6 * t)), [(1, 0.5), (2, 1.0), (3, 0.9), (4, 0.6), (5, 0.5), (7, 0.25)])
    return shaped(high(level(x), 400), [(0, 0), (0.015, 1), (seconds * 0.8, 0.8), (seconds, 0)])


def squeak(seconds, seed, pitches):
    pitch = curve(pitches)
    return shaped(mix((1, tone(seconds, pitch, [(1, 1.0), (2, 0.25)])), (0.12, noise(seconds, seed))), [(0, 0), (0.012, 1), (seconds * 0.7, 0.7), (seconds, 0)])


def whistle(seconds, pitch):
    """Of a toy train: three small pipes."""
    x = mix(*[(1, tone(seconds, lambda t, r=r: pitch * r * (1 - 0.05 * math.exp(-t * 30)), [(1, 1.0), (2, 0.3), (3, 0.12)])) for r in (1, 1.26, 1.5)], (0.35, resonate(noise(seconds, 1301), pitch * 2, 900)))
    return shaped(level(x), [(0, 0), (0.03, 1), (seconds * 0.85, 0.9), (seconds, 0)])


def meow(seconds, seed, pitches):
    return voice(seconds, seed, pitches, [(0, 420), (seconds * 0.35, 1250), (seconds * 0.7, 900), (seconds, 380)], 0.18)


save("key-pressed", mix((1, thud(0.16, 260, 95, 26)), (0.7, clink(0.10, 1500, 1300)), (0.5, dies_down(high(noise(0.05, 1302), 2200), 90)), (0.8, bell(0.5, 880, 9, 0.6), 0.02)), 0.5)
save("word-typed", echo(mix((1, tune([(0, 0.5, 523.3), (0.09, 0.5, 659.3), (0.18, 0.5, 784), (0.27, 1.2, 1046.5, 784)], lambda s, f: bell(s, f, 4, 0.8))), (0.6, bell(1.3, 2093, 4, 1.0), 0.36)), 0.5, 0.25, 4000), 0.6)
save("cat-growls", mix((1, meow(1.1, 1310, [(0, 190), (0.4, 150), (0.8, 210), (1.1, 330)])), (0.7, roar(1.1, 1312, 74, 62, 0.8)), (0.4, shaped(resonate(noise(1.1, 1315), lambda t: 3200 + 900 * t, 1200), [(0, 0), (0.7, 0.3), (1.0, 1), (1.1, 0)]))), 0.65)
save("cat-slams", mix((1, boom(0.7, 1320, 44, 0.6)), (0.5, rubble(0.6, 1321, 18, 300, 2400)), (0.45, shaped(resonate(noise(0.4, 1322), lambda t: 4200 - 5000 * t, 900), [(0, 1), (0.4, 0)]))), 0.85)
for i in range(2):
    save(f"toys-come-{i + 1}", echo(tune([(0, 0.13, 784), (0.14, 0.07, 784), (0.21, 0.07, 784), (0.28, 0.5, (1046.5, 932.3)[i])], toy_horn), 0.35, 0.2), 0.42)
save("cork-pops", mix((1, dies_down(tone(0.12, lambda t: 380 + 2600 * t), 26)), (0.7, dies_down(noise(0.04, 1330), 110)), (0.4, spring(0.3, 420, 34), 0.02)), 0.5)
for i in range(2):
    save(f"tin-hurt-{i + 1}", mix((1, clink(0.22, (820, 690)[i], 1335 + i)), (0.6, dies_down(resonate(noise(0.1, 1337 + i), 1400, 400), 40))), 0.45)
save("tin-dies", mix((1, clink(0.4, 620, 1340)), (0.8, clink(0.4, 900, 1341), 0.12), (0.7, clink(0.3, 1250, 1342), 0.21), (0.6, spring(0.7, 330, 22), 0.08), (0.5, clink(0.3, 700, 1343), 0.42)), 0.5)
save("mouse-squeaks", mix((1, squeak(0.10, 1350, [(0, 2300), (0.05, 3300), (0.10, 2700)])), (0.8, squeak(0.14, 1351, [(0, 2500), (0.05, 3600), (0.14, 2200)]), 0.13)), 0.32)
save("mouse-winds", ratchet(1.2, 1355, 22), 0.32)
save("mouse-dies", mix((1, squeak(0.5, 1360, [(0, 3200), (0.1, 3500), (0.5, 900)])), (0.6, spring(0.6, 520, 30), 0.15), (0.6, clink(0.25, 1500, 1361), 0.25), (0.5, clink(0.2, 1900, 1362), 0.38)), 0.42)
save("piece-found", echo(mix((1, dies_down(mix((1, tone(0.05, 1200)), (0.8, noise(0.05, 1370))), 80)), (0.9, tune([(0.05, 0.6, 659.3), (0.14, 0.6, 880), (0.23, 1.0, 1318.5, 880)], lambda s, f: bell(s, f, 5, 0.7)))), 0.5, 0.25, 4000), 0.6)
save("toy-train-whistles", echo(mix((1, whistle(0.22, 880)), (1, whistle(0.55, 880), 0.32)), 0.4, 0.25, 3000), 0.45)
save("toy-train-rolls", mix(*[(1.0 if k % 4 < 2 else 0.6, dies_down(mix((1, thud(0.09, 300, 160, 40)), (0.8, resonate(noise(0.09, 1380 + k), 1700, 500))), 38), 0.155 * (k // 2) + 0.055 * (k % 2)) for k in range(8)]), 0.35)
save("toy-train-hits", mix((1, boom(0.35, 1390, 85, 0.8)), (0.8, clink(0.35, 560, 1391)), (0.5, clink(0.3, 980, 1392), 0.09)), 0.75)
save("jack-rattles", mix((1, ratchet(1.0, 1400, 16, 1100)), (0.8, bones(1.0, 1420, 22)), (0.5, tune([(0, 0.2, 783.9), (0.25, 0.2, 622.3), (0.5, 0.2, 523.3), (0.75, 0.25, 783.9)], lambda s, f: bell(s, f, 9, 1.0)))), 0.45)
def giggle(seed, pitches, step):
    return mix(*[(1, voice(step * 0.8, seed + 2 * k, [(0, p * 0.9), (step * 0.3, p * 1.15), (step * 0.8, p * 0.8)], [(0, 700), (step * 0.4, 1150), (step * 0.8, 600)], 0.2), step * k) for k, p in enumerate(pitches)])
save("jack-pops", echo(mix((1, boom(0.4, 1440, 70, 1.0)), (1.0, spring(1.1, 180, 15, 0.5), 0.03), (0.8, giggle(1445, (420, 520, 470, 560, 430), 0.16), 0.35)), 0.4, 0.25, 3000), 0.75)
save("jack-aims", mix((1, ratchet(0.75, 1460, 14, 800)), (0.6, shaped(tone(0.8, lambda t: 140 + 260 * t * t, [(1, 1), (2, 0.6), (3, 0.4)]), [(0, 0), (0.7, 1), (0.8, 0)]))), 0.45)
save("jack-punches", mix((0.8, rush(0.35, 1470, [(0, 700), (0.12, 3600), (0.35, 900)], [(0, 0), (0.08, 1), (0.35, 0)])), (0.9, spring(0.9, 150, 19, 0.55)), (1, boom(0.4, 1471, 62, 0.7), 0.16)), 0.75)
save("jack-hurt", mix((1, voice(0.35, 1480, [(0, 480), (0.08, 760), (0.35, 330)], [(0, 700), (0.12, 1300), (0.35, 500)], 0.25)), (0.5, spring(0.45, 260, 24))), 0.55)
save("jack-dies", echo(mix((1, voice(1.1, 1490, [(0, 520), (0.15, 820), (1.1, 140)], [(0, 700), (0.2, 1300), (1.1, 350)], 0.25)), (0.9, spring(1.6, 210, 12, 0.6), 0.5), (0.8, boom(0.6, 1492, 50), 1.1), (0.6, clink(0.4, 900, 1493), 1.3), (0.8, tune([(0, 0.2, 523.3), (0.2, 0.2, 659.3), (0.4, 0.2, 784), (0.6, 0.2, 659.3), (0.8, 1.6, 784, 1046.5, 1318.5)], lambda s, f: bell(s, f, 3, 0.8)), 1.8)), 0.6, 0.3, 3000), 0.8)
save("ball-flies", shaped(tone(0.9, lambda t: 1500 - 1100 * t, [(1, 1.0), (2, 0.2)]), [(0, 0), (0.1, 0.7), (0.8, 1), (0.9, 0)]), 0.25)
save("ball-lands", mix((1, dies_down(tone(0.6, lambda t: 120 + 160 * math.exp(-t * 16), [(1, 1.0), (2, 0.4), (3.3, 0.25)]), 9)), (0.4, dies_down(noise(0.1, 1500), 60)), (0.6, dies_down(tone(0.4, lambda t: 140 + 120 * math.exp(-t * 16), [(1, 1.0), (2, 0.4)]), 12), 0.42)), 0.7)
save("bubble-blown", mix(*[(1, dies_down(tone(0.10, lambda t, f=f: f * (1 + 6 * t)), 26), at) for at, f in [(0, 420), (0.06, 560), (0.11, 700), (0.17, 900), (0.21, 1150)]], (0.25, rush(0.4, 1510, [(0, 1500), (0.4, 3500)], [(0, 0), (0.1, 1), (0.4, 0)]))), 0.42)
save("bubble-pops", mix((1, dies_down(tone(0.08, lambda t: 900 + 9000 * t), 45)), (0.6, dies_down(high(noise(0.05, 1520), 3000), 90)), *[(0.35, dies_down(tone(0.05, 1500 + 400 * k), 60), 0.05 + 0.035 * k) for k in range(4)]), 0.4)

# --- The robot factory ---
def hum(seconds, pitch, rough=0.0, seed=0):
    """Electricity: a deep tone with all its overtones."""
    x = tone(seconds, pitch, [(n, 1 / n) for n in (1, 2, 3, 4, 5, 7, 9)])
    return mix((1, level(x)), (rough, noise(seconds, seed))) if rough else level(x)


def crackle(seconds, seed, count, bright=3000):
    dice = random.Random(seed)
    return mix(*[(dice.uniform(0.3, 1.0), dies_down(high(noise(0.03, seed + 7 + k), bright), dice.uniform(90, 260)), dice.random() * seconds) for k in range(count)])


def motor(seconds, pitches, seed):
    """An electric motor that speeds up or slows down."""
    pitch = curve(pitches)
    return shaped(mix((1, level(low(tone(seconds, pitch, [(1, 1.0), (2, 0.7), (3, 0.5), (6, 0.35), (9, 0.2)]), 3200))), (0.25, resonate(noise(seconds, seed), lambda t: pitch(t) * 6, 500))), [(0, 0), (0.04, 1), (seconds * 0.85, 0.9), (seconds, 0)])


def beeps(notes, bright=0.5):
    """What a robot says."""
    return mix(*[(1, shaped(tone(s, f, [(1, 1.0), (3, 0.33 * bright), (5, 0.2 * bright), (7, 0.14 * bright)]), [(0, 0), (0.004, 1), (s * 0.8, 0.9), (s, 0)]), at) for at, s, f in notes])


def hiss(seconds, seed, cut=(2500, 6500)):
    return shaped(level(high(noise(seconds, seed), curve([(0, cut[0]), (seconds, cut[1])]))), [(0, 0), (0.03, 1), (seconds * 0.4, 0.7), (seconds, 0)])


for i in range(2):
    save(f"robots-come-{i + 1}", echo(mix((1, beeps([(0, 0.09, 440), (0.11, 0.09, (440, 660)[i]), (0.22, 0.09, 330), (0.35, 0.28, (880, 220)[i])])), (0.5, motor(0.9, [(0, 60), (0.9, 190)], 1600 + i)), (0.6, clink(0.2, 420, 1603 + i), 0.05)), 0.4, 0.25, 3000), 0.45)
    save(f"robot-hurt-{i + 1}", mix((1, clink(0.25, (520, 640)[i], 1610 + i)), (0.7, crackle(0.25, 1612 + 40 * i, 9)), (0.5, beeps([(0.02, 0.06, 1200), (0.09, 0.10, (700, 900)[i])]))), 0.45)
    save(f"robot-dies-{i + 1}", mix((1, motor(0.8, [(0, (520, 430)[i]), (0.8, 40)], 1700 + i)), (0.9, boom(0.45, 1702 + i, 70, 1.0), 0.05), (0.6, crackle(0.8, 1710 + 40 * i, 24)), (0.6, clink(0.35, 480, 1705 + i), 0.35), (0.5, clink(0.3, 760, 1707 + i), 0.52)), 0.6)
save("saw-turns", mix((1, motor(0.55, [(0, 210), (0.15, 380), (0.55, 300)], 1720)), (0.35, resonate(noise(0.55, 1721), 5200, 900))), 0.3)
save("saw-cuts", shaped(mix((1, level(resonate(noise(0.6, 1725), lambda t: 3400 + 900 * math.sin(60 * t), 500))), (0.8, motor(0.6, [(0, 520), (0.2, 300), (0.6, 430)], 1726)), (0.5, crackle(0.6, 1727, 18))), [(0, 0), (0.03, 1), (0.45, 0.9), (0.6, 0)]), 0.6)
save("drone-zaps", mix((1, dies_down(tone(0.3, lambda t: 300 + 2600 * math.exp(-t * 14), [(1, 1.0), (2, 0.6), (3, 0.5)]), 11)), (0.7, crackle(0.25, 1735, 12)), (0.4, dies_down(noise(0.05, 1736), 70))), 0.45)
save("ram-hisses", mix((1, hiss(1.5, 1740)), (0.6, shaped(hum(1.5, lambda t: 42 + 16 * t), [(0, 0), (0.3, 0.6), (1.4, 1), (1.5, 0)])), (0.6, clink(0.3, 210, 1741)), (0.35, ratchet(1.4, 1742, 18, 500))), 0.6)
save("ram-slams", echo(mix((0.8, rush(0.4, 1750, [(0, 500), (0.28, 3800), (0.4, 900)], [(0, 0), (0.28, 1), (0.4, 0)])), (1, boom(0.9, 1751, 34, 1.0), 0.28), (0.9, clink(0.6, 170, 1753), 0.28), (0.6, clink(0.5, 260, 1754), 0.30), (0.4, hiss(0.8, 1755), 0.45)), 0.5, 0.25, 2600), 0.9)
save("lift-charges", mix((1, beeps([(0, 0.07, 660), (0.09, 0.12, 990)], 0.3)), (0.5, shaped(hum(0.5, lambda t: 90 + 60 * t), [(0, 0), (0.1, 1), (0.5, 0)]))), 0.32)
save("cell-taken", mix((1, dies_down(clink(0.2, 760, 1760), 6)), (0.8, shaped(hum(0.7, lambda t: 110 + 240 * t), [(0, 0), (0.1, 1), (0.7, 0)])), (0.6, beeps([(0.08, 0.08, 880), (0.18, 0.16, 1320)], 0.2))), 0.45)
save("cell-placed", echo(mix((1, clink(0.35, 300, 1770)), (0.8, thud(0.3, 160, 60, 14)), (0.7, hum(0.0001 + 1.1, lambda t: 55 + 165 * min(1, t * 1.6))), (0.5, crackle(0.5, 1771, 16)), (0.9, tune([(0.30, 0.5, 440), (0.42, 0.5, 554.4), (0.54, 1.0, 659.3, 880)], lambda s, f: bell(s, f, 4, 0.6)))), 0.4, 0.25, 4000), 0.6)
save("cell-dropped", mix((1, clink(0.35, 360, 1780)), (0.8, thud(0.25, 180, 70, 16)), (0.4, crackle(0.3, 1781, 7)), (0.5, clink(0.25, 520, 1782), 0.16)), 0.45)
save("gate-burns", shaped(mix((1, hum(1.3, lambda t: 118 + 3 * math.sin(90 * t), 0.12, 1790)), (0.5, crackle(1.3, 1791, 26, 4000)), (0.6, dies_down(noise(0.08, 1792), 50))), [(0, 0), (0.02, 1), (0.4, 0.55), (1.3, 0)]), 0.42)
save("rail-gun", echo(mix((1, dies_down(tone(0.9, lambda t: 70 + 3400 * math.exp(-t * 20), [(1, 1.0), (2, 0.6), (3, 0.4)]), 5)), (0.9, boom(0.6, 1800, 48, 1.0)), (0.6, crackle(0.8, 1801, 30)), (0.4, shaped(tone(0.9, lambda t: 2600 - 900 * t), [(0, 0.8), (0.9, 0)]))), 0.5, 0.25, 3600), 0.85)
save("core-opens", mix((1, motor(1.0, [(0, 60), (0.5, 150), (1.0, 110)], 1810)), (0.8, hiss(0.7, 1811), 0.1), (0.9, clink(0.4, 230, 1812), 0.75), (0.7, beeps([(0, 0.14, 330), (0.2, 0.14, 330), (0.4, 0.3, 494)], 0.8))), 0.6)
save("core-swallows", mix((1, thud(0.5, 240, 48, 8)), (0.8, clink(0.35, 260, 1820), 0.05), (0.8, dies_down(resonate(noise(0.5, 1821), lambda t: 900 - 1300 * t, 260), 7), 0.08), (0.5, beeps([(0.25, 0.1, 523), (0.37, 0.2, 392)], 0.8))), 0.6)
save("core-shuts", mix((1, clink(0.5, 150, 1830)), (1, boom(0.4, 1831, 58, 0.8)), (0.8, clink(0.4, 240, 1832), 0.10), (0.4, hiss(0.6, 1833), 0.15)), 0.75)
save("core-hurt", echo(mix((1, boom(1.0, 1840, 34, 0.8)), (0.7, roar(0.9, 1841, 150, 62, 0.8), 0.05), (0.6, beeps([(0.1, 0.12, 988), (0.24, 0.12, 740), (0.38, 0.12, 988), (0.52, 0.2, 494)], 1.0)), (0.5, crackle(0.9, 1845, 26))), 0.6, 0.25, 2600), 0.9)
save("core-dies", echo(mix((1, motor(2.6, [(0, 420), (0.6, 460), (2.6, 22)], 1850)), *[(0.9, boom(0.7, 1851 + 3 * k, 50 - 4 * k, 0.8), at) for k, at in enumerate((0.1, 0.55, 0.9, 1.5))], (1.0, boom(1.8, 1870, 28, 1.0), 2.4), (0.6, crackle(2.6, 1871, 60)), (0.7, tune([(3.0, 0.4, 440, 554.4), (3.4, 0.4, 587.3, 740), (3.8, 2.0, 659.3, 880, 1108.7)], horn))), 0.9, 0.3, 2600), 0.9)
save("belts-turn", mix((1, motor(1.3, [(0, 230), (0.5, 50), (0.65, 50), (1.3, 240)], 1880)), (0.7, ratchet(0.6, 1881, 9, 700), 0.35), (0.6, clink(0.3, 300, 1882), 0.52)), 0.55)
save("beam-hums", shaped(mix((1, hum(1.6, lambda t: 82 + 4 * math.sin(24 * t))), (0.7, tone(1.6, lambda t: 660 + 22 * math.sin(40 * t), [(1, 1.0), (2, 0.4)])), (0.35, crackle(1.6, 1890, 30))), [(0, 0), (0.1, 1), (1.3, 0.85), (1.6, 0)]), 0.5)
save("slag-boils", shaped(mix((1, low(noise(1.3, 1900), 420)), *[(0.7, dies_down(tone(0.09, lambda t, f=f: f * (1 + 5 * t)), 30), 0.09 * k) for k, f in enumerate((120, 170, 140, 210, 160, 240, 190, 260, 220, 300, 240, 330))]), [(0, 0.2), (1.2, 1), (1.3, 0)]), 0.5)
save("slag-flows", mix((1, rush(1.3, 1910, [(0, 2400), (0.2, 1500), (1.3, 400)], [(0, 0), (0.05, 1), (0.7, 0.7), (1.3, 0)])), (0.8, thud(0.5, 130, 45, 7)), (0.5, hiss(1.0, 1911, (3500, 5500)), 0.1)), 0.65)
save("weld-aims", mix((1, motor(1.0, [(0, 180), (0.3, 320), (1.0, 240)], 1920)), (0.5, beeps([(0.1 + 0.18 * k, 0.05, 1568) for k in range(5)], 0.2))), 0.38)
save("weld-sparks", shaped(mix((1, crackle(0.7, 1930, 70, 2500)), (0.8, hum(0.7, lambda t: 100 + 6 * math.sin(140 * t), 0.4, 1931)), (0.8, dies_down(noise(0.08, 1932), 40))), [(0, 1), (0.45, 0.8), (0.7, 0)]), 0.65)

# --- The sunken temple ---
def bubbles(seconds, seed, count, lowest=260, highest=1100):
    dice = random.Random(seed)
    def one():
        f, s = dice.uniform(lowest, highest), dice.uniform(0.04, 0.11)
        return dies_down(tone(s, lambda t: f * (1 + 5 * t)), 2.6 / s)
    return mix(*[(dice.uniform(0.25, 1.0), one(), dice.random() * (seconds - 0.11)) for _ in range(count)])


def under_water(x, tail=0.6, cut=1900):
    """The high tones do not get far, and everything comes back from everywhere."""
    return echo(low(x, cut), tail, 0.40, 1100)


def whale(seconds, pitches, seed, breath=0.05):
    """Something large and gentle that sings."""
    pitch = curve(pitches)
    x = tone(seconds, lambda t: pitch(t) * (1 + 0.010 * math.sin(2 * math.pi * 4.4 * t)), [(1, 1.0), (2, 0.42), (3, 0.24), (4, 0.10), (5, 0.06)])
    return shaped(mix((1, level(x)), (breath, resonate(noise(seconds, seed), lambda t: pitch(t) * 3, 200))), [(0, 0), (seconds * 0.18, 1), (seconds * 0.7, 0.8), (seconds, 0)])


def glass(seconds, pitch, speed=3.0):
    return mix(*[(k, dies_down(tone(seconds, pitch * r), speed * (0.7 + 0.3 * r))) for r, k in [(1, 1.0), (1.003, 0.5), (2.32, 0.42), (4.25, 0.24), (6.63, 0.10)]])


save("air-taken", mix((1, bubbles(0.8, 2000, 22, 380, 1500)), (0.5, rush(0.7, 2001, [(0, 700), (0.3, 2200), (0.7, 1100)], [(0, 0), (0.25, 1), (0.7, 0)])), (0.7, tune([(0.04, 0.5, 659.3), (0.14, 0.7, 987.8)], lambda s, f: bell(s, f, 6, 0.4)))), 0.42)
save("air-low", mix(*[(1 if k % 2 == 0 else 0.7, thud(0.30, 105, 52, 16), at) for k, at in enumerate((0, 0.22, 0.85, 1.07))], (0.45, bubbles(1.2, 2010, 9, 200, 520)), (0.35, tune([(0, 0.4, 415.3), (0.85, 0.5, 392)], lambda s, f: bell(s, f, 5, 0.5)))), 0.6)
save("air-gone", mix((1, bubbles(0.9, 2020, 34, 160, 700)), (0.7, voice(0.6, 2021, [(0, 210), (0.2, 260), (0.6, 120)], [(0, 420), (0.3, 620), (0.6, 300)], 0.3)), (0.5, thud(0.3, 90, 45, 12))), 0.55)
save("mirror-turns", under_water(mix((0.9, ratchet(0.45, 2030, 8, 620)), (0.8, clink(0.35, 310, 2031), 0.40), (0.7, glass(0.9, 1318.5, 4), 0.42), (0.4, resonate(noise(0.5, 2032), lambda t: 480 + 260 * t, 90))), 0.4, 3600), 0.5)
save("eye-lit", under_water(mix((1, shaped(low(resonate(noise(2.2, 2040), 120, 90), 500), [(0, 0), (0.5, 1), (2.2, 0)])), (0.8, tune([(0, 2.4, 146.8, 220), (0.35, 2.2, 293.7, 370), (0.7, 2.4, 440, 587.3, 740)], horn)), (0.7, tune([(0.7 + 0.09 * k, 1.4, f) for k, f in enumerate((587.3, 740, 880, 1174.7, 1480))], lambda s, f: glass(s, f, 2.4)))), 1.0, 4200), 0.75)
save("turtle-sings-1", under_water(mix((1, whale(2.0, [(0, 196), (0.5, 294), (1.2, 247), (2.0, 262)], 2050)), (0.5, whale(1.6, [(0, 98), (0.6, 147), (1.6, 123)], 2051), 0.2)), 1.0, 2600), 0.6)
save("turtle-sings-2", under_water(mix((1, whale(2.2, [(0, 262), (0.4, 220), (1.1, 330), (1.6, 294), (2.2, 196)], 2055)), (0.5, whale(1.8, [(0, 131), (0.8, 165), (1.8, 98)], 2056), 0.2)), 1.0, 2600), 0.6)
save("turtle-hurt", under_water(mix((1, whale(0.8, [(0, 330), (0.12, 440), (0.8, 180)], 2060, 0.2)), (0.7, thud(0.3, 170, 70, 13))), 0.6, 2800), 0.65)
save("turtle-lost", under_water(mix((1, whale(3.0, [(0, 294), (0.5, 330), (1.4, 220), (3.0, 82)], 2065)), (0.6, whale(2.6, [(0, 147), (1.0, 165), (2.6, 55)], 2066), 0.3), (0.5, tune([(1.2, 2.4, 146.8, 174.6, 220)], horn))), 1.2, 2200), 0.75)
save("sea-folk-come", under_water(mix((1, tune([(0, 0.35, 220), (0.30, 0.35, 233.1), (0.60, 1.1, 164.8, 196)], horn)), (0.6, bubbles(1.4, 2070, 26, 200, 800)), (0.5, bones(0.9, 2071, 14), 0.4)), 0.8, 2200), 0.55)
for i in range(2):
    save(f"crab-pinches-{i + 1}", mix((1, clink(0.12, (980, 820)[i], 2080 + i)), (0.9, dies_down(high(noise(0.05, 2082 + i), 1400), 80), 0.01), (0.8, clink(0.10, (760, 1100)[i], 2084 + i), 0.10), (0.6, thud(0.12, 210, 110, 26), 0.10)), 0.48)
save("crab-hurt", mix((1, dies_down(resonate(noise(0.14, 2090), 1050, 260), 26)), (0.7, dies_down(high(noise(0.06, 2091), 2000), 60)), (0.6, voice(0.18, 2092, [(0, 310), (0.05, 400), (0.18, 240)], [(0, 900), (0.18, 600)], 0.4))), 0.45)
save("crab-dies", mix((1, rubble(0.5, 2095, 20, 700, 2600)), (0.8, voice(0.45, 2096, [(0, 360), (0.08, 430), (0.45, 130)], [(0, 1000), (0.45, 420)], 0.4)), (0.6, bubbles(0.8, 2097, 14, 240, 900), 0.1)), 0.5)
save("jelly-glows", under_water(shaped(mix((1, tone(0.75, lambda t: 420 + 900 * t * t, [(1, 1.0), (2.01, 0.5), (3.02, 0.2)])), (0.5, tone(0.75, lambda t: 427 + 930 * t * t))), [(0, 0), (0.6, 1), (0.75, 0)]), 0.3, 5000), 0.36)
save("jelly-zaps", mix((1, crackle(0.55, 2100, 38, 2200)), (0.9, dies_down(hum(0.5, lambda t: 150 + 24 * math.sin(120 * t)), 6)), (0.6, dies_down(tone(0.35, lambda t: 260 + 2200 * math.exp(-t * 16)), 10)), (0.4, bubbles(0.5, 2101, 9))), 0.55)
save("jelly-dies", under_water(mix((1, tone(0.0001 + 0.6, lambda t: 900 * math.exp(-t * 3.2) + 90, [(1, 1.0), (2.01, 0.4)])), (0.8, bubbles(0.7, 2110, 20, 400, 1500)), (0.6, dies_down(low(noise(0.2, 2111), 900), 18))), 0.4, 4000), 0.45)
save("trident-wave", mix((1, shaped(low(noise(1.3, 2120), curve([(0, 500), (0.25, 3600), (0.7, 1800), (1.3, 400)])), [(0, 0), (0.12, 1), (0.5, 0.8), (1.3, 0)])), (0.8, thud(0.8, 120, 38, 5)), (0.6, tune([(0, 0.9, 293.7, 440), (0.08, 1.0, 587.3)], horn)), (0.5, bubbles(1.2, 2121, 26, 220, 900), 0.1)), 0.7)
for i, pitch in enumerate((783.9, 987.8, 1174.7)):
    save(f"crystal-{i + 1}", under_water(mix((1, glass(2.0, pitch, 1.8)), (0.6, glass(1.8, pitch * 1.5, 2.2), 0.06), (0.4, glass(1.6, pitch * 2, 2.6), 0.12), (0.4, clink(0.08, 1800, 2130 + i))), 0.9, 6500), 0.5)
save("angler-growls-1", under_water(mix((1, roar(1.5, 2140, 62, 40, 0.9)), (0.5, whale(1.5, [(0, 70), (0.7, 104), (1.5, 58)], 2142)), (0.3, bubbles(1.4, 2143, 14, 110, 360))), 1.0, 1300), 0.7)
save("angler-growls-2", under_water(mix((1, roar(1.7, 2145, 48, 70, 0.9)), (0.6, whale(1.7, [(0, 110), (0.6, 82), (1.7, 131)], 2147)), (0.3, bubbles(1.5, 2148, 14, 110, 360))), 1.0, 1300), 0.7)
save("angler-rushes", mix((1, rush(1.2, 2150, [(0, 180), (0.5, 1500), (1.2, 260)], [(0, 0), (0.45, 1), (1.2, 0)])), (0.9, bellow(1.1, 2151, 120, 48)), (0.6, bubbles(1.2, 2155, 34, 120, 600))), 0.85)
save("angler-sucks", shaped(mix((1, level(resonate(noise(2.5, 2160), lambda t: 260 + 420 * t, 180))), (0.6, level(low(noise(2.5, 2161), curve([(0, 300), (2.5, 1600)])))), (0.5, tone(2.5, lambda t: 46 + 22 * t, [(1, 1.0), (2, 0.6), (3, 0.3)])), (0.4, bubbles(2.4, 2162, 50, 200, 1000))), [(0, 0), (0.5, 0.6), (2.3, 1), (2.5, 0)]), 0.65)
save("angler-snaps", mix((1, boom(0.6, 2170, 46, 1.0)), (0.9, clink(0.22, 300, 2171)), (0.8, bones(0.4, 2172, 9)), (0.5, bubbles(0.8, 2173, 22, 160, 700), 0.06)), 0.85)
save("angler-dazzled", under_water(mix((1, bellow(1.3, 2180, 260, 80)), (0.7, tune([(0, 1.2, 1174.7, 1568), (0.1, 1.2, 1975.5)], lambda s, f: glass(s, f, 2.2)))), 0.8, 4200), 0.8)
save("angler-falls", mix((1, boom(1.2, 2190, 32, 1.0)), (0.7, shaped(low(noise(1.4, 2191), 700), [(0, 0), (0.05, 1), (1.4, 0)])), (0.6, rubble(1.1, 2192, 30, 110, 700)), (0.5, bubbles(1.3, 2193, 36, 130, 600), 0.1)), 0.9)
for i in range(2):
    save(f"angler-hurt-{i + 1}", under_water(mix((1, bellow(0.8, 2200 + 10 * i, (190, 230)[i], (76, 64)[i])), (0.7, thud(0.3, 140, 50, 12)), (0.4, bubbles(0.8, 2205 + 10 * i, 16, 160, 700))), 0.4, 2600), 0.75)
save("angler-dies", echo(mix((1, bellow(3.0, 2220, 210, 26)), (0.8, whale(3.0, [(0, 208), (0.6, 247), (3.0, 41)], 2225)), (0.6, bubbles(3.4, 2226, 90, 110, 700)), (1.0, boom(1.8, 2227, 28, 1.0), 2.5), (0.7, tune([(3.1, 0.4, 293.7, 370), (3.5, 0.4, 440, 554.4), (3.9, 2.2, 587.3, 740, 880)], horn))), 1.0, 0.3, 2400), 0.9)

# --- The sky ---
def scream(seconds, seed, top, bottom, rough=0.3):
    """A large bird: two throats that do not agree."""
    pitch = curve([(0, top * 0.7), (seconds * 0.14, top), (seconds * 0.55, top * 0.86), (seconds, bottom)])
    cords = mix((1, buzz(seconds, pitch, seed, rough, 0.0, (0.03, 19.0))), (0.7, buzz(seconds, lambda t: pitch(t) * 1.335, seed + 1, rough)), (0.5, noise(seconds, seed + 2)))
    x = throat(cords, [(1150, 260, 1.0), (2300, 420, 0.8), (3600, 700, 0.4)])
    return shaped(drive(level(x), 1.8), [(0, 0), (seconds * 0.06, 1), (seconds * 0.6, 0.8), (seconds, 0)])


def gust(seconds, seed, top):
    """Wind that whistles around corners."""
    rise = [(0, 0), (seconds * 0.55, 1), (seconds, 0)]
    whistle = resonate(noise(seconds, seed), curve([(0, 380), (seconds * 0.5, top), (seconds, 430)]), 60)
    return mix((1, rush(seconds, seed + 1, [(0, 260), (seconds * 0.55, 1500), (seconds, 300)], rise)), (0.55, shaped(level(whistle), rise)))


def flap(seconds, seed, deep=70):
    return mix((1, rush(seconds, seed, [(0, 300), (seconds * 0.3, 1300), (seconds, 200)], [(0, 0), (seconds * 0.25, 1), (seconds, 0)])), (0.7, dies_down(thud(seconds, deep * 1.8, deep, 9), 3)))


def motor(seconds, pitch, seed):
    """An engine that fires so many times a second."""
    pitch = pitch if callable(pitch) else (lambda _, p=pitch: p)
    x = mix((1, buzz(seconds, pitch, seed, 0.12)), (0.7, buzz(seconds, lambda t: pitch(t) * 0.5, seed + 1, 0.16)), (0.35, noise(seconds, seed + 2)))
    return level(low(drive(level(x), 2.2), 1500))


save("wind-rises", gust(3.2, 2300, 1100), 0.55)
save("fire-lit", mix((1, rush(1.1, 2310, [(0, 400), (0.12, 3800), (0.5, 1400), (1.1, 500)], [(0, 0), (0.09, 1), (0.4, 0.5), (1.1, 0)])), (0.7, thud(0.4, 130, 52, 9)), (0.5, crackle(1.0, 2311, 22, 1500)), (0.5, tune([(0.10, 0.5, 392, 587.3)], horn))), 0.6)
save("fire-out", mix((1, shaped(high(noise(0.9, 2320), 1800), [(0, 0), (0.05, 1), (0.3, 0.45), (0.9, 0)])), (0.8, gust(0.8, 2321, 900)), (0.5, tune([(0.05, 0.3, 392), (0.28, 0.5, 311.1)], horn))), 0.5)
save("sky-folk-come", mix((1, tune([(0, 0.22, 293.7), (0.20, 0.22, 311.1), (0.40, 0.9, 415.3, 587.3)], horn)), (0.7, scream(0.8, 2330, 780, 420), 0.35), (0.5, flap(0.3, 2333), 0.1), (0.5, flap(0.3, 2334), 0.45)), 0.55)
for i in range(2):
    save(f"gremlin-gnaws-{i + 1}", mix((1, clink(0.16, (640, 520)[i], 2340 + i)), (0.8, clink(0.14, (820, 700)[i], 2342 + i), 0.13), (0.8, voice(0.34, 2344 + i, [(0, 420), (0.10, (560, 500)[i]), (0.2, 430), (0.34, (600, 380)[i])], [(0, 700), (0.17, 1300), (0.34, 650)], 0.3), 0.04)), 0.45)
save("gremlin-hurt", mix((1, voice(0.26, 2350, [(0, 520), (0.06, 860), (0.26, 430)], [(0, 900), (0.08, 1500), (0.26, 700)], 0.35)), (0.5, thud(0.14, 220, 110, 22))), 0.45)
save("gremlin-dies", mix((1, voice(0.75, 2355, [(0, 640), (0.10, 980), (0.4, 520), (0.75, 170)], [(0, 1000), (0.12, 1600), (0.75, 420)], 0.35)), (0.6, clink(0.3, 1240, 2356), 0.35), (0.5, clink(0.3, 930, 2357), 0.52)), 0.5)
for i in range(2):
    save(f"buzzard-screams-{i + 1}", mix((1, scream(0.7, 2360 + 5 * i, (980, 860)[i], (520, 610)[i])), (0.6, rush(0.6, 2364 + 5 * i, [(0, 500), (0.35, 2600), (0.6, 600)], [(0, 0), (0.35, 1), (0.6, 0)]))), 0.5)
save("buzzard-dies", mix((1, scream(0.8, 2370, 900, 260, 0.5)), (0.6, flap(0.24, 2373), 0.25), (0.6, flap(0.24, 2374), 0.45), (0.6, thud(0.25, 150, 60, 14), 0.68)), 0.5)
save("engine-stops", mix((1, shaped(motor(1.7, curve([(0, 74), (0.6, 60), (1.7, 9)]), 2380), [(0, 1), (1.2, 0.7), (1.7, 0)])), (0.8, clink(0.3, 340, 2383), 0.10), (0.7, shaped(high(noise(0.9, 2384), 1500), [(0, 0), (0.1, 1), (0.9, 0)]), 0.6), (0.5, tune([(0.05, 0.28, 466.2), (0.42, 0.28, 466.2), (0.79, 0.4, 349.2)], horn))), 0.65)
save("engine-starts", mix(*[(0.8, shaped(motor(0.16, 26 + 6 * k, 2390 + 3 * k), [(0, 0), (0.03, 1), (0.16, 0)]), at) for k, at in enumerate((0, 0.20, 0.38))], (1, shaped(motor(1.3, curve([(0, 20), (0.5, 82), (1.3, 74)]), 2400), [(0, 0), (0.2, 1), (0.9, 0.7), (1.3, 0)]), 0.52), (0.5, tune([(0.75, 0.2, 392), (0.92, 0.6, 587.3)], horn))), 0.6)
save("ship-sinks", echo(mix((1, shaped(tone(1.9, curve([(0, 392), (0.35, 392), (0.5, 330), (1.9, 131)]), [(1, 1.0), (2, 0.5), (3, 0.35), (4, 0.2)]), [(0, 0), (0.05, 1), (1.4, 0.8), (1.9, 0)])), (0.7, gust(1.9, 2410, 1500)), (0.6, shaped(level(resonate(buzz(1.6, curve([(0, 48), (1.6, 31)]), 2412, 0.4), 260, 120)), [(0, 0), (0.3, 1), (1.6, 0)]), 0.2)), 0.5, 0.25), 0.7)
save("ship-lost", echo(mix((1, shaped(tone(2.6, curve([(0, 523), (2.6, 98)]), [(1, 1.0), (2, 0.5), (3, 0.3)]), [(0, 0), (0.1, 1), (2.6, 0)])), (0.8, gust(2.6, 2420, 1900)), (1.0, boom(1.8, 2422, 28, 1.0), 2.3), (0.7, rubble(1.6, 2423, 44, 110, 900), 2.4)), 1.0, 0.3), 0.85)
save("grapnel-fires", mix((1, dies_down(high(noise(0.12, 2430), 700), 34)), (0.8, thud(0.18, 260, 90, 20)), (0.7, ratchet(0.40, 2431, 14, 1500), 0.04), (0.5, rush(0.4, 2433, [(0, 3000), (0.4, 900)], [(0, 0), (0.05, 1), (0.4, 0)]))), 0.5)
save("grapnel-holds", mix((1, dies_down(high(noise(0.12, 2440), 700), 34)), (0.8, thud(0.18, 260, 90, 20)), (1.0, clink(0.35, 940, 2441), 0.13), (0.7, ratchet(0.5, 2442, 18, 1200), 0.18), (0.6, rush(0.55, 2443, [(0, 700), (0.55, 2600)], [(0, 0), (0.4, 1), (0.55, 0)]), 0.15)), 0.55)
save("bolt-crackles", shaped(mix((1, crackle(1.1, 2450, 60, 2600)), (0.8, level(hum(1.1, lambda t: 92 + 60 * t))), (0.5, tone(1.1, lambda t: 500 + 900 * t * t, [(1, 1.0), (2.02, 0.4)]))), [(0, 0), (0.9, 1), (1.1, 0)]), 0.45)
for i in range(2):
    save(f"bolt-strikes-{i + 1}", echo(mix((1, crack(0.8, 2460 + 5 * i)), (0.9, boom(1.6, 2462 + 5 * i, (34, 40)[i], 1.0)), (0.6, shaped(low(noise(2.0, 2464 + 5 * i), 420), [(0, 0), (0.1, 1), (0.6, 0.5), (0.9, 0.7), (2.0, 0)]))), 0.7, 0.25), 0.8)
save("rod-charged", mix((1, tune([(0.06 * k, 1.1, f) for k, f in enumerate((440, 659.3, 880, 1318.5))], lambda s, f: glass(s, f, 3.0))), (0.7, crackle(0.8, 2470, 34, 2400)), (0.5, dies_down(hum(1.0, 110), 3))), 0.5)
for i in range(2):
    save(f"roc-screams-{i + 1}", echo(mix((1, scream(1.7, 2480 + 5 * i, (620, 540)[i], (250, 330)[i], 0.35)), (0.8, roar(1.6, 2483 + 5 * i, (180, 150)[i], 70)), (0.4, crackle(1.4, 2484 + 5 * i, 24, 2200))), 0.9, 0.30), 0.8)
save("roc-beats", mix(*[(1.0 - 0.1 * k, flap(0.55, 2500 + 3 * k, 48), 0.48 * k) for k in range(4)], (0.6, gust(2.3, 2515, 900))), 0.75)
save("roc-dives", mix((1, rush(1.4, 2520, [(0, 300), (0.7, 3800), (1.4, 500)], [(0, 0), (0.75, 1), (1.4, 0)])), (0.8, scream(1.1, 2522, 700, 300, 0.35), 0.1), (0.5, shaped(tone(1.2, curve([(0, 900), (1.2, 210)])), [(0, 0), (0.3, 1), (1.2, 0)]))), 0.8)
save("roc-falls", mix((1, scream(1.2, 2530, 640, 160, 0.5)), (0.8, crackle(1.1, 2533, 50, 2200)), (0.6, shaped(tone(1.2, curve([(0, 740), (1.2, 110)]), [(1, 1.0), (2, 0.3)]), [(0, 0), (0.1, 1), (1.2, 0)]))), 0.75)
save("roc-lands", mix((1, boom(1.3, 2540, 30, 1.0)), (0.8, rubble(1.2, 2541, 40, 120, 900)), (0.6, flap(0.6, 2542, 50), 0.1), (0.5, bones(0.7, 2543, 14), 0.05)), 0.9)
for i in range(2):
    save(f"roc-hurt-{i + 1}", mix((1, scream(0.7, 2550 + 5 * i, (760, 680)[i], (330, 300)[i], 0.5)), (0.8, thud(0.3, 150, 52, 11)), (0.4, flap(0.3, 2553 + 5 * i), 0.1)), 0.7)
save("roc-dies", echo(mix((1, scream(2.4, 2570, 660, 90, 0.5)), (0.7, roar(2.4, 2573, 150, 34)), (0.9, boom(1.8, 2575, 28, 1.0), 2.0), (0.6, crack(0.8, 2576), 2.0), (0.5, shaped(low(noise(2.6, 2577), 300), [(0, 0), (0.4, 1), (2.6, 0)]), 2.2), (0.7, tune([(2.9, 0.35, 349.2, 440), (3.25, 0.35, 440, 523.3), (3.6, 2.2, 523.3, 698.5, 880)], horn))), 1.0, 0.3, 2600), 0.9)

# --- The carnival ---
def honk(seconds, pitch, seed):
    """A bulb with a horn on it."""
    x = throat(buzz(seconds, curve([(0, pitch * 0.86), (0.04, pitch), (seconds, pitch * 0.9)]), seed, 0.06), [(620, 120, 1.0), (1500, 220, 0.7), (2600, 300, 0.3)])
    return shaped(level(x), [(0, 0), (0.015, 1), (seconds * 0.7, 0.8), (seconds, 0)])


def crowd(seconds, seed, shape, top=1.0):
    """Many people, none of whom can be made out."""
    dice, parts = random.Random(seed), []
    for k in range(14):
        pitch = dice.uniform(150, 420) * top
        parts.append((dice.uniform(0.4, 1.0), voice(seconds, seed + 5 * k, [(0, pitch * 0.8), (seconds * 0.3, pitch * 1.25), (seconds, pitch * 0.85)], [(0, 500), (seconds * 0.3, 900), (seconds, 600)], 0.25), dice.uniform(0, 0.16)))
    return shaped(level(mix((1, level(mix(*parts))), (0.5, resonate(noise(seconds, seed + 90), 1400, 900)))), shape)


def applause(seconds, seed, count):
    dice = random.Random(seed)
    return mix(*[(dice.uniform(0.2, 1.0) * (1 - k / count * 0.7), dies_down(resonate(noise(0.05, seed + k), dice.uniform(900, 2400), 800), 80), dice.random() * seconds) for k in range(count)])


def pop(seed, pitch=700):
    return mix((1, dies_down(noise(0.10, seed), 60)), (0.8, dies_down(tone(0.10, lambda t: pitch - 2600 * t), 45)))


def fanfare(notes):
    return tune(notes, horn)


laugh = lambda seed, pitches, step: mix(*[(1 - 0.05 * k, voice(step * 0.85, seed + 4 * k, [(0, p * 1.12), (step * 0.85, p * 0.82)], [(0, 700), (step * 0.3, 1000), (step * 0.85, 600)], 0.16), step * k) for k, p in enumerate(pitches)])

save("showfolk-come", mix((1, honk(0.16, 233, 2600)), (1, honk(0.32, 311, 2603), 0.20), (0.5, laugh(2606, (330, 370, 392), 0.13), 0.48)), 0.55)
for i in range(3):
    save(f"duck-quacks-{i + 1}", mix((1, voice(0.17, 2620 + 5 * i, [(0, 300 + 30 * i), (0.04, 360 + 30 * i), (0.17, 230)], [(0, 700), (0.05, 1300), (0.17, 900)], 0.28)), (0.7, voice(0.14, 2622 + 5 * i, [(0, 290), (0.14, 220)], [(0, 700), (0.04, 1200), (0.14, 900)], 0.28), 0.20)), 0.30)
save("duck-hit", mix((1, clink(0.5, 520, 2640)), (0.8, bell(0.7, 1046.5, 6)), (0.6, thud(0.15, 300, 120, 22)), (0.5, ratchet(0.22, 2641, 6, 900), 0.10)), 0.6)
save("gold-duck-hit", mix((1, clink(0.4, 520, 2645)), (1, tune([(0.05 + 0.07 * k, 0.9, f) for k, f in enumerate((1046.5, 1318.5, 1568, 2093))], lambda s, f: bell(s, f, 4))), (0.5, bones(0.7, 2646, 26, 1.2), 0.1)), 0.65)
save("music-stops", mix((1, shaped(tone(0.8, curve([(0, 523), (0.8, 90)]), [(n, 1 / n) for n in range(1, 7)]), [(0, 1), (0.6, 0.8), (0.8, 0)])), (0.7, shaped(tone(0.8, curve([(0, 659), (0.8, 113)]), [(n, 1 / n) for n in range(1, 7)]), [(0, 1), (0.6, 0.8), (0.8, 0)])), (0.8, crowd(0.8, 2650, [(0, 0), (0.15, 1), (0.8, 0)], 1.3), 0.25)), 0.6)
save("seat-taken", mix((1, bell(0.6, 784, 6)), (0.8, bell(0.7, 1174.7, 6), 0.08), (0.4, spring(0.3, 200))), 0.5)
save("crowd-cheers", echo(mix((1, crowd(1.7, 2660, [(0, 0), (0.25, 1), (0.9, 0.7), (1.7, 0)], 1.2)), (0.7, applause(1.9, 2670, 170)), (0.4, whistle(0.5, 1500), 0.5)), 0.6, 0.25, 3000), 0.6)
save("buzzer", mix((1, shaped(tone(0.8, 116.5, [(n, 1 / n ** 0.6) for n in range(1, 14)]), [(0, 0), (0.01, 1), (0.7, 1), (0.8, 0)])), (0.8, shaped(tone(0.8, 123.5, [(n, 1 / n ** 0.6) for n in range(1, 14)]), [(0, 0), (0.01, 1), (0.7, 1), (0.8, 0)])), (0.4, crowd(1.0, 2680, [(0, 0), (0.3, 1), (1.0, 0)], 0.7), 0.4)), 0.5)
for i in range(2):
    save(f"clown-honks-{i + 1}", mix((1, honk(0.15, (262, 294)[i], 2690 + 5 * i)), (0.9, honk(0.22, (349, 220)[i], 2692 + 5 * i), 0.19)), 0.42)
save("pie-flies", mix((1, rush(0.42, 2700, [(0, 500), (0.15, 2600), (0.42, 700)], [(0, 0), (0.1, 1), (0.42, 0)])), (0.5, whistle(0.4, 700))), 0.4)
save("pie-splats", mix((1, shaped(level(low(noise(0.3, 2705), curve([(0, 3600), (0.3, 300)]))), [(0, 0), (0.008, 1), (0.08, 0.5), (0.3, 0)])), (0.8, resonate(noise(0.35, 2706), lambda t: 900 - 1700 * t, 200), 0.02), (0.6, thud(0.15, 200, 80, 20))), 0.65)
save("clown-hurt", mix((1, voice(0.24, 2710, [(0, 420), (0.07, 700), (0.24, 380)], [(0, 700), (0.08, 1200), (0.24, 600)], 0.15)), (0.6, squeak(0.2, 2712, [(0, 900), (0.2, 500)]), 0.05)), 0.45)
save("clown-dies", mix((1, voice(0.7, 2715, [(0, 460), (0.12, 760), (0.7, 180)], [(0, 700), (0.14, 1300), (0.7, 420)], 0.18)), (0.8, honk(0.45, 165, 2718), 0.55), (0.6, spring(0.6, 130), 0.75)), 0.5)
for i in range(2):
    save(f"hound-squeaks-{i + 1}", mix(*[(1, squeak(0.10, 2720 + 10 * i + k, [(0, (700, 820)[i] + 90 * k), (0.05, (1100, 1250)[i] + 90 * k), (0.10, (800, 900)[i])]), 0.12 * k) for k in range(5)]), 0.35)
save("balloon-pops", mix((1, pop(2740, 500)), (0.7, pop(2741, 900), 0.05), (0.8, pop(2742, 650), 0.09), (0.4, rush(0.3, 2743, [(0, 4000), (0.3, 1200)], [(0, 1), (0.3, 0)]), 0.05)), 0.75)
save("rabbit-made", mix((1, pop(2750, 420)), (1, tune([(0.05 * k, 0.7, f) for k, f in enumerate((784, 1046.5, 1318.5, 1568, 2093))], lambda s, f: glass(s, f, 5)), 0.04), (0.5, squeak(0.16, 2752, [(0, 1200), (0.08, 1700), (0.16, 1300)]), 0.42)), 0.55)
save("rabbit-gone", mix((1, pop(2755, 420)), (0.7, tune([(0.05 * k, 0.5, f) for k, f in enumerate((1568, 1174.7, 784))], lambda s, f: glass(s, f, 6)), 0.03)), 0.45)
save("wand-waved", echo(mix((1, tune([(0.035 * k, 0.9, 1046.5 * 2 ** (k / 5)) for k in range(9)], lambda s, f: glass(s, f, 5))), (0.6, rush(0.5, 2760, [(0, 700), (0.25, 5000), (0.5, 1500)], [(0, 0), (0.2, 1), (0.5, 0)]))), 0.5, 0.25, 5000), 0.5)
save("hats-land", mix(*[(1, thud(0.4, 170, 58, 11), 0.10 * k) for k in range(3)], (0.6, applause(0.5, 2770, 20), 0.25), (0.6, rush(0.6, 2771, [(0, 2600), (0.6, 300)], [(0, 1), (0.6, 0)]))), 0.7)
for i in range(2):
    save(f"hats-swap-{i + 1}", mix((1, rush(0.5, 2780 + 5 * i, [(0, 400), (0.25, 2200 + 500 * i), (0.5, 400)], [(0, 0), (0.25, 1), (0.5, 0)])), (0.5, shaped(resonate(noise(0.5, 2782 + 5 * i), lambda t: 500 + 900 * t, 120), [(0, 0), (0.25, 1), (0.5, 0)]))), 0.4)
save("hat-empty", mix((1, pop(2790, 300)), (0.8, honk(0.28, 196, 2791), 0.12), (0.8, honk(0.5, 155.6, 2793), 0.42)), 0.5)
save("hoop-lit", mix((1, rush(0.8, 2800, [(0, 400), (0.12, 3800), (0.8, 900)], [(0, 0), (0.09, 1), (0.8, 0)])), (0.5, crackle(0.8, 2801, 20, 2400))), 0.5)
save("hoop-rolls", mix((1, rush(1.7, 2805, [(0, 700), (0.5, 2400), (1.7, 500)], [(0, 0), (0.2, 1), (1.2, 0.8), (1.7, 0)])), (0.7, shaped(low(noise(1.7, 2806), 240), [(0, 0), (0.2, 1), (1.7, 0)])), (0.4, crackle(1.6, 2807, 40, 2200))), 0.6)
save("cards-fan", ratchet(0.45, 2810, 18, 2600), 0.4)
save("cards-fly", mix((1, rush(0.6, 2815, [(0, 1500), (0.15, 6500), (0.6, 2000)], [(0, 0), (0.08, 1), (0.6, 0)])), (0.7, ratchet(0.5, 2816, 24, 3200))), 0.5)
save("balls-juggled", mix(*[(1, whistle(0.32, 620 + 130 * k), 0.16 * k) for k in range(4)], *[(0.6, thud(0.1, 260, 140, 26), 0.16 * k) for k in range(4)]), 0.4)
save("ringmaster-laughs", echo(laugh(2820, (196, 185, 175, 165, 156, 147, 139), 0.19), 0.6, 0.25, 2600), 0.75)
save("ringmaster-caught", mix((1, spring(0.8, 150)), (0.9, voice(0.5, 2850, [(0, 220), (0.15, 420), (0.5, 260)], [(0, 500), (0.15, 1100), (0.5, 700)]), 0.05), (0.7, crowd(1.2, 2855, [(0, 0), (0.2, 1), (1.2, 0)], 1.2), 0.15)), 0.7)
for i in range(2):
    save(f"ringmaster-hurt-{i + 1}", mix((1, voice(0.34, 2870 + 5 * i, [(0, (210, 185)[i]), (0.08, (320, 270)[i]), (0.34, 150)], [(0, 500), (0.1, 950), (0.34, 450)], 0.2)), (0.5, clink(0.2, 900, 2873 + i))), 0.6)
save("ringmaster-vanishes", mix((1, rush(0.7, 2880, [(0, 3500), (0.2, 900), (0.7, 250)], [(0, 1), (0.7, 0)])), (0.8, pop(2881, 260)), (0.5, tune([(0.04 * k, 0.6, f) for k, f in enumerate((1568, 1318.5, 1046.5, 784, 622.3))], lambda s, f: glass(s, f, 6)))), 0.55)
save("ringmaster-dies", echo(mix((1, voice(1.5, 2885, [(0, 200), (0.3, 420), (1.5, 700)], [(0, 500), (0.4, 1100), (1.5, 900)], 0.2)), (0.7, rush(1.5, 2887, [(0, 300), (1.4, 5000), (1.5, 3000)], [(0, 0), (1.4, 1), (1.5, 0)])), (1.0, boom(1.2, 2889, 40, 1.0), 1.5), (0.8, crowd(2.0, 2892, [(0, 0), (0.3, 1), (2.0, 0)], 1.25), 1.7), (0.6, applause(2.2, 2990, 200), 1.8), (0.7, fanfare([(0, 0.2, 392), (0.2, 0.2, 523.3), (0.4, 1.2, 659.3, 784, 1046.5)]), 1.9)), 0.6, 0.28, 2800), 0.85)


# --- What the dragon, the captain and the raiders learnt later ---
save("claw-lifted", mix((1, roar(0.8, 3000, 120, 90, 0.8)), (0.5, rush(0.8, 3003, [(0, 300), (0.5, 1500), (0.8, 600)], [(0, 0), (0.5, 1), (0.8, 0)]))), 0.6)
save("claw-slams", mix((1, boom(0.9, 3010, 40, 0.8)), (0.7, rubble(0.8, 3012, 26)), (0.4, clink(0.4, 420, 3014))), 0.85)
save("tail-swings", mix((1, rush(1.1, 3020, [(0, 250), (0.8, 1300), (1.1, 500)], [(0, 0), (0.8, 1), (1.1, 0)])), (0.5, bones(0.9, 3022, 26, 0.7))), 0.55)
save("tail-sweeps", mix((1, rush(0.9, 3030, [(0, 900), (0.3, 3200), (0.9, 500)], [(0, 0), (0.15, 1), (0.9, 0)])), (0.9, boom(0.8, 3032, 48, 0.4), 0.08), (0.8, rubble(0.9, 3034, 34), 0.05)), 0.8)
save("wings-spread", mix((1, shaped(level(low(noise(0.55, 3040), curve([(0, 400), (0.3, 1800), (0.55, 700)]))), [(0, 0), (0.25, 1), (0.55, 0)])), (0.5, roar(0.6, 3042, 150, 120, 0.7))), 0.5)
save("wings-beat", mix(*[(1, rush(0.50, 3050 + k, [(0, 300), (0.12, 2200), (0.5, 350)], [(0, 0), (0.10, 1), (0.5, 0)]), 0.24 * k) for k in range(3)], (0.7, thud(0.5, 95, 40, 8))), 0.8)
save("captain-swings", mix((1, shaped(resonate(noise(0.5, 3060), lambda t: 420 + 380 * t, 60), [(0, 0), (0.05, 1), (0.5, 0)])), (0.8, rush(1.0, 3062, [(0, 500), (0.5, 2600), (1.0, 600)], [(0, 0), (0.5, 1), (1.0, 0)])), (0.8, voice(0.7, 3064, [(0, 130), (0.2, 210), (0.7, 160)], [(0, 500), (0.2, 950), (0.7, 600)], 0.2), 0.05)), 0.6)
save("gatling-winds", mix((1, shaped(tone(1.0, curve([(0, 60), (0.9, 330), (1.0, 330)]), [(n, 1 / n) for n in range(1, 9)]), [(0, 0), (0.6, 0.8), (1.0, 1)])), (0.6, ratchet(1.0, 3070, 34, 1700))), 0.35)
save("gatling-fires", mix(*[(1, shot(3080 + 3 * k, 88), 0.055 * k) for k in range(9)]), 0.7)
save("dynamite-lit", mix((1, rush(0.9, 3110, [(0, 6000), (0.9, 8000)], [(0, 0), (0.05, 1), (0.8, 0.6), (0.9, 0)])), (0.7, crackle(0.9, 3112, 40, 3800)), (0.5, rush(0.5, 3114, [(0, 500), (0.2, 1700), (0.5, 500)], [(0, 0), (0.2, 1), (0.5, 0)]))), 0.4)
save("relic-dropped", mix((1, clink(0.6, 480, 3120)), (0.8, thud(0.25, 170, 70, 15)), (0.5, clink(0.4, 610, 3122), 0.13)), 0.55)
save("hammer-swings", mix((1, rush(0.42, 3130, [(0, 300), (0.12, 700), (0.26, 3600), (0.42, 700)], [(0, 0), (0.12, 0.35), (0.25, 1), (0.42, 0)])), (0.4, dies_down(tone(0.4, lambda t: 190 + 240 * t), 5))), 0.6)
save("hammer-slams", mix((1, boom(1.3, 3140, 34, 1.0)), (0.7, rubble(1.0, 3142, 44)), (0.7, clink(0.9, 230, 3144)), (0.6, dies_down(crackle(1.1, 3146, 60, 5200), 3)), (0.5, thud(0.8, 300, 28, 5), 0.02)), 0.95)

# --- For all of them ---
save("target-hit", mix((1, bell(0.9, 392, 5)), (0.8, bell(0.9, 587.3, 5), 0.07), (0.5, boom(0.4, 890, 60, 0.5))), 0.65)
save("way-opens", echo(mix((1, tune([(0, 0.22, 392), (0.2, 0.22, 493.9), (0.4, 1.0, 587.3, 392, 784)], horn)), (0.5, rubble(1.3, 900, 26, 120, 600)), (0.5, thud(0.5, 110, 45, 7), 1.25)), 0.5, 0.25), 0.7)
save("relic", echo(tune([(0.09 * k, 1.3, f) for k, f in enumerate((523.3, 659.3, 784, 987.8, 1174.7, 1568))], lambda s, f: bell(s, f, 3.2, 0.7)), 0.7, 0.35, 4000), 0.6)
