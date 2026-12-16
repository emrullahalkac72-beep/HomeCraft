#!/usr/bin/env python3
"""Uygulama ikonunu üretir: assets/icon.png (256 px) ve assets/icon.ico (16–256 px).

İzometrik kat planı kesiti. 32 px ve altı için sadeleştirilmiş çizim kullanılır.
Kullanım: python3 tools/ikon.py assets   (Pillow ve rsvg-convert gerekir)
"""
import io
import subprocess
import sys

from PIL import Image

K = 36.5      # izometrik birim (px)
TOP_Y = 0.0   # zeminin arka köşesi


def iso(x, y, z):
    return (512 + (x - y) * 0.866 * K, TOP_Y + (x + y) * 0.5 * K - z * K)


def tile(inner, c1, c2, extra=""):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
<defs>
 <linearGradient id="bg" x1="0" y1="0" x2="0.35" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient>
 <radialGradient id="glow" cx="0.3" cy="0.12" r="0.9"><stop offset="0" stop-color="#fff" stop-opacity="0.16"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>
 <linearGradient id="amber" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffd27a"/><stop offset="1" stop-color="#f59a23"/></linearGradient>
 {extra}
</defs>
<rect x="32" y="32" width="960" height="960" rx="216" fill="url(#bg)"/>
<rect x="32" y="32" width="960" height="960" rx="216" fill="url(#glow)"/>
<rect x="35" y="35" width="954" height="954" rx="213" fill="none" stroke="#fff" stroke-opacity="0.12" stroke-width="6"/>
{inner}
</svg>'''

def poly(pts, fill, extra=""):
    return f'<polygon points="{" ".join(f"{a:.1f},{b:.1f}" for a,b in pts)}" fill="{fill}" {extra}/>'
def box(x0, y0, x1, y1, z0, z1, top, left, right):
    j = 'stroke-linejoin="round" stroke="{}" stroke-width="1.5"'
    return (poly([iso(x0,y1,z0), iso(x1,y1,z0), iso(x1,y1,z1), iso(x0,y1,z1)], left, j.format(left))
          + poly([iso(x1,y0,z0), iso(x1,y1,z0), iso(x1,y1,z1), iso(x1,y0,z1)], right, j.format(right))
          + poly([iso(x0,y0,z1), iso(x1,y0,z1), iso(x1,y1,z1), iso(x0,y1,z1)], top, j.format(top)))

def ikon(small=False):
    global K, TOP_Y
    K = 35.5 if small else 36.5
    TOP_Y = 512 - 14 * 0.5 * K + (1.2 if small else 1.0) * K
    W = ("#ffffff", "#d3deea", "#97adc6")
    T = 1.9 if small else 0.7
    HB, HI, HF = (5.4, 3.6, 2.2) if small else (3.9, 2.7, 1.4)
    out = [f'<ellipse cx="512" cy="{iso(14,14,-1)[1]-110:.0f}" rx="390" ry="135" fill="#000" opacity="0.34" filter="url(#blur)"/>']
    out.append(box(0, 0, 14, 14, -1.0, 0, "#24586f", "#1b465f", "#123247"))
    rooms = [(0,0,7,14,"#3fb4c4"), (7,0,14,14,"#ffac33")] if small else [(0,0,7,7.4,"#3a93a8"), (7,0,14,7.4,"#f3b350"), (0,7.4,14,14,"#4fb0bd")]
    for (x0,y0,x1,y1,c) in rooms:
        out.append(poly([iso(x0,y0,0), iso(x1,y0,0), iso(x1,y1,0), iso(x0,y1,0)], c))
    if not small:  # parke çizgileri
        for i in range(1, 9):
            x = 7 + i*0.78
            p, q = iso(x, 0, 0), iso(x, 7.4, 0)
            out.append(f'<path d="M{p[0]:.1f} {p[1]:.1f}L{q[0]:.1f} {q[1]:.1f}" stroke="#d9902a" stroke-width="2.5" opacity="0.6"/>')
    items = []  # (kutu, z0, z1, renkler)
    def add(x0,y0,x1,y1,z0,z1,c): items.append(((x0,y0,x1,y1), z0, z1, c))
    add(0,0,14,T,0,HB,W); add(0,T,T,14,0,HB,W)
    mid = 7.4
    if small:  # küçük boyutlarda tek, kalın iç duvar ve iki renk
        add(7-T/2,T,7+T/2,8.2,0,HI,W)
    else:
        add(7-T/2,T,7+T/2,mid-T/2,0,HI,W)
        add(T,mid-T/2,3.2,mid+T/2,0,HI,W); add(5.6,mid-T/2,9.4,mid+T/2,0,HI,W); add(11.8,mid-T/2,14-T,mid+T/2,0,HI,W)
    add(14-T,T,14,14,0,HF,W)
    add(T,14-T,5.0,14,0,HF,W); add(9.0,14-T,14-T,14,0,HF,W)
    if not small:
        wood = ("#e9eef5", "#c3cede", "#8fa0b8"); amber = ("#ffd98e", "#f5a02a", "#cc7712"); teal = ("#2c6e86", "#21586e", "#184356")
        # yatak: gövde, örtü, yastık
        add(1.3,1.6,5.0,5.4,0,0.7,wood); add(2.8,1.6,5.0,5.4,0.7,1.0,amber); add(1.5,2.2,2.5,4.8,0.7,1.15,("#ffffff","#d9e1ec","#b3c1d4"))
        # koltuk
        add(1.4,9.2,2.6,12.4,0,1.5,teal); add(2.6,9.2,3.9,12.4,0,0.8,teal)
        # masa
        add(8.6,2.4,11.6,4.8,0,1.1,("#ffffff","#d3deea","#97adc6"))
    def behind(a, b):
        (p,pz0,pz1,_),(q,qz0,qz1,_) = a, b
        return p[2] <= q[0]+1e-6 or p[3] <= q[1]+1e-6 or (pz1 <= qz0+1e-6 and p[0] < q[2] and q[0] < p[2] and p[1] < q[3] and q[1] < p[3])
    rest = items[:]
    while rest:
        for i,it in enumerate(rest):
            if not any(behind(o,it) and not behind(it,o) for j,o in enumerate(rest) if j!=i):
                break
        it = rest.pop(i)
        r,z0,z1,c = it
        out.append(box(*r, z0, z1, *c))
    if not small:  # arka duvarlarda pencereler
        def glass(pts): out.append(poly(pts, "url(#cam)", 'stroke="#fff" stroke-width="7" stroke-linejoin="round"'))
        for x0,x1 in [(2.0,5.0),(8.8,12.2)]:
            glass([iso(x0,T,1.5), iso(x1,T,1.5), iso(x1,T,3.2), iso(x0,T,3.2)])
        glass([iso(T,9.0,1.5), iso(T,12.4,1.5), iso(T,12.4,3.2), iso(T,9.0,3.2)])
    defs = '<filter id="blur" x="-30%" y="-60%" width="160%" height="220%"><feGaussianBlur stdDeviation="30"/></filter><linearGradient id="cam" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#bfe6ff"/><stop offset="1" stop-color="#5aa9dc"/></linearGradient>'
    return tile("".join(out), "#22547a", "#0a1a2f", defs)


def render(small):
    png = subprocess.run(["rsvg-convert"], input=ikon(small).encode(), capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def main(out):
    big, small = render(False), render(True)
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    frames = [(small if n <= 32 else big).resize((n, n), Image.LANCZOS) for n in sizes]
    frames[-1].save(f"{out}/icon.png")
    frames[-1].save(f"{out}/icon.ico", sizes=[(n, n) for n in sizes], append_images=frames[:-1])


if __name__ == "__main__":
    main(sys.argv[1])
