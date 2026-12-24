"""What the scripts that make sounds have in common. Needs nothing but Python."""
import math, os, random, struct, wave

RATE = 22050
SOUNDS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "sounds")


def curve(points):
    """A line through (seconds, value), smooth at the points."""
    def at(t):
        if t <= points[0][0]:
            return points[0][1]
        for (a, x), (b, y) in zip(points, points[1:]):
            if t < b:
                k = (t - a) / (b - a)
                return x + (y - x) * k * k * (3 - 2 * k)
        return points[-1][1]
    return at


def silence(seconds):
    return [0.0] * int(seconds * RATE)


def noise(seconds, seed):
    dice = random.Random(seed)
    return [dice.uniform(-1, 1) for _ in range(int(seconds * RATE))]


def buzz(seconds, pitch, seed, rough=0.0, soft=0.0, vibrato=(0.0, 5.0)):
    """What vocal cords do: a wave with all overtones. `rough` makes every period a little different."""
    dice, out, phase, last, k = random.Random(seed), [], 0.0, 0.0, 1.0
    drift = 0.0
    for i in range(int(seconds * RATE)):
        t = i / RATE
        drift += (dice.uniform(-1, 1) - drift) * 0.002
        f = pitch(t) * (1 + vibrato[0] * math.sin(2 * math.pi * vibrato[1] * t) + drift * 0.08) * k
        phase += f / RATE
        if phase >= 1:
            phase -= 1
            k = 1 + dice.uniform(-rough, rough)
        # Opens slowly and snaps shut.
        v = math.sin(math.pi * phase / 0.7) ** 2 if phase < 0.7 else 0.0
        wave_ = v - last
        last = v
        out.append(wave_ * 9 * (1 - soft) + soft * math.sin(2 * math.pi * phase))
    return out


def resonate(x, centre, width):
    """Lets one pitch ring, which may move."""
    centre = centre if callable(centre) else (lambda _, c=centre: c)
    y1 = y2 = 0.0
    out = []
    r = math.exp(-math.pi * width / RATE)
    for i, v in enumerate(x):
        c = 2 * r * math.cos(2 * math.pi * min(centre(i / RATE), RATE * 0.45) / RATE)
        y = (1 - r) * v * 2 + c * y1 - r * r * y2
        y2, y1 = y1, y
        out.append(y)
    return out


def low(x, cut):
    cut = cut if callable(cut) else (lambda _, c=cut: c)
    y, out = 0.0, []
    for i, v in enumerate(x):
        y += (v - y) * (1 - math.exp(-2 * math.pi * cut(i / RATE) / RATE))
        out.append(y)
    return out


def high(x, cut):
    return [a - b for a, b in zip(x, low(x, cut))]


def shaped(x, points):
    at = curve(points)
    return [v * at(i / RATE) for i, v in enumerate(x)]


def mix(*parts):
    """Parts are (loudness, samples) or (loudness, samples, start in seconds)."""
    parts = [(p + (0.0,))[:3] for p in parts]
    out = [0.0] * max(int(s * RATE) + len(x) for _, x, s in parts)
    for k, x, s in parts:
        s = int(s * RATE)
        for i, v in enumerate(x):
            out[s + i] += k * v
    return out


def level(x):
    most = max(abs(v) for v in x) or 1.0
    return [v / most for v in x]


def drive(x, amount):
    return [math.tanh(v * amount) for v in x]


def echo(x, tail, share, dark=2500):
    """A forest around it."""
    x = x + silence(tail)
    wet = [0.0] * len(x)
    for delay, keep in [(0.0297, 0.80), (0.0371, 0.78), (0.0411, 0.76), (0.0533, 0.74), (0.0797, 0.70)]:
        d, line, damp = int(delay * RATE), [0.0] * int(delay * RATE), 0.0
        for i, v in enumerate(x):
            y = line[i % d]
            damp += (y - damp) * (1 - math.exp(-2 * math.pi * dark / RATE))
            line[i % d] = v + damp * keep
            wet[i] += y / 5
    for delay in (0.0051, 0.0127):
        d, line = int(delay * RATE), [0.0] * int(delay * RATE)
        for i, v in enumerate(wet):
            y = line[i % d]
            line[i % d] = v + y * 0.6
            wet[i] = y - 0.6 * line[i % d]
    return mix((1 - share, x), (share * 1.8, wet))


def throat(x, formants):
    """A mouth: a few resonances side by side."""
    return mix(*[(k, resonate(x, c, w)) for c, w, k in formants])


def into(folder):
    """How to save sounds in this folder of assets/sounds."""
    folder = os.path.join(SOUNDS, folder)

    def save(name, x, loud, fades=True):
        x = level(x)
        edge = int(0.004 * RATE) if fades else 0
        for i in range(min(edge, len(x))):
            x[-1 - i] *= i / edge
        os.makedirs(folder, exist_ok=True)
        path = os.path.join(folder, name + ".wav")
        with wave.open(path, "wb") as f:
            f.setnchannels(1)
            f.setsampwidth(2)
            f.setframerate(RATE)
            f.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, v * loud)) * 32767)) for v in x))
        print(f"{name:12} {len(x) / RATE:5.2f} s")

    return save
