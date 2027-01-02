"""Build the two English Ulemii spots from demo assets and editable audio stems."""
import argparse
import math
import os
import subprocess
from functools import lru_cache
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent
ASSETS = ROOT.parent.parent / "assets"
BEAR = Image.open(ASSETS / "bear.png").convert("RGBA")
CHAT = Image.open(ASSETS / "readme/chat.png").convert("RGB")
FPS, SECONDS = 30, 25
PAPER, INK, GREEN = "#f9f7f1", "#142c25", "#15664e"
GOLD, PALE = "#ffbf6e", "#baefcd"
FONTS = Path(os.getenv("FILM_FONT_DIR", "/System/Library/Fonts"))
FACES = {
    "medium": ("HelveticaNeue.ttc", 10),
    "bold": ("HelveticaNeue.ttc", 1),
    "italic": ("Supplemental/Georgia Italic.ttf", 0),
    "mono": ("Menlo.ttc", 0),
}
MIX = ("[1:a]volume=13dB,pan=stereo|c0=c0|c1=c0[voice];"
       "[2:a]volume=-7dB[music];[voice][music]amix=inputs=2:normalize=0,"
       "alimiter=limit=0.85:level=false:latency=1[mix]")

TITLES = [
    (0, "From chat", "to mini app."),
    (2.35, "It remembers", "how I travel."),
    (6.00, "It spots the", "$55 bag fee."),
    (8.65, "It compares", "both totals."),
    (11.12, "I change", "my plans."),
    (13.65, "It updates", "its advice."),
    (16.02, "I ask for a", "fare checker."),
    (19.35, "I can reuse it", "on every trip."),
]
CAPTIONS = [
    (0, "Watch this chat become an app."),
    (2.35, "Ulemii remembers I check a bag"),
    (4.75, "when I fly home."),
    (6, "It adds the $55 bag fee."),
    (8.65, "Standard saves me $35."),
    (11.12, "This time?"),
    (12.22, "Just a carry-on."),
    (13.65, "Now Basic saves me $20."),
    (16.02, "I ask Ulemii to build a fare checker."),
    (19.35, "Next trip, I just change the prices."),
]


def progress(t, start, length=.48):
    u = min(1, max(0, (t - start) / length))
    return u * u * (3 - 2 * u)


@lru_cache(maxsize=128)
def font(size, style):
    file, index = FACES[style]
    return ImageFont.truetype(str(FONTS / file), size, index=index)


def label(image, x, y, words, size, color=INK, face="medium", anchor="lm", limit=None):
    f = font(size, face)
    while limit and f.getlength(words) > limit:
        size -= 1
        f = font(size, face)
    ImageDraw.Draw(image).text((round(x), round(y)), words, font=f, fill=color, anchor=anchor)


@lru_cache(maxsize=16)
def mask(size, radius):
    w, h = size
    matte = Image.new("L", (2*w, 2*h))
    ImageDraw.Draw(matte).rounded_rectangle((0, 0, 2*w-1, 2*h-1), radius*2, fill=255)
    return matte.resize(size, Image.Resampling.LANCZOS)


def plate(size, radius, color=PAPER):
    layer = Image.new("RGBA", size, color)
    layer.putalpha(mask(size, radius))
    return layer


def put(base, layer, x, y, opacity=1):
    if opacity <= 0:
        return
    alpha = layer.getchannel("A")
    if opacity < 1:
        alpha = alpha.point(lambda a: a*opacity)
    base.paste(layer, (round(x), round(y)), alpha)


@lru_cache(maxsize=4)
def bear(size):
    return BEAR.resize((size, size), Image.Resampling.LANCZOS)


def brand(image, x, y, size):
    put(image, bear(size), x, y)
    label(image, x+size+15, y+size*.52, "Ulemii", round(size*.65), PAPER, "bold")


def background(w, h):
    y, x = np.mgrid[0:h, 0:w].astype("float32")
    glow_x = .8 if w > h else .6
    light = np.exp(-((x/w-glow_x)**2/.17 + (y/h-.47)**2/.16))
    warmth = np.exp(-((x/w-.94)**2/.07 + (y/h-.03)**2/.087))
    noise = np.random.default_rng(42).normal(0, 1.4, (h, w))
    channels = [base+a*light+b*warmth+noise for base, a, b in
                [(8, 19, 70), (27, 61, 41), (24, 38, 12)]]
    canvas = Image.fromarray(np.stack(channels, axis=-1).clip(0, 255).astype("uint8"))
    draw = ImageDraw.Draw(canvas, "RGBA")
    cx, cy = (1400, 540) if w > h else (540, 1000)
    for r in (494, 537, 647, 850, 1100):
        draw.ellipse((cx-r, cy-r, cx+r, cy+r), outline=(215, 248, 213, 21), width=2)
    return canvas


