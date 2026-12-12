"""Render assets/icon.png (1024x1024) for `npx tauri icon`. Run: python3 scripts/make-icon.py"""
from PIL import Image, ImageDraw

S = 4  # supersample
N = 1024 * S
c1, c2 = (123, 123, 245), (61, 61, 176)

grad = Image.new("RGB", (N, N))
px = grad.load()
step = 8
for y in range(0, N, step):
    for x in range(0, N, step):
        t = (x + y) / (2 * N)
        col = tuple(round(a + (b - a) * t) for a, b in zip(c1, c2))
        for dy in range(step):
            for dx in range(step):
                px[x + dx, y + dy] = col

def sc(*v): return [int(a * S) for a in v]

mask = Image.new("L", (N, N), 0)
ImageDraw.Draw(mask).rounded_rectangle(sc(100, 100, 924, 924), radius=185 * S, fill=255)
icon = Image.new("RGBA", (N, N), (0, 0, 0, 0))
icon.paste(grad, (0, 0), mask)

# soft top highlight
hl = Image.new("L", (N, N), 0)
hd = ImageDraw.Draw(hl)
for i in range(0, 412 * S, S):
    hd.line([(0, 100 * S + i), (N, 100 * S + i)], fill=int(56 * (1 - i / (412 * S))))
white = Image.new("RGBA", (N, N), (255, 255, 255, 255))
hl_masked = Image.new("L", (N, N), 0)
hl_masked.paste(hl, (0, 0), mask)
icon = Image.composite(white, icon, hl_masked) if False else Image.alpha_composite(icon, Image.merge("RGBA", (*white.split()[:3], hl_masked)))

d = ImageDraw.Draw(icon)
def bar(x, y, h, a=255):
    layer = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    ImageDraw.Draw(layer).rounded_rectangle(sc(x, y, x + 56, y + h), radius=28 * S, fill=(255, 255, 255, a))
    return layer
for x, y, h, a in [(232, 452, 120, 190), (320, 372, 280, 220), (408, 282, 460, 255), (496, 342, 340, 255)]:
    icon = Image.alpha_composite(icon, bar(x, y, h, a))
for y, x2, a in [(402, 792, 255), (512, 752, 255), (622, 792, 220)]:
    layer = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    ImageDraw.Draw(layer).rounded_rectangle(sc(612 - 22, y - 22, x2 + 22, y + 22), radius=22 * S, fill=(255, 255, 255, a))
    icon = Image.alpha_composite(icon, layer)

icon.resize((1024, 1024), Image.LANCZOS).save("assets/icon.png")
print("wrote assets/icon.png")
