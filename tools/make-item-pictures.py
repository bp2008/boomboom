"""Puts the pictures of the newer items into assets/pictures/sprites.png, below, and their places into sprites.pack.

They can be changed here and put in again. Needs nothing but Python."""
import os, re, struct, zlib

PICTURES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "pictures")
# Where they go, which nothing else uses: the first one's corner, and the way to the next. Ten in a row.
LEFT, TOP, STEP = 789, 40, 23

COLOURS = {
    "k": (24, 18, 18), "K": (62, 56, 58), "g": (120, 120, 126), "G": (186, 188, 196), "w": (255, 255, 255),
    "r": (196, 20, 16), "R": (255, 84, 60), "y": (255, 214, 20), "Y": (255, 244, 150), "o": (255, 138, 10),
    "b": (20, 66, 220), "c": (70, 200, 255), "e": (20, 110, 30), "E": (90, 200, 60), "l": (190, 240, 120),
    "n": (96, 58, 24), "N": (178, 124, 66), "s": (226, 178, 112), "p": (255, 130, 190), "v": (110, 40, 150), "L": (112, 76, 84), "P": (150, 24, 44),
    "V": (170, 92, 236), "W": (255, 255, 255),
}

# Number of the picture, frame, background, and 14 rows of 14. A dot is the background. Without a frame, nothing is
# drawn behind it.
ITEMS = [
    (31, (0, 0, 255), (0, 70, 110), """
......kk......
.....kGGk..k..
......kk..kGk.
....kkkkkk.k..
...kGwwwwGk...
..kGwwkwwwGk..
.kGwwwkwwwwGk.
.kwwwwkwwwwwk.
.kwgwwkrrwgwk.
.kwwwwwwwwwwk.
.kGwwwwwwwwGk.
..kGwwgwwwGk..
...kGwwwwGk...
....kkkkkk....
"""),
    # The glutton.
    (32, (255, 255, 255), (60, 14, 20), """
.w..........w.
.ww.vvvvvv.ww.
..wvVVVVVVvw..
..vVVyyyyVVv..
.vVyVykkyVyVv.
.vVyVykkyVyVv.
vVVVVyyyyVVVVv
vVVVVVVVVVVVVv
vwPwwPwwPwwPwv
vPwPPwPPwPPwPv
.vwPPwppwPPwv.
.vVwwVwwVwwVv.
..vvVVVVVVvv..
....vvvvvv....
"""),
    (33, (0, 0, 255), (150, 20, 20), """
..............
....eeeeee....
...eEEllEEe...
..eEeEEEEeEe..
.eEEEeEEeEEEe.
.eEEEEeeEEEEe.
eElEEeEEeEElEe
eEEEeEEEEeEEEe
eEeeEEllEEeeEe
.eEEeEEEEeEEe.
.wsEEeeeeEEsw.
..wsssssssws..
...ww.ww.ww...
..............
"""),
    (34, (255, 255, 255), (150, 20, 20), """
..........o...
.........Yoy..
.....KggK.o...
....kKKKKk....
..kkGwwKGGkk..
.kGwwwGKGGGgk.
.kwwwGGKGGggk.
kGKwGGGKGGgKgk
kGGKKKKKKKKggk
kGGGgKGGgKgggk
.kGGgKGgggKgk.
.kgGgKgggggKk.
..kkgKggggkk..
....kkkkkk....
"""),
    (35, (0, 0, 255), (52, 20, 70), """
.....nnnn...G.
....nssssn.Gr.
...nskssksnG..
...nsssssGn...
...nskkkGsn...
....nssGsn....
.nnnnnssnnnnn.
nssssrssrssssn
.nnnsssrssnnn.
...nssrrrsn...
...nsssrssn...
..nssnnnnssn..
..nssn..nssn..
..nnn....nnn..
"""),
    (36, (0, 0, 255), (30, 60, 110), """
..............
.....rrrr.....
....rRRrrr....
...rRRrrrrr...
..rRRyyyrrrr..
..rRryryrrrr..
..rRryyyrrrr..
..rrrryrrrrr..
.kkkkkkkkkkkk.
RRRRRRRRRRRRRR
.rrrrrrrrrrrr.
...sksssks....
...ssssssss...
..............
"""),
    (37, (255, 255, 255), (30, 60, 110), """
...kkkkk......
..kk..kGG.....
.kk.kkkkkkk...
.k...kGGk..ww.
.k..rrrrrrwwww
.k.rRRrrrrr.w.
.k.rRwwwwrr...
.k.rRwrrwrr...
.k.rRwwwwrr...
.kkrRrrrrrr...
...rRrrrrrr...
...rRrrrrrr...
...rrrrrrrr...
...kkkkkkkk...
"""),
    (38, (0, 0, 255), (40, 14, 60), """
.....wwww.....
...wwwwwwww...
..wwwwwwwwww..
..wwkkwwkkww..
.wwwkkwwkkwww.
.wwwwwwwwwwww.
GwwwkkkkkkwwwG
GwwwkppppkwwwG
.wwwwkppkwwww.
.GwwwwkkwwwwG.
..GwwwwwwwwG..
...GGwwwwwwGw.
.....GGwwwwww.
........GGww..
"""),
    (39, (255, 255, 255), (70, 110, 160), """
r....kkkk....r
rr..kRrrrk..rr
rRr.kYyyyk.rRr
rRRrkYyykkrRRr
.rRrkYkkykrRr.
..rrkkyyykrr..
....kYyyyk....
...kkkkkkkk...
...kGgggGgk...
....GGgggg....
.....gGGg.....
nn...GGgg...nn
NNnn..gG..nnNN
NNNNnn..nnNNNN
"""),
    (41, None, None, """
.........o....
........nYo...
.....KggKn....
...kkKKKKkk...
..kGwwKGGGgk..
.kGwwwGKGGGgk.
.kwwwGGKGGggk.
kGKGGGGKGGgKgk
kGGKKKKKKKKggk
kGGGgKGGgKgggk
.kGGgKGgggKgk.
.kgGgKgggggKk.
..kkgKggggkk..
....kkkkkk....
"""),
    (42, (255, 214, 20), (30, 110, 200), """
..............
.....yYYy.....
....y....y....
.....yyyy.....
..............
ww..rr..rr..ww
www.rRrrRr.www
GwwrRwRRRRrwwG
.wwrRRRRRRrww.
.GwwrRRRRrwwG.
..GwwrRRrwwG..
...Gw.rr.wG...
.....Y..Y.....
..............
"""),
    # An imp, in white.
    (43, None, None, """
.w..........w.
.Gw........wG.
..GwwwwwwwwG..
..wwwwwwwwww..
wwwkwwwwwwkwww
.wwwkkwwkkwww.
..wwWkwwkWww..
..wwwwwwwwww..
..wwkwkkwkww..
...wwkkkkww...
G...wwwwww...G
wGG.gwwwwg.GGw
.www.wwww.www.
....gg..gg....
"""),
    # What can only be found on the co-op levels: a hand cannon, a hammer with lightning, and a revolver.
    (44, (255, 214, 20), (24, 60, 84), """
..............
..kkkkkkkkkk..
.kNsssssssssk.
.kNNyNNNyNNkkk
.kNNyNNNyNkKKk
.kNNyNNNyNkKKk
.knnynnnynnkkk
..kkkkkkkkkk..
...knNnk......
..knNnk..o.o..
..knnk..oRYRo.
.knNk....oYo..
.knk....o.R.o.
..k...........
"""),
    (45, (255, 214, 20), (30, 26, 70), """
.Y..........c.
..c.kkkkkk..Y.
...kGGwwGGk...
.YckGwccwGkc..
...kGwcYcGk..Y
..ckGwccwGkc..
.Y.kgGGGGgk...
....kkyykk..c.
.c....nN...Y..
......yN......
...Y..nN...c..
......yN......
......nN......
.....kkkk.....
"""),
    (46, (255, 214, 20), (110, 44, 18), """
..............
............k.
.kkkkkkkkkkkk.
kGwwwwwwGGGGGk
kGGGGGkgkgkggk
.kkkkkkGgGgGk.
......kgkgkgkk
......kGgGgkNk
.....kykkkknNk
......kk..knNk
..........knnk
.........knNNk
.........knnnk
..........kkk.
"""),
    (40, None, None, """
..s..s..s..s..
.s.ss.ss.ss.s.
.s.PRPppPRP.s.
.sPRpkkkkpRPs.
..kPRppppRPk..
.kLPPRRRRPPLk.
.kLLkPPPPkLLk.
kLlLLkLLkLlLLk
kLLkLLLLLLkLLk
kLLLkLLLLkLLLk
kkLLLkLLkLLLkk
kKkLLLkkLLLkKk
KkKkkLLLLkkKkK
kK.KkkkkkkK.Kk
"""),
    (47, (255, 255, 255), (30, 90, 60), """
..............
.........kkk..
.......kkNNNk.
.....kkNNssNk.
....kNNssNNk..
...kNssNNkk...
..kNsNNkk.....
..kNsNk.......
..krRrk.......
..kNsNk.......
..kNsNNk......
...kNsNNk.....
...kNNsNk.....
....kkkk......
"""),
    # The bubble blaster, and a piece of a puzzle.
    (48, (255, 200, 40), (110, 30, 90), """
.........ccc..
.cc.....cwwwc.
cwwc....cwccwc
cwcc....cwcccc
.cc..cc..cccc.
....cwcc......
.....cc.rr....
...bbbb.r.r...
..bcwcbyr..r..
ooobcbyyr..r..
ooooooyyr..r..
.oobbb..r.r...
.ob.b...rr....
.oo...........
"""),
    (49, (255, 200, 40), (20, 50, 100), """
.....rrr......
.....rRr......
....rrRrr.....
rrrrrRRRrrr...
rRRRRRRRRRr...
rRRRwRRRRRrrr.
rRRwwwRRRRRRRr
rRwwwwwRRRRRRr
rRRwwwRRRRrrr.
rRRwRwRRRRr...
rRRRRRRRRRr...
rRRrrrRRRRr...
rrrr.rrrrrr...
..............
"""),
    # The rail gun, with its coils, and what comes out of it.
    (50, (120, 220, 255), (24, 30, 60), """
..............
...........w..
..........cww.
.GGGGGGGGccwwc
.ggNggNggcWWWW
.ggNggNggcWWWW
.GGGGGGGGccwwc
.kkkkkk...cww.
.kyyK......w..
.kKK..........
.kKK..........
.kKK..........
.kkk..........
..............
"""),
    # A power cell.
    (51, (90, 220, 255), (16, 34, 70), """
.....kkkk.....
....k....k....
...kkkkkkkk...
...yGGGGGGy...
...kkkkkkkk...
...GcWcccbG...
...GcWcccbG...
...GcWyycbG...
...GcyyccbG...
...GcWcccbG...
...kkkkkkkk...
...yGGGGGGy...
...kkkkkkkk...
..............
"""),
    # The trident, and the wave that it makes.
    (52, (255, 214, 20), (10, 52, 84), """
........y..y..
.......yYyyYy.
........y..yYy
..cc.....yy.y.
.cWWc...nyYy..
cWccWc.nn.y...
Wc..cW.n......
W..c.Wnn......
.cWWcnn.......
cWccWc..cc....
Wc..nnc.WWc...
W..nn.WccWWc..
bbnnbbbWWbbbbb
bbnbbbbbbbbbbb
"""),
    # The grapnel, with its rope.
    (53, (255, 214, 20), (88, 150, 206), """
..........G..G
......GG..wG.G
.......GwwGwG.
........wGwG..
..WW...swwGw..
.WWWW.s..GG.G.
WWWWWs....GG..
....s....WW...
.yynn...WWWW..
.yoynn.WWWWWW.
..yoyn........
..nyoy........
.nnn.y........
.nn...........
"""),
    # The magic wand, with stars.
    (54, (255, 214, 20), (96, 30, 130), """
..........y...
...W......y...
..WWW...yyYyy.
...W.....yYy..
.........yyyy.
........ny..y.
.......kk.....
..p...kk....W.
.....kk....WWW
....kk......W.
...kk..c......
..kk..........
.WW.......p...
.W............
"""),

]