@lru_cache(maxsize=2)
def plane(size):
    layer = Image.new("RGBA", (200, 200))
    ImageDraw.Draw(layer).polygon([(184, 99), (174, 91), (118, 84), (73, 16), (56, 16),
        (79, 85), (37, 90), (19, 67), (10, 67), (18, 100), (10, 133), (19, 133), (37, 110),
        (79, 115), (56, 184), (73, 184), (118, 116), (174, 109)], fill=GREEN)
    return layer.resize((size, size), Image.Resampling.LANCZOS)


def route(image, y, t):
    label(image, 58, y, "SFO", 68, INK, "bold")
    label(image, 802, y, "JFK", 68, INK, "bold", "rm")
    draw = ImageDraw.Draw(image)
    for x in range(240, 628, 19):
        draw.line((x, y, x+7, y), fill="#a7b9ad", width=3)
    px = 282+285*progress(t, 0, 1.45)
    draw.ellipse((px-41, y-41, px+41, y+41), fill=PAPER)
    put(image, plane(68), px-34, y-34)


def ticket(t):
    panel = plate((860, 495), 42)
    draw = ImageDraw.Draw(panel)
    label(panel, 58, 60, "FARE CHECK", 29, GREEN, "mono")
    label(panel, 802, 60, "ONE WAY", 29, GREEN, "mono", "rm")
    route(panel, 168, t)
    for x in range(0, 860, 22):
        draw.line((x, 267, x+11, 267), fill="#b3bcb3", width=2)
    for x in (0, 860):
        draw.ellipse((x-22, 245, x+22, 289), fill=(0, 0, 0, 0))
    for x, name, price in [(58, "Basic", "$189"), (457, "Standard", "$209")]:
        label(panel, x, 331, name, 34)
        label(panel, x, 411, price, 80, INK, "bold")
    layer = Image.new("RGBA", (860, 690))
    layer.alpha_composite(panel, (0, round(193-25*progress(t, .1))))
    bubble = plate((695, 128), 57, "#dcf6de")
    label(bubble, 345, 62, "Which fare should I book?", 46, INK, "medium", "mm")
    layer.alpha_composite(bubble, (165, round(28-26*progress(t, 0, .35))))
    return layer


# Capture regions from assets/readme/chat.png, in source pixels.
HEADER = CHAT.crop((0, 0, 860, 137))
COMPOSER = CHAT.crop((0, 1585, 860, 1730))
MESSAGES = [(142, 308, 2.47), (309, 506, 3.38), (512, 727, 5.72),
            (728, 977, 8.35), (980, 1151, 11.22), (1152, 1320, 13.65)]


def chat(t):
    body = Image.new("RGB", (860, 499), CHAT.getpixel((0, 0)))
    scroll = round(142+370*progress(t, 5.65)+463*progress(t, 11.07))
    for start, end, at in MESSAGES:
        alpha = progress(t, at, .32)
        if not alpha or start-scroll>body.height or end<scroll:
            continue
        region = CHAT.crop((0, start, 860, end))
        offset = round(start-scroll+30*(1-alpha))
        body.paste(region, (0, offset), Image.new("L", region.size, round(255*alpha)))
    draw = ImageDraw.Draw(body, "RGBA")
    for start, x1, x2, y in [(3.1, 417, 617, 220), (6.58, 742, 794, 596),
                           (9.34, 592, 644, 806), (12.1, 471, 661, 1064), (14.4, 537, 588, 1230)]:
        width = round((x2-x1)*progress(t, start, .42))
        if width:
            draw.line((x1, y-scroll, x1+width, y-scroll), fill=(231, 133, 45, 220), width=5)
    # Editorial callouts occupy blank space before the next message is revealed.
    if 4.08<t<5.65 or t>14.35:
        opacity = progress(t, 14.35, .34) if t>14 else progress(t, 4.08, .34)*(1-progress(t, 5.36, .29))
        saved = plate((677, 90), 44, "#155640")
        label(saved, 338, 45, "Usual trip home  ·  1 checked bag", 36, PAPER, "medium", "mm")
        put(body, saved, 87, 401-26*opacity, opacity)
    if 11.74<t<13.67:
        for dot in range(3):
            cx = 76+dot*31
            cy = 228-8*math.sin((t-11.74)*9-dot)
            draw.ellipse((cx-9, cy-9, cx+9, cy+9), fill="#41765b")
    if 6.47<t<8.55:
        formula = plate((770, 149), 32, "#163e31")
        label(formula, 385, 74, "$189  +  $55  =  $244", 60, PALE, "bold", "mm")
        put(body, formula, 45, 281, progress(t, 6.47, .32)*(1-progress(t, 8.17, .28)))
    result = Image.new("RGB", (860, 781))
    result.paste(HEADER)
    result.paste(body, (0, 137))
    result.paste(COMPOSER, (0, 636))
    result.putalpha(mask(result.size, 46))
    return result


