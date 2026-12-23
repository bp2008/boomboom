# Makes assets\fonts\Menu.png and Menu.fnt, the font of the menus, from a TrueType file: a picture of
# all letters, and a list of where they are. Only needed to change the font.
#   tools\make-font.ps1 path\to\FiraSans-Bold.ttf
param([Parameter(Mandatory)][string]$Font, [int]$Size = 72)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies PresentationCore, WindowsBase, System.Xaml -TypeDefinition @'
using System; using System.Collections.Generic; using System.IO; using System.Text; using System.Globalization;
using System.Windows; using System.Windows.Media; using System.Windows.Media.Imaging;
public static class FontMaker {
    static byte[] d;
    static int U(int at) { return d[at] << 8 | d[at + 1]; }
    static int S(int at) { return (short)U(at); }
    static int L(int at) { return U(at) << 16 | U(at + 2); }

    // Where a glyph is in a coverage table, or -1.
    static int Covered(int at, int glyph) {
        int n = U(at + 2);
        for (int i = 0; i < n; i++) {
            if (U(at) == 1) { if (U(at + 4 + 2 * i) == glyph) return i; }
            else { int r = at + 4 + 6 * i; if (glyph >= U(r) && glyph <= U(r + 2)) return U(r + 4) + glyph - U(r); }
        }
        return -1;
    }
    static int Class(int at, int glyph) {
        if (U(at) == 1) { int i = glyph - U(at + 2); return i >= 0 && i < U(at + 4) ? U(at + 6 + 2 * i) : 0; }
        for (int i = 0; i < U(at + 2); i++) { int r = at + 4 + 6 * i; if (glyph >= U(r) && glyph <= U(r + 2)) return U(r + 4); }
        return 0;
    }
    static int Length(int format) { int n = 0; for (; format > 0; format >>= 1) n += 2 * (format & 1); return n; }
    static int Advance(int at, int format) { return (format & 4) == 0 ? 0 : S(at + Length(format & 3)); }

    // How much closer two letters go than others: the pairs in the table GPOS.
    static int Kerning(List<int> tables, int a, int b) {
        foreach (int t in tables) {
            int row = Covered(t + U(t + 2), a), f1 = U(t + 4), f2 = U(t + 6), size = Length(f1) + Length(f2);
            if (row < 0) continue;
            if (U(t) == 1) {
                int set = t + U(t + 10 + 2 * row);
                for (int i = 0; i < U(set); i++) { int r = set + 2 + i * (2 + size); if (U(r) == b) return Advance(r + 2, f1); }
            } else {
                int ca = Class(t + U(t + 8), a), cb = Class(t + U(t + 10), b);
                return Advance(t + 16 + (ca * U(t + 14) + cb) * size, f1);
            }
        }
        return 0;
    }
    static List<int> Pairs() {
        var found = new List<int>();
        int g = 0;
        for (int i = 0; i < U(4); i++) if (Encoding.ASCII.GetString(d, 12 + 16 * i, 4) == "GPOS") g = L(12 + 16 * i + 8);
        if (g == 0) return found;
        var wanted = new HashSet<int>();
        int features = g + U(g + 6), lookups = g + U(g + 8);
        for (int i = 0; i < U(features); i++) {
            int r = features + 2 + 6 * i;
            if (Encoding.ASCII.GetString(d, r, 4) != "kern") continue;
            int f = features + U(r + 4);
            for (int k = 0; k < U(f + 2); k++) wanted.Add(U(f + 4 + 2 * k));
        }
        foreach (int w in wanted) {
            int l = lookups + U(lookups + 2 + 2 * w);
            for (int k = 0; k < U(l + 4); k++) {
                int s = l + U(l + 6 + 2 * k);
                if (U(l) == 9) { if (U(s + 2) == 2) found.Add(s + L(s + 4)); } else if (U(l) == 2) found.Add(s);
            }
        }
        return found;
    }