def read(path):
    data = open(path, "rb").read()
    at, packed = 8, b""
    while at < len(data):
        size, kind = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + size]
        if kind == b"IHDR":
            wide, high, depth, colour, _, _, interlaced = struct.unpack(">IIBBBBB", body)
            assert (depth, colour, interlaced) == (8, 6, 0), "only plain RGBA"
        elif kind == b"IDAT":
            packed += body
        at += size + 12
    raw, line, rows = zlib.decompress(packed), wide * 4, [bytearray(wide * 4)]
    for y in range(high):
        filter_, row, above = raw[y * (line + 1)], bytearray(raw[y * (line + 1) + 1:(y + 1) * (line + 1)]), rows[-1]
        for i in range(line):
            a, b, c = (row[i - 4] if i >= 4 else 0), above[i], (above[i - 4] if i >= 4 else 0)
            if filter_ == 1:
                row[i] = (row[i] + a) & 255
            elif filter_ == 2:
                row[i] = (row[i] + b) & 255
            elif filter_ == 3:
                row[i] = (row[i] + (a + b) // 2) & 255
            elif filter_ == 4:
                p = a + b - c
                near = min((abs(p - a), 0, a), (abs(p - b), 1, b), (abs(p - c), 2, c))[2]
                row[i] = (row[i] + near) & 255
        rows.append(row)
    return wide, high, rows[1:]


def write(path, wide, high, rows):
    # Each row in whichever way packs best, judged as everybody does: by the smallest sum.
    out, above = bytearray(), bytearray(wide * 4)
    for row in rows:
        ways = [bytes(row),
                bytes((row[i] - (row[i - 4] if i >= 4 else 0)) & 255 for i in range(wide * 4)),
                bytes((v - above[i]) & 255 for i, v in enumerate(row))]
        best = min(range(3), key=lambda k: sum(min(v, 256 - v) for v in ways[k]))
        out += bytes([best]) + ways[best]
        above = row
    chunk = lambda kind, body: struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    header = struct.pack(">IIBBBBB", wide, high, 8, 6, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(bytes(out), 9)) + chunk(b"IEND", b""))