def tap(panel, x, y, elapsed):
    if 0<=elapsed<.58:
        p = progress(elapsed, 0, .58)
        layer = Image.new("RGBA", (240, 240))
        r = 30+75*p
        ImageDraw.Draw(layer).ellipse((120-r, 120-r, 120+r, 120+r),
                                     fill=(250, 173, 65, 68), outline="#ffad4c", width=6)
        layer.putalpha(layer.getchannel("A").point(lambda value: value*(1-p)))
        panel.alpha_composite(layer, (x-120, y-120))


def request(t):
    card = plate((860, 444), 46)
    card.paste(HEADER, (0, 0))
    card.putalpha(mask(card.size, 46))
    prompt = "Make me a fare checker I can reuse."
    count = round(len(prompt)*min(1, max(0, (t-16.02)/1.44)))
    lines = [prompt[:min(23, count)], prompt[23:count]]
    draw = ImageDraw.Draw(card)
    draw.rounded_rectangle((31, 156, 829, 405), radius=42, fill="white", outline="#dae2db", width=3)
    for n, line in enumerate(lines):
        label(card, 69, 214+63*n, line, 45)
    if t<17.55:
        n = int(count>23)
        x = round(72+font(45, "medium").getlength(lines[n]))
        draw.line((x, 189+63*n, x, 239+63*n), fill=GREEN, width=4)
    draw.ellipse((712, 290, 798, 376), fill=GREEN)
    draw.line((755, 353, 755, 313), fill="white", width=5)
    draw.line((735, 333, 755, 313, 775, 333), fill="white", width=5)
    tap(card, 755, 333, t-17.48)
    return card


def checker(t):
    """Reflow the controls of assets/readme/fare.gif for small screens."""
    panel = plate((860, 784), 48)
    label(panel, 430, 54, "Fare check", 36, INK, "bold", "mm")
    route(panel, 145, t-17.9)
    draw = ImageDraw.Draw(panel)
    draw.rounded_rectangle((42, 212, 818, 302), radius=24, fill="#e3eee0")
    draw.rounded_rectangle((68, 235, 111, 278), radius=9, fill="white", outline="#82978b", width=3)
    label(panel, 134, 256, "Check a bag", 36)
    editing = 20.22 <= t < 21.52
    basic = 179 if t >= 20.97 else 189
    for i, (name, price) in enumerate([("Basic", basic), ("Standard", 209)]):
        x = 42+399*i
        draw.rounded_rectangle((x, 330, x+377, 594), radius=26, outline=GREEN if not i else "#d9ddd1",
                               width=4 if not i else 2, fill="#fffef8")
        label(panel, x+26, 385, name, 40, INK, "bold")
        draw.rounded_rectangle((x+23, 431, x+354, 512), radius=14, fill="#e5f1e8" if not i and editing else "#f4f5ef",
                               outline=GREEN if not i and editing else "#ebede5", width=3)
        label(panel, x+43, 471, f"$ {price}", 46, INK, "medium")
        if editing and not i:
            draw.line((x+173, 447, x+173, 493), fill=GREEN, width=3)
        label(panel, x+26, 550, "Bag fee   $55" if not i else "Bag included", 30, GREEN)
    draw.rounded_rectangle((42, 620, 818, 742), radius=26, fill="#155640")
    message = "Basic saves $" + str(209-basic)
    pulse = math.sin(math.pi*progress(t, 20.97, .64))
    label(panel, 430, 678, message, 54+round(6*pulse), PALE, "bold", "mm")
    tap(panel, 201, 468, t-20.07)
    return panel


@lru_cache(maxsize=12)
def headline(text, accent, wide):
    layer = Image.new("RGBA", (920, 340))
    x, anchor = (8, "lm") if wide else (460, "mm")
    limit = 798 if wide else 890
    label(layer, x, 78, text, 127, PAPER, "bold", anchor, limit)
    label(layer, x, 216, accent, 132, GOLD, "italic", anchor, limit)
    return layer


@lru_cache(maxsize=8)
def shadow(size):
    w, h = size
    layer = Image.new("RGBA", (w+168, h+168), (0, 10, 7, 0))
    alpha = Image.new("L", layer.size)
    alpha.paste(125, (84, 84, 84+w, 84+h))
    layer.putalpha(alpha.filter(ImageFilter.GaussianBlur(43)))
    return layer


def slide(canvas, panel, cx, cy, opacity):
    x = cx-panel.width/2
    y = cy-panel.height/2 + 63*(1-opacity)
    put(canvas, shadow(panel.size), x-84, y-45, opacity)
    put(canvas, panel, x, y, opacity)


