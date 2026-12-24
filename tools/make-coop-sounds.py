"""Makes the sounds of the co-op levels, in assets/sounds/coop. Needs nothing but Python."""
import math, random
from sound_kit import RATE, buzz, curve, drive, echo, high, into, level, low, mix, noise, resonate, shaped, throat

save = into("coop")


def tone(seconds, pitch, overtones=((1, 1.0),)):
    pitch = pitch if callable(pitch) else (lambda _, p=pitch: p)
    out, phase = [], 0.0
    for i in range(int(seconds * RATE)):
        phase += pitch(i / RATE) / RATE
        out.append(sum(k * math.sin(2 * math.pi * phase * n) for n, k in overtones))
    return out


def dies_down(x, speed):
    return [v * math.exp(-i / RATE * speed) for i, v in enumerate(x)]


def bell(seconds, pitch, speed):
    return mix(*[(k, dies_down(tone(seconds, pitch * r), speed * (0.6 + r * 0.4))) for r, k in [(1, 1.0), (2.0, 0.45), (3.01, 0.25), (5.4, 0.12)]])


def thud(seconds, top, bottom, speed):
    return dies_down(tone(seconds, lambda t: bottom + (top - bottom) * math.exp(-t * 20)), speed)


def rubble(seconds, seed, count):
    dice = random.Random(seed)
    parts = []
    for k in range(count):
        at = dice.random() ** 1.5 * seconds
        bit = resonate(noise(0.04, seed + 10 + k), dice.uniform(220, 1300), 170)
        parts.append((dice.uniform(0.25, 1.0) * math.exp(-at * 1.2), shaped(level(bit), [(0, 1), (0.012, 0.5), (0.04, 0)]), at))
    return mix(*parts)


def horn(seconds, pitch):
    """Brass: the louder, the brighter."""
    x = tone(seconds, lambda t: pitch * (1 + 0.004 * math.sin(2 * math.pi * 5.2 * t) * min(1, t * 2)), [(n, 1 / n ** 1.1) for n in range(1, 9)])
    x = low(x, curve([(0, 500), (0.07, 3200), (seconds * 0.6, 2200), (seconds, 700)]))
    return shaped(level(x), [(0, 0), (0.03, 1), (seconds * 0.75, 0.75), (seconds, 0)])


def chord(seconds, *pitches):
    return mix(*[(1 / len(pitches), horn(seconds, p)) for p in pitches])


def roar(seconds, seed, top, bottom, open_=1.0):
    pitch = curve([(0, top * 0.6), (seconds * 0.22, top), (seconds * 0.6, top * 0.82), (seconds, bottom)])
    cords = mix((1, buzz(seconds, pitch, seed, 0.30)), (0.8, buzz(seconds, lambda t: pitch(t) * 0.503, seed + 1, 0.35)), (0.55, noise(seconds, seed + 2)))
    mouth = curve([(0, 260), (seconds * 0.25, 720 * open_), (seconds * 0.6, 600 * open_), (seconds, 280)])
    x = throat(cords, [(mouth, 130, 1.0), (lambda t: mouth(t) * 1.9, 210, 0.7), (2500, 500, 0.22)])
    below = tone(seconds, lambda t: pitch(t) * 0.5)
    return shaped(drive(mix((1, level(x)), (0.45, below)), 2.4), [(0, 0), (seconds * 0.10, 1), (seconds * 0.65, 0.85), (seconds, 0)])


def shriek(seconds, seed, top):
    pitch = curve([(0, top * 0.7), (seconds * 0.2, top), (seconds * 0.5, top * 0.9), (seconds, top * 0.5)])
    x = mix((1, buzz(seconds, lambda t: pitch(t) * (1 + 0.07 * math.sin(2 * math.pi * 31 * t)), seed, 0.2)), (0.5, noise(seconds, seed + 1)))
    x = throat(x, [(1250, 220, 1.0), (2700, 380, 0.8), (640, 180, 0.4)])
    return shaped(drive(level(x), 2.0), [(0, 0), (0.05, 1), (seconds * 0.6, 0.6), (seconds, 0)])


