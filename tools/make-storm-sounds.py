"""Makes the sounds of thunderstorms, in assets/sounds/storm. Needs nothing but Python.

There are no recordings behind them, so nobody has to be asked or named. The same numbers come out
every time.
"""
import math, random

from sound_kit import *

save = into("storm")


def boom(seconds, low_end, start, fall):
    """The air that gets pushed away."""
    phase, out = 0.0, []
    for i in range(int(seconds * RATE)):
        t = i / RATE
        phase += (low_end + start * math.exp(-t * fall)) / RATE
        out.append(math.sin(2 * math.pi * phase) * math.exp(-t * 5.5))
    return out


def crack(name, seed):
    # Tears the air: many small bangs, closer and closer together, and then the large one.
    dice, parts = random.Random(seed), []
    t = 0.0
    for k in range(dice.randint(5, 9)):
        bang = high(noise(0.05, seed * 50 + k), 500)
        parts.append((dice.uniform(0.25, 0.6), shaped(level(bang), [(0, 1), (0.006, 0.6), (0.05, 0)]), t))
        t += dice.uniform(0.004, 0.022)
    main = noise(0.75, seed + 1000)
    main = low(main, curve([(0, 9000), (0.05, 5200), (0.2, 1500), (0.75, 260)]))
    main = shaped(level(main), [(0, 1), (0.03, 0.8), (0.12, 0.42), (0.35, 0.16), (0.75, 0)])
    parts += [(1.5, main, t), (1.0, boom(0.7, 44, 110, 22), t)]
    # It comes back from somewhere.
    again = shaped(level(low(noise(0.5, seed + 1001), 900)), [(0, 0.8), (0.1, 0.4), (0.5, 0)])
    parts += [(0.5, again, t + dice.uniform(0.10, 0.16)), (0.32, again, t + dice.uniform(0.22, 0.34))]
    save(name, echo(drive(level(mix(*parts)), 3.2), 0.7, 0.22, 1300), 0.97)


def rolls(seconds, seed, count, dark, first):
    """Thunder from all along the lightning, some of which was further away and comes later."""
    dice = random.Random(seed)
    swells = []
    for k in range(count):
        at = first + (seconds * 0.72 - first) * (k + dice.uniform(0, 0.8)) / count
        swells.append((at, dice.uniform(0.45, 1.0) * math.exp(-at / seconds * 1.7), dice.uniform(0.05, 0.16), dice.uniform(0.35, 0.95)))

    def loud(t):
        total = 0.10 * math.exp(-t / seconds * 2)
        for at, force, rise, fall in swells:
            if t > at:
                total += force * (1 - math.exp(-(t - at) / rise)) * math.exp(-(t - at) / fall)
        return total * min(1.0, (seconds - t) / (seconds * 0.35))

    cut = lambda t: dark * (0.35 + 0.65 * math.exp(-t / seconds * 2.2))
    # Two filters in a row, or it would hiss.
    x = low(low(noise(seconds, seed + 1), cut), cut)
    # More than small speakers would let through of the very low part alone.
    grumble = resonate(noise(seconds, seed + 2), curve([(0, 150), (seconds * 0.4, 105), (seconds, 70)]), 75)
    deep = resonate(noise(seconds, seed + 3), 48, 26)
    x = mix((1.0, level(x)), (0.75, level(grumble)), (0.6, level(deep)))
    return [v * loud(i / RATE) for i, v in enumerate(x)]


def thunder(name, seed, seconds):
    save(name, echo(drive(level(rolls(seconds, seed, 9, 620, 0.12)), 2.6), 0.9, 0.35, 700), 0.95)


def far(name, seed, seconds):
    save(name, echo(drive(level(rolls(seconds, seed, 5, 210, 0.3)), 1.5), 0.8, 0.45, 400), 0.75)


def rain():
    # Goes round, so its end has to run into its start.
    seconds, over = 5.0, 0.8
    long = seconds + over
    hiss = mix((1.0, level(resonate(high(noise(long, 701), 700), 2300, 2600))), (0.5, level(low(noise(long, 702), 500))))
    dice = random.Random(703)
    drops = []
    for k in range(260):
        bit = shaped(resonate(noise(0.02, 800 + k), dice.uniform(900, 3600), 260), [(0, 1), (0.02, 0)])
        drops.append((dice.uniform(0.04, 0.22), level(bit), dice.uniform(0, long - 0.03)))
    x = mix((0.5, level(hiss)), *drops)[: int(long * RATE)]
    n, k = int(seconds * RATE), int(over * RATE)
    for i in range(k):
        share = i / k
        x[i] = x[i] * math.sqrt(share) + x[n + i] * math.sqrt(1 - share)
    save("rain", x[:n], 0.6, fades=False)


for i, seed in enumerate([11, 23, 37, 58]):
    crack(f"crack-{i + 1}", seed)
for i, (seed, seconds) in enumerate([(201, 6.0), (223, 7.5), (247, 5.0)]):
    thunder(f"thunder-{i + 1}", seed, seconds)
for i, (seed, seconds) in enumerate([(301, 5.0), (331, 6.5)]):
    far(f"far-{i + 1}", seed, seconds)
rain()