def closing(canvas, wide):
    cx = canvas.width//2
    y = 265 if wide else 635
    # Static official mark, with the invitation underneath.
    put(canvas, bear(298), cx-149, y-130)
    label(canvas, cx, y+260, "Ulemii", 139, PAPER, "bold", "mm")
    label(canvas, cx, y+400, "ulemii.com", 49, PALE, "medium", "mm")
    button = plate((478, 117), 58, GOLD)
    label(button, 239, 56, "Apply for trial", 53, INK, "bold", "mm")
    put(canvas, button, cx-239, y+497)


def frame(back, t, poster=False):
    canvas = back.copy()
    w, h = back.size
    wide = w > h
    cx, cy = (1400, 540) if wide else (540, 1000)
    # Distant navigation lights travel along the flight arcs.
    draw = ImageDraw.Draw(canvas, "RGBA")
    for radius, offset in [(537, 2.6), (647, 5.7), (850, .4)]:
        a = offset + t*.13
        for i in range(24):
            px = cx+math.cos(a-.005*i)*radius
            py = cy+math.sin(a-.005*i)*radius
            r = 5 if i==0 else 2
            draw.ellipse((px-r, py-r, px+r, py+r), fill=(234, 206, 139, 197-8*i))
    if t>=22.77:
        closing(canvas, wide)
        return canvas
    left, top = (112, 84) if wide else (93, 134)
    brand(canvas, left, top, 92)
    if wide:
        label(canvas, 463, top+50, "/  DEMO FARES", 25, "#ccd7c8", "mono")
    else:
        label(canvas, w-left, top+46, "DEMO FARES", 25, "#e1e0cb", "mono", "rm")
    start, main, accent = next(s for s in reversed(TITLES) if t>=s[0])
    incoming = progress(t, start, .29) if start else 1
    title = headline(main, accent, wide)
    put(canvas, title, 104 if wide else 80, (362 if wide else 274)+40*(1-incoming), incoming)
    if not poster:
        text = next(line for at, line in reversed(CAPTIONS) if t>=at)
        if wide:
            label(canvas, left, 855, text, 44, PAPER, "medium", "lm", 800)
        else:
            label(canvas, 540, 1505, text, 49, PAPER, "medium", "mm", 884)
        timeline_y = 786 if wide else 1428
        x1, x2 = (left, 870) if wide else (110, 970)
        draw.line((x1, timeline_y, x2, timeline_y), fill=(244, 244, 230, 60), width=4)
        draw.line((x1, timeline_y, x1+(x2-x1)*t/22.77, timeline_y), fill=PALE, width=4)
    cy += 8*math.sin(2.6*t)
    # Overlap panels on each cut to keep the thread of the conversation visible.
    for begin, end, paint in [(0, 2.34, ticket), (2.34, 16.0, chat),
                            (16.0, 17.91, request), (17.91, 22.77, checker)]:
        if t<begin-.18 or t>=end+.15:
            continue
        fade_in = progress(t, begin-.18, .33) if begin else 1
        fade_out = progress(t, end-.18, .33)
        slide(canvas, paint(t), cx, cy-135*fade_out, fade_in*(1-fade_out))
    if t>22.51:
        final = back.copy()
        closing(final, wide)
        return Image.blend(canvas, final, progress(t, 22.51, .26))
    return canvas


def render(wide, preview=None):
    size = (1920, 1080) if wide else (1080, 1920)
    name = "x" if wide else "vertical"
    back = background(*size)
    if preview:
        for time in [.65, 4.8, 7.5, 10, 13, 15, 17.6, 19, 21.2, 23.8]:
            shot = frame(back, time)
            shot.thumbnail((800, 800))
            shot.save(preview/f"{name}-{time}.jpg", quality=91)
        return
    with TemporaryDirectory(dir=ROOT) as tmp:
        output = Path(tmp)/(name+".mp4")
        cmd = ["ffmpeg", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", f"{size[0]}x{size[1]}", "-r", str(FPS), "-i", "pipe:0",
               "-i", str(ROOT/"narration.m4a"), "-i", str(ROOT/"bed.m4a"),
               "-filter_complex", MIX, "-map", "0:v", "-map", "[mix]",
               "-c:v", "libx264", "-threads", "5", "-pix_fmt", "yuv420p", "-preset", "fast",
               "-crf", "17", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart",
               "-t", str(SECONDS), str(output)]
        with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
            with encoder.stdin:
                for number in range(FPS*SECONDS):
                    encoder.stdin.write(frame(back, number/FPS).tobytes())
            if encoder.wait():
                raise RuntimeError("FFmpeg encoding failed")
        poster = "poster.jpg" if wide else "portrait.jpg"
        frame(back, .81, poster=True).save(ROOT/poster, quality=92, optimize=True)
        output.replace(ROOT/output.name)


if __name__=="__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--preview", type=Path, help="existing directory for storyboard frames")
    args = parser.parse_args()
    for wide in (True, False):
        render(wide, args.preview)
