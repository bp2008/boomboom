"""Makes the sounds of the werewolf, in assets/sounds/werewolf. Needs nothing but Python.

There are no recordings behind them, so nobody has to be asked or named. Every sound is a throat, a
burst of noise, or both: a buzz that slides up and down, sent through a few resonances, as in a mouth.
The same numbers come out every time.
"""
import math, random

from sound_kit import *

save = into("werewolf")


def howl():
    # The camera has to reach the moon first.
    start, long = 1.15, 2.75
    pitch = curve([(0, 210), (0.35, 330), (0.75, 505), (1.0, 520), (1.7, 500), (2.2, 430), (2.75, 250)])
    loud = [(0, 0), (0.25, 0.45), (0.8, 1.0), (1.8, 0.95), (2.3, 0.55), (2.75, 0)]
    voices = []
    for k, (tune, seed, share, late) in enumerate([(1.0, 1, 1.0, 0.0), (1.012, 2, 0.35, 0.03)]):
        cords = buzz(long, lambda t: pitch(t) * tune, seed, 0.012, 0.35, (0.012, 5.3 + k))
        breath = shaped(noise(long, 10 + seed), [(0, 0.2), (0.6, 0.10), (2.0, 0.12), (2.75, 0.3)])
        # The mouth narrows to an "oo".
        first = curve([(0, 620), (0.8, 560), (1.6, 480), (2.75, 360)])
        x = throat(mix((1, cords), (0.5, breath)), [(first, 110, 1.0), (lambda t: first(t) * 1.9, 160, 0.40), (2500, 320, 0.10)])
        voices.append((share, shaped(level(x), loud), start + late))
    # Far away another one answers.
    far = buzz(1.5, curve([(0, 260), (0.5, 430), (1.0, 440), (1.5, 330)]), 7, 0.01, 0.5, (0.012, 5.0))
    far = shaped(level(low(throat(far, [(520, 120, 1.0), (980, 160, 0.3)]), 1400)), [(0, 0), (0.5, 1), (1.0, 0.8), (1.5, 0)])
    wind = low(resonate(noise(4.6, 20), curve([(0, 300), (2, 480), (4.6, 260)]), 260), 900)
    wind = shaped(level(wind), [(0, 0), (0.6, 1), (3.6, 0.8), (4.6, 0)])
    save("howl", echo(mix(*voices, (0.10, far, 2.75), (0.09, wind)), 0.6, 0.42, 2200), 0.85)


def growl(name, seed, long, base):
    # So low that every single beat can be heard.
    pitch = curve([(0, base), (long * 0.4, base * 1.35), (long, base * 0.85)])
    cords = buzz(long, pitch, seed, 0.16)
    second = buzz(long, lambda t: pitch(t) * 1.51, seed + 1, 0.2)
    breath = noise(long, seed + 2)
    beat = [abs(v) for v in cords]
    breath = [a * (0.25 + min(b, 1.0)) for a, b in zip(breath, beat)]
    x = throat(mix((1, cords), (0.5, second), (0.55, breath)), [(330, 130, 1.0), (760, 170, 0.75), (1500, 260, 0.40), (2700, 420, 0.20)])
    x = shaped(drive(level(x), 2.4), [(0, 0), (0.12, 0.9), (long * 0.5, 1.0), (long * 0.8, 0.6), (long, 0)])
    save(name, echo(x, 0.25, 0.18), 0.8)


def leap():
    grunt = throat(buzz(0.40, curve([(0, 120), (0.12, 210), (0.4, 95)]), 31, 0.12), [(480, 140, 1.0), (1100, 200, 0.6), (2300, 400, 0.25)])
    grunt = shaped(drive(level(grunt), 2.0), [(0, 0), (0.05, 1), (0.25, 0.6), (0.4, 0)])
    rush = resonate(noise(0.62, 32), curve([(0, 350), (0.3, 1100), (0.62, 420)]), 500)
    rush = shaped(level(rush), [(0, 0), (0.28, 0.8), (0.62, 0)])
    thud = shaped(low(noise(0.3, 33), 180), [(0, 1), (0.05, 0.8), (0.3, 0)])
    tone = [math.sin(2 * math.pi * (52 + 60 * math.exp(-i / RATE * 18)) * i / RATE) * math.exp(-i / RATE * 13) for i in range(int(0.35 * RATE))]
    save("leap", echo(mix((0.8, grunt), (0.6, rush, 0.05), (0.5, level(thud), 0.55), (0.9, tone, 0.55)), 0.2, 0.15), 0.85)