    public static string Make(string file, double em, string letters, string png, string fnt) {
        d = File.ReadAllBytes(file);
        var face = new GlyphTypeface(new Uri(file));
        const int width = 2048, gap = 4;
        int x = gap, y = gap, row = 0, line = (int)Math.Ceiling(face.Height * em), top = (int)Math.Round(face.Baseline * em);
        var text = new StringBuilder();
        var visual = new DrawingVisual();
        int units = 0;
        for (int i = 0; i < U(4); i++) if (Encoding.ASCII.GetString(d, 12 + 16 * i, 4) == "head") units = U(L(12 + 16 * i + 8) + 18);
        using (var c = visual.RenderOpen()) {
            foreach (char letter in letters) {
                ushort glyph = face.CharacterToGlyphMap[letter];
                var shape = face.GetGlyphOutline(glyph, em, em);
                var b = shape.Bounds;
                double advance = face.AdvanceWidths[glyph] * em;
                int l = 0, t = 0, w = 0, h = 0;
                if (!b.IsEmpty) {
                    l = (int)Math.Floor(b.Left); t = (int)Math.Floor(b.Top + 0.01);
                    w = (int)Math.Ceiling(b.Right) - l; h = (int)Math.Ceiling(b.Bottom - 0.01) - t;
                    if (x + w + gap > width) { x = gap; y += row + gap; row = 0; }
                    c.PushTransform(new TranslateTransform(x - l, y - t));
                    c.DrawGeometry(Brushes.White, null, shape);
                    c.Pop();
                }
                text.AppendFormat(CultureInfo.InvariantCulture, "char id={0} x={1} y={2} width={3} height={4} xoffset={5} yoffset={6} xadvance={7:0.##}\n", (int)letter, x, y, w, h, l, top + t, advance);
                if (w > 0) { x += w + gap; row = Math.Max(row, h); }
            }
        }
        int height = 64; while (height < y + row + gap) height *= 2;
        var pairs = Pairs(); int kernings = 0;
        // Only for what every keyboard has, or there would be a hundred thousand.
        foreach (char a in letters) foreach (char b in letters) {
            if (a > '~' || b > '~') continue;
            int k = Kerning(pairs, face.CharacterToGlyphMap[a], face.CharacterToGlyphMap[b]);
            if (k != 0) { text.AppendFormat(CultureInfo.InvariantCulture, "kerning first={0} second={1} amount={2:0.##}\n", (int)a, (int)b, k * em / units); kernings++; }
        }
        string head = string.Format("info face=\"Menu\" size={0}\ncommon lineHeight={1} base={2} scaleW={3} scaleH={4} pages=1\n", em, line, top, width, height);
        File.WriteAllText(fnt, head + text);
        var target = new RenderTargetBitmap(width, height, 96, 96, PixelFormats.Pbgra32);
        target.Render(visual);
        // White everywhere, and only more or less of it, so that no dark edges appear.
        var pixels = new byte[width * height * 4];
        target.CopyPixels(pixels, width * 4, 0);
        for (int i = 0; i < pixels.Length; i += 4) pixels[i] = pixels[i + 1] = pixels[i + 2] = 255;
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(BitmapSource.Create(width, height, 96, 96, PixelFormats.Bgra32, null, pixels, width * 4)));
        using (var s = File.Create(png)) encoder.Save(s);
        return string.Format("{0} letters, {1} pairs, {2} x {3}, {4} KB", letters.Length, kernings, width, height, new FileInfo(png).Length / 1024);
    }
}
'@
$fonts = (Resolve-Path "$PSScriptRoot\..\assets\fonts").Path
# What a keyboard has, arrows, dashes and dots for the menus, and for names what crates\net\src\name.rs allows.
$letters = -join ((32..126) + 0x2039, 0x203A, 0x2013, 0x2026, 0xD7, 0xB7 +
    (0xC0..0xD6) + (0xD8..0xF6) + (0xF8..0x148) + (0x14A..0x17E) + 0x1A0, 0x1A1, 0x1AF, 0x1B0 + (0x218..0x21B) + 0x1E9E + (0x1EA0..0x1EF9) +
    0x386 + (0x388..0x38A) + 0x38C + (0x38E..0x3A1) + (0x3A3..0x3CE) + (0x400..0x45F) + 0x490, 0x491 | ForEach-Object { [char]$_ })
[FontMaker]::Make((Resolve-Path $Font).Path, $Size, $letters, "$fonts\Menu.png", "$fonts\Menu.fnt")
