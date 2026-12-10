# Erzeugt assets/icon-*.png und assets/blitzbild.ico:  python3 tools/icon.py assets
# Neues Blitzbild-Icon: dunkler Kontaktbogen (3x3 Kacheln) mit gelbem Blitz.
import sys
from PIL import Image, ImageDraw, ImageFilter
out = sys.argv[1]
S = 1024
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
# Schatten
sh = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(sh).rounded_rectangle((72, 92, S-72, S-52), 210, fill=(0, 0, 0, 120))
sh = sh.filter(ImageFilter.GaussianBlur(24))
img.alpha_composite(sh)
# Körper mit Verlauf
body = Image.new("RGBA", (S, S), (0, 0, 0, 0))
grad = Image.new("RGBA", (S, S))
gd = ImageDraw.Draw(grad)
for y in range(S):
    t = y / S
    c = (int(38 - 22*t), int(41 - 24*t), int(50 - 30*t), 255)
    gd.line([(0, y), (S, y)], fill=c)
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle((64, 64, S-64, S-64), 210, fill=255)
body.paste(grad, (0, 0), mask)
img.alpha_composite(body)
d = ImageDraw.Draw(img)
# 3x3 Kontaktbogen-Kacheln
x0, y0, cell, gap = 196, 283, 192, 24
shades = [(74,78,90),(92,96,108),(66,70,82),(88,92,104),(0,0,0),(80,84,96),(70,74,86),(96,100,112),(78,82,94)]
for r in range(3):
    for c in range(3):
        i = r*3+c
        x = x0 + c*(cell+gap); y = y0 + r*(cell*0.72+gap)
        h = cell*0.72
        if i == 4:
            d.rounded_rectangle((x-8, y-8, x+cell+8, y+h+8), 16, outline=(255,207,31,255), width=14)
            d.rounded_rectangle((x+6, y+6, x+cell-6, y+h-6), 8, fill=(120,124,136,255))
        else:
            d.rounded_rectangle((x, y, x+cell, y+h), 10, fill=shades[i]+(255,))
# Blitz
bolt = [(600,120),(340,560),(500,560),(410,900),(720,430),(552,430),(650,120)]
outline = Image.new("RGBA", (S, S), (0,0,0,0))
od = ImageDraw.Draw(outline)
od.polygon(bolt, fill=(12,12,14,255))
outline = outline.filter(ImageFilter.MaxFilter(41))
img.alpha_composite(outline)
d = ImageDraw.Draw(img)
d.polygon(bolt, fill=(255,207,31,255))
# Glanzkante
d.line([(600,120),(340,560)], fill=(255,232,140,255), width=6)
img.save(f"{out}/icon-1024.png")
img.resize((256,256), Image.LANCZOS).save(f"{out}/icon-256.png")
img.save(f"{out}/blitzbild.ico", sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