def dash():
    # Mostly wind, and a short push of breath at the start.
    rush = resonate(high(noise(0.36, 401), 250), curve([(0, 500), (0.07, 1900), (0.36, 380)]), 700)
    rush = shaped(level(rush), [(0, 0), (0.05, 1), (0.18, 0.55), (0.36, 0)])
    huff = throat(mix((1, buzz(0.20, curve([(0, 105), (0.05, 165), (0.2, 85)]), 402, 0.16)), (0.6, noise(0.20, 403))), [(520, 160, 1.0), (1250, 240, 0.6)])
    huff = shaped(drive(level(huff), 2.0), [(0, 0), (0.03, 1), (0.2, 0)])
    paws = [(0.45, shaped(level(low(noise(0.08, 404 + k), 240)), [(0, 1), (0.02, 0.6), (0.08, 0)]), 0.10 * k) for k in range(4)]
    save("dash", echo(mix((0.9, rush), (0.5, huff), *paws), 0.12, 0.10), 0.7)


def bite(name, seed, base):
    snarl = throat(buzz(0.26, curve([(0, base), (0.1, base * 1.6), (0.26, base * 0.8)]), seed, 0.18), [(560, 150, 1.0), (1350, 220, 0.8), (2600, 420, 0.4)])
    snarl = shaped(drive(level(snarl), 3.0), [(0, 0), (0.03, 0.9), (0.16, 0.8), (0.26, 0)])
    def snap(k):
        # Teeth on teeth.
        x = noise(0.05, seed + 5 + k)
        x = mix((1, resonate(x, 2300 + 500 * k, 240)), (0.8, resonate(x, 3900, 400)), (0.6, resonate(x, 1200, 160)))
        return shaped(level(x), [(0, 1), (0.006, 0.8), (0.05, 0)])
    wet = shaped(level(resonate(noise(0.09, seed + 9), 900, 500)), [(0, 0), (0.02, 1), (0.09, 0)])
    save(name, echo(mix((0.75, snarl), (0.9, snap(0), 0.15), (0.5, snap(1), 0.165), (0.35, wet, 0.17)), 0.12, 0.10), 0.8)


def claw(name, seed, top):
    rush = resonate(high(noise(0.24, seed), 700), curve([(0, 900), (0.10, top), (0.24, 1200)]), 900)
    rush = shaped(level(rush), [(0, 0), (0.07, 1), (0.14, 0.5), (0.24, 0)])
    # Four claws, one after another.
    rips = []
    for k in range(4):
        x = high(noise(0.05, seed + 3 + k), 2200)
        rips.append((0.32, shaped(level(x), [(0, 0), (0.008, 1), (0.05, 0)]), 0.075 + 0.016 * k))
    grunt = throat(buzz(0.2, curve([(0, 100), (0.08, 150), (0.2, 90)]), seed + 9, 0.15), [(450, 140, 1.0), (1000, 200, 0.5)])
    grunt = shaped(drive(level(grunt), 2.0), [(0, 0), (0.04, 1), (0.2, 0)])
    save(name, echo(mix((0.8, rush), *rips, (0.35, grunt)), 0.1, 0.08), 0.7)


def smash(name, seed):
    # Wood that splits, and what falls down afterwards.
    dice, parts = random.Random(seed), []
    crack = mix((1, resonate(noise(0.10, seed + 1), 850, 200)), (0.8, resonate(noise(0.10, seed + 2), 1900, 300)), (0.6, high(noise(0.10, seed + 3), 2500)))
    parts.append((1.0, shaped(level(crack), [(0, 1), (0.02, 0.6), (0.10, 0)]), 0.0))
    thud = [math.sin(2 * math.pi * (70 + 70 * math.exp(-i / RATE * 25)) * i / RATE) * math.exp(-i / RATE * 16) for i in range(int(0.25 * RATE))]
    parts.append((0.8, thud, 0.0))
    for k in range(13):
        t = 0.05 + dice.random() ** 1.5 * 0.42
        bit = resonate(noise(0.04, seed + 10 + k), dice.uniform(700, 3000), 140)
        parts.append((0.55 * math.exp(-t * 4), shaped(level(bit), [(0, 1), (0.01, 0.5), (0.04, 0)]), t))
    save(name, echo(mix(*parts), 0.15, 0.12), 0.8)


def hurt(name, seed, top):
    pitch = curve([(0, top * 0.75), (0.06, top), (0.18, top * 0.7), (0.36, top * 0.42)])
    x = mix((1, buzz(0.36, pitch, seed, 0.05, 0.15)), (0.35, shaped(noise(0.36, seed + 1), [(0, 0.5), (0.36, 1)])))
    x = throat(x, [(curve([(0, 700), (0.1, 950), (0.36, 500)]), 150, 1.0), (1700, 240, 0.6), (2900, 420, 0.25)])
    x = shaped(drive(level(x), 1.8), [(0, 0), (0.02, 1), (0.16, 0.8), (0.36, 0)])
    save(name, echo(x, 0.15, 0.14), 0.75)