sheet = os.path.join(PICTURES, "sprites.png")
wide, high, rows = read(sheet)
places = {}
for k, (number, frame, back, art) in enumerate(ITEMS[-1:] + ITEMS[:-1]):
    lines = art.split()
    assert len(lines) == 14 and all(len(line) == 14 for line in lines), f"picture {number}: {[len(line) for line in lines]}"
    left, top = LEFT + k % 10 * STEP, TOP + k // 10 * STEP
    places[number] = (left, top)
    # The pictures are 20 wide, with an empty edge of 2.
    for y in range(20):
        for x in range(20):
            if not (2 <= x < 18 and 2 <= y < 18):
                colour = (0, 0, 0, 0)
            elif not (3 <= x < 17 and 3 <= y < 17):
                colour = (*frame, 255) if frame else (0, 0, 0, 0)
            else:
                letter = lines[y - 3][x - 3]
                colour = (0, 0, 0, 0) if letter == "." and not back else (*(back if letter == "." else COLOURS[letter]), 255)
            at = (left + x) * 4
            rows[top + y][at:at + 4] = bytes(colour)
write(sheet, wide, high, rows)

pack = os.path.join(PICTURES, "sprites.pack")
text = open(pack, encoding="utf8", newline="").read()


def move(found):
    number = int(found[5])
    if number not in places:
        return found[0]
    return f"{found[1]}{places[number][0]}, {places[number][1]}{found[3]}20, 20{found[4]}{number}"


text, count = re.subn(r"(Items\r?\n  rotate: false\r?\n  xy: )(\d+, \d+)(\r?\n  size: )\d+, \d+(\r?\n  orig: \d+, \d+\r?\n  offset: \d+, \d+\r?\n  index: )(\d+)", move, text)
with open(pack, "w", encoding="utf8", newline="") as f:
    f.write(text)
print(f"{len(ITEMS)} pictures, {os.path.getsize(sheet)} bytes")