# --- A wave of aliens: first a warning, and then those it was about ---
alarm = mix((1, dies_down(tone(0.5, 311, [(1, 1), (2, 0.4), (3, 0.3)]), 5)), (1, dies_down(tone(0.7, 293.7, [(1, 1), (2, 0.4), (3, 0.3)]), 4), 0.26))
save("aliens-come-1", echo(mix((0.55, alarm), (0.9, shriek(0.8, 10, 520), 0.45), (0.5, shriek(0.6, 20, 640), 0.85), (0.5, shriek(0.7, 30, 430), 1.05)), 0.8, 0.40, 2200), 0.8)
save("aliens-come-2", echo(mix((0.55, alarm), (0.9, shriek(0.7, 40, 600), 0.45), (0.6, roar(0.9, 50, 150, 80), 0.7), (0.4, shriek(0.6, 60, 480), 1.15)), 0.8, 0.40, 2200), 0.8)

# --- Back among the living ---
notes = [523.3, 659.3, 784.0, 1046.5, 1318.5]
rise = mix(*[(0.8, bell(1.5, p, 2.6), 0.085 * k) for k, p in enumerate(notes)])
sing = mix(*[(0.33, throat(buzz(1.7, lambda _, p=p: p, 100 + k, 0.02, 0.2, (0.006, 5.0)), [(700, 140, 1.0), (1150, 180, 0.6), (2700, 400, 0.15)])) for k, p in enumerate([261.6, 329.6, 392.0, 523.3])])
sing = shaped(level(sing), [(0, 0), (0.45, 1), (1.0, 0.7), (1.7, 0)])
air = shaped(level(high(noise(1.0, 70), 3200)), [(0, 0), (0.4, 1), (1.0, 0)])
save("resurrected", echo(mix((0.7, rise), (0.55, sing), (0.12, air)), 0.8, 0.32, 3600), 0.75)

# --- On to the next stage ---
steps = mix(*[(0.8 - 0.1 * k, thud(0.2, 170, 70, 18), 0.20 * k) for k in range(5)])
wind = shaped(level(resonate(noise(1.8, 80), curve([(0, 260), (0.9, 720), (1.8, 190)]), 160)), [(0, 0), (0.9, 1), (1.8, 0)])
call = mix((1, chord(0.28, 196, 293.7)), (1, chord(1.0, 261.6, 392, 523.3), 0.27))
save("stage-left", echo(mix((0.75, call), (0.5, wind), (0.5, steps, 0.2)), 0.9, 0.38, 1800), 0.75)

# --- The boss ---
save("boss-roars", echo(mix((1, roar(2.0, 200, 105, 46), 0.45), (0.6, thud(0.7, 90, 32, 6), 0.4), (0.35, rubble(1.5, 210, 20), 0.8)), 1.1, 0.36, 1500), 0.95)
for name, seed, top in [("boss-hurt-1", 230, 150), ("boss-hurt-2", 240, 128), ("boss-hurt-3", 250, 170)]:
    save(name, echo(roar(0.5, seed, top, 70, 0.9), 0.3, 0.22, 1700), 0.75)
# It falls after a second. Whoever has brought it down gets a fanfare, once the dust has settled.
fall = mix((1, roar(1.5, 260, 135, 34)), (1.1, thud(1.0, 120, 28, 4.5), 1.15), (0.55, shaped(level(low(noise(1.0, 270), 420)), [(0, 1), (0.3, 0.5), (1.0, 0)]), 1.15), (0.6, rubble(1.0, 280, 26), 1.2))
fanfare = mix(
    (0.8, chord(0.16, 392, 523.3), 0.0), (0.8, chord(0.16, 392, 523.3), 0.18), (0.8, chord(0.16, 392, 523.3), 0.36),
    (1.0, chord(0.50, 392, 523.3, 659.3), 0.54), (0.9, chord(0.32, 349.2, 466.2, 587.3), 1.08), (1.0, chord(0.32, 392, 523.3, 659.3), 1.42),
    (1.2, chord(1.7, 261.6, 392, 523.3, 784.0), 1.78), (0.35, mix(*[(1, bell(1.4, p, 3), 0.07 * k) for k, p in enumerate(notes)]), 1.85), (0.5, thud(0.5, 110, 65, 7), 1.78),
)
save("boss-dies", echo(mix((0.9, level(fall)), (0.62, level(fanfare), 2.35)), 0.9, 0.28, 2400), 0.95)

# --- Nobody is left ---
sad = mix((1, chord(0.5, 220, 261.6, 329.6)), (1, chord(0.5, 207.7, 246.9, 311.1), 0.5), (1, chord(0.5, 196, 233.1, 293.7), 1.0), (1.1, chord(1.7, 146.8, 174.6, 220), 1.5), (0.7, thud(1.0, 80, 38, 4), 1.5))
save("all-dead", echo(sad, 0.9, 0.34, 1500), 0.7)