def dies():
    long = 1.75
    pitch = curve([(0, 300), (0.15, 420), (0.6, 330), (1.1, 190), (1.75, 80)])
    x = mix((1, buzz(long, pitch, 71, 0.05, 0.2, (0.02, 7.0))), (0.4, shaped(noise(long, 72), [(0, 0.3), (1.0, 0.6), (long, 1)])))
    x = throat(x, [(curve([(0, 800), (0.3, 900), (1.2, 520), (long, 330)]), 140, 1.0), (1500, 220, 0.45), (2700, 400, 0.2)])
    x = shaped(drive(level(x), 1.6), [(0, 0), (0.05, 1), (0.7, 0.8), (1.3, 0.4), (long, 0)])
    thud = shaped(level(low(noise(0.35, 73), 160)), [(0, 1), (0.06, 0.7), (0.35, 0)])
    save("dies", echo(mix((1, x), (0.7, thud, 1.35)), 0.4, 0.28), 0.85)


def transform():
    long = 1.7
    pitch = curve([(0, 150), (0.4, 130), (0.8, 85), (1.15, 70), (1.7, 105)])
    x = mix((1, buzz(long, pitch, 81, 0.14)), (0.45, noise(long, 82)))
    # From a voice to a growl to a roar.
    x = throat(x, [(curve([(0, 420), (0.8, 380), (1.3, 700), (1.7, 520)]), 140, 1.0), (curve([(0, 1200), (1.3, 1500), (1.7, 1200)]), 220, 0.7), (2600, 420, 0.3)])
    x = shaped(drive(level(x), 2.6), [(0, 0), (0.15, 0.5), (0.7, 0.55), (1.15, 1.0), (1.4, 0.9), (long, 0)])
    dice, cracks = random.Random(83), []
    for k in range(7):
        bit = resonate(noise(0.03, 90 + k), dice.uniform(900, 2400), 120)
        cracks.append((0.5, shaped(level(bit), [(0, 1), (0.008, 0.5), (0.03, 0)]), 0.12 + 0.11 * k + dice.uniform(-0.03, 0.03)))
    save("transform", echo(mix((1, x), *cracks), 0.35, 0.22), 0.85)


def torches_out():
    long = 1.1
    dice = random.Random(101)
    hiss = high(noise(long, 102), 1500)
    # Gasps for air three times, and is gone.
    beat = curve([(0, 1), (0.10, 0.25), (0.20, 0.9), (0.32, 0.15), (0.46, 0.65), (0.60, 0.08), (0.72, 0.45), (1.1, 0)])
    hiss = [v * beat(i / RATE) for i, v in enumerate(hiss)]
    roar = low(noise(long, 103), curve([(0, 420), (1.1, 120)]))
    roar = [v * beat(i / RATE) for i, v in enumerate(level(roar))]
    pops = [(0.35, shaped(level(resonate(noise(0.02, 110 + k), dice.uniform(800, 2600), 200)), [(0, 1), (0.02, 0)]), dice.uniform(0, 0.8)) for k in range(9)]
    save("torches-out", echo(mix((0.30, level(hiss)), (0.9, roar), *pops), 0.2, 0.2), 0.7)


def torches_lit():
    long = 0.95
    dice = random.Random(121)
    whoosh = low(noise(long, 122), curve([(0, 250), (0.16, 1500), (0.5, 600), (long, 260)]))
    whoosh = shaped(level(whoosh), [(0, 0), (0.12, 1), (0.35, 0.55), (long, 0)])
    pops = [(0.30, shaped(level(resonate(noise(0.02, 130 + k), dice.uniform(900, 3000), 200)), [(0, 1), (0.02, 0)]), dice.uniform(0.15, 0.85)) for k in range(12)]
    save("torches-lit", echo(mix((1, whoosh), *pops), 0.15, 0.12), 0.75)


howl()
growl("growl-1", 41, 1.05, 52)
growl("growl-2", 51, 0.85, 61)
leap()
dash()
bite("bite-1", 141, 120)
bite("bite-2", 161, 104)
claw("claw-1", 181, 3400)
claw("claw-2", 201, 2800)
smash("smash-1", 221)
smash("smash-2", 261)
hurt("hurt-1", 301, 520)
hurt("hurt-2", 311, 440)
dies()
transform()
torches_out()
torches_lit()
