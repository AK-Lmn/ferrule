"""Builds the Ferrule logo masters as plain SVG paths (no text, no strokes, no filters).
Run: python build.py   (writes the SVG masters next to this file)"""
import math

def f(x):
    s = f"{x:.2f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s

def lum(hexc):
    c = [int(hexc[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    c = [v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4 for v in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]

def contrast(a, b):
    la, lb = sorted((lum(a), lum(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)

INK, BRASS, WHITE = "#15181D", "#C9801E", "#FFFFFF"

# ---------- the mark: two jigsaw halves with one seam -------------------------------------
def snap(g=10, r=20, nh=8, d=26, ya=88, yb=168, ro=20):
    """Returns (left, right) path data. g = seam width, r = tab head radius, nh = neck half-width,
    d = tab head offset from its piece edge, ya/yb = heights of the two joints."""
    xL, xR = 128 - g / 2, 128 + g / 2
    cxa, cxb = xL + d, xR - d            # tab head centres
    sr = r + g                            # socket radius keeps the seam even
    k = math.sqrt(r * r - nh * nh)
    sk = math.sqrt(sr * sr - (cxa - xR) ** 2)
    sk2 = math.sqrt(sr * sr - (xL - cxb) ** 2)
    left = (f"M{44 + ro} 44H{f(xL)}V{f(ya - nh)}H{f(cxa - k)}A{r} {r} 0 1 1 {f(cxa - k)} {f(ya + nh)}H{f(xL)}"
            f"V{f(yb - sk2)}A{sr} {sr} 0 1 0 {f(xL)} {f(yb + sk2)}V212H{44 + ro}A{ro} {ro} 0 0 1 44 {212 - ro}"
            f"V{44 + ro}A{ro} {ro} 0 0 1 {44 + ro} 44Z")
    right = (f"M{f(xR)} 44H{212 - ro}A{ro} {ro} 0 0 1 212 {44 + ro}V{212 - ro}A{ro} {ro} 0 0 1 {212 - ro} 212H{f(xR)}"
             f"V{f(yb + nh)}H{f(cxb + k)}A{r} {r} 0 1 1 {f(cxb + k)} {f(yb - nh)}H{f(xR)}"
             f"V{f(ya + sk)}A{sr} {sr} 0 1 0 {f(xR)} {f(ya - sk)}Z")
    return left, right

# ---------- the wordmark: monoline letters with round caps, every joint overlaps -----------
S = 20            # stroke weight
H = S / 2         # cap radius
TOP, XT, BOT = 82, 106, 166        # centre-line heights: cap top, x-height top, baseline

def line(x1, y1, x2, y2):
    """A vertical or horizontal capsule from (x1,y1) to (x2,y2)."""
    if x1 == x2:
        y1, y2 = sorted((y1, y2))
        return (f"M{f(x1 - H)} {f(y1)}A{H} {H} 0 0 1 {f(x1 + H)} {f(y1)}V{f(y2)}A{H} {H} 0 0 1 {f(x1 - H)} {f(y2)}Z")
    x1, x2 = sorted((x1, x2))
    return (f"M{f(x1)} {f(y1 - H)}H{f(x2)}A{H} {H} 0 0 1 {f(x2)} {f(y1 + H)}H{f(x1)}A{H} {H} 0 0 1 {f(x1)} {f(y1 - H)}Z")

def dot(cx, cy):
    return f"M{f(cx - H)} {f(cy)}A{H} {H} 0 1 1 {f(cx + H)} {f(cy)}A{H} {H} 0 1 1 {f(cx - H)} {f(cy)}Z"

def arc(cx, cy, R, a0, a1, cap0=True, cap1=True):
    """Round-capped arc on a centre-line circle, angles clockwise from east, drawn clockwise a0 to a1."""
    def p(rad, a):
        a = math.radians(a)
        return cx + rad * math.cos(a), cy + rad * math.sin(a)
    large = 1 if (a1 - a0) % 360 > 180 else 0
    ro_, ri_ = R + H, R - H
    o0, o1, i1, i0 = p(ro_, a0), p(ro_, a1), p(ri_, a1), p(ri_, a0)
    parts = [f"M{f(o0[0])} {f(o0[1])}A{f(ro_)} {f(ro_)} 0 {large} 1 {f(o1[0])} {f(o1[1])}L{f(i1[0])} {f(i1[1])}"
             f"A{f(ri_)} {f(ri_)} 0 {large} 0 {f(i0[0])} {f(i0[1])}Z"]
    if cap0:
        parts.append(dot(*p(R, a0)))
    if cap1:
        parts.append(dot(*p(R, a1)))
    return parts

def wordmark():
    """Returns (list of path data, total width). Origin is the left edge of the F."""
    out, x = [], 0
    # F  (outer width 66)
    out += [line(x + H, TOP, x + H, BOT), line(x + H, TOP, x + 56, TOP), line(x + H, 122, x + 46, 122)]
    x += 66 + 6
    # e  (outer width 80): open ring with the bar on its centre line
    out += arc(x + 40, 136, 30, 55, 360) + [line(x + 12, 136, x + 68, 136)]
    x += 80 + 10
    # r, r  (outer width 60): stem plus a shoulder that leaves it at mid x-height
    for gap in (8, 12):
        out += [line(x + H, XT, x + H, BOT)] + arc(x + 36, 132, 26, 180, 270, cap0=False) + [line(x + 36, XT, x + 50, XT)]
        x += 60 + gap
    # u  (outer width 80)
    out += [line(x + H, XT, x + H, 136), line(x + 70, XT, x + 70, 136)] + arc(x + 40, 136, 30, 0, 180, cap0=False, cap1=False)
    x += 80 + 14
    # l  (outer width 20)
    out += [line(x + H, TOP, x + H, BOT)]
    x += S + 10
    # e
    out += arc(x + 40, 136, 30, 55, 360) + [line(x + 12, 136, x + 68, 136)]
    x += 80
    return out, x

def shift(pathd, dx, dy):
    """Translate absolute path data (M H V A L Z only)."""
    import re
    toks = re.findall(r"[MHVALZ]|-?\d*\.?\d+", pathd)
    out, i = [], 0
    while i < len(toks):
        c = toks[i]; i += 1
        if c == "Z":
            out.append("Z")
        elif c in "ML":
            out.append(f"{c}{f(float(toks[i]) + dx)} {f(float(toks[i + 1]) + dy)}"); i += 2
        elif c == "H":
            out.append(f"H{f(float(toks[i]) + dx)}"); i += 1
        elif c == "V":
            out.append(f"V{f(float(toks[i]) + dy)}"); i += 1
        elif c == "A":
            a = toks[i:i + 5]; x, y = float(toks[i + 5]), float(toks[i + 6]); i += 7
            out.append(f"A{a[0]} {a[1]} {a[2]} {a[3]} {a[4]} {f(x + dx)} {f(y + dy)}")
    return "".join(out)

def svg(title, w, h, body):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><title>{title}</title>\n'
            f'{body}\n</svg>\n')

def write(name, text):
    open(name, "w", encoding="utf-8", newline="\n").write(text)

if __name__ == "__main__":
    print("contrast brass on white  %.2f" % contrast(BRASS, WHITE))
    print("contrast brass on ink    %.2f" % contrast(BRASS, INK))
    print("contrast ink on white    %.2f" % contrast(INK, WHITE))
    print("contrast white on ink    %.2f" % contrast(WHITE, INK))

    def two(left_fill, right_fill, L, R):
        return f'<path fill="{left_fill}" d="{L}"/>\n<path fill="{right_fill}" d="{R}"/>'

    L, R = snap()
    sL, sR = snap(g=14, r=22, nh=9, d=26, ya=96, yb=160)
    rL, rR = snap(g=12)        # reversed: white reads heavier, so the seam is a touch wider
    paths, ww = wordmark()

    # symbol masters: colour, small-size cut, reversed (for dark backgrounds)
    write("ferrule-symbol.svg", svg("Ferrule symbol", 256, 256, two(INK, BRASS, L, R)))
    write("ferrule-symbol-small.svg", svg("Ferrule symbol, small-size cut", 256, 256, two(INK, BRASS, sL, sR)))
    write("ferrule-symbol-reversed.svg", svg("Ferrule symbol, reversed", 256, 256, two(WHITE, BRASS, rL, rR)))

    def word(dx, dy, fill):
        body = "\n".join(f'<path d="{shift(p, dx, dy)}"/>' for p in paths)
        return f'<g fill="{fill}">\n{body}\n</g>'

    # horizontal lockup
    wx, wy = 212 + 38, 4
    width = int(wx + ww + 44)
    write("ferrule-horizontal.svg", svg("Ferrule", width, 256, two(INK, BRASS, L, R) + "\n" + word(wx, wy, INK)))
    write("ferrule-horizontal-reversed.svg", svg("Ferrule, reversed", width, 256, two(WHITE, BRASS, rL, rR) + "\n" + word(wx, wy, WHITE)))
    print("horizontal", width, "x 256")

    # stacked lockup
    sw, sh = 640, 400
    sym = f'<g transform="translate({f((sw - 256) / 2)} 0)">\n{two(INK, BRASS, L, R)}\n</g>'
    write("ferrule-stacked.svg", svg("Ferrule, stacked", sw, sh, sym + "\n" + word((sw - ww) / 2, 180, INK)))
    symr = f'<g transform="translate({f((sw - 256) / 2)} 0)">\n{two(WHITE, BRASS, rL, rR)}\n</g>'
    write("ferrule-stacked-reversed.svg", svg("Ferrule, stacked, reversed", sw, sh, symr + "\n" + word((sw - ww) / 2, 180, WHITE)))

    # wordmark alone
    write("ferrule-wordmark.svg", svg("Ferrule wordmark", int(ww + 88), 192, word(44, -28, INK)))

    # app icon tiles: ink tile, white and brass halves, centred
    def tile(l, r_, scale):
        return (f'<rect width="256" height="256" rx="56" fill="{INK}"/>\n'
                f'<g transform="translate({f(128 - 128 * scale)} {f(128 - 128 * scale)}) scale({scale})">\n{two(WHITE, BRASS, l, r_)}\n</g>')
    write("ferrule-app-icon.svg", svg("Ferrule app icon", 256, 256, tile(L, R, 0.92)))
    write("ferrule-app-icon-small.svg", svg("Ferrule app icon, small-size cut", 256, 256, tile(sL, sR, 0.96)))
