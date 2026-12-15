#!/usr/bin/env python
"""Regenera iconos y banners de RustyTranslate desde el logo pack.

Uso:
    python scripts/generate_icons.py [ruta-logo-pack]

Por defecto usa D:\\MIS APPS\\traductor-rust-logo-pack. Requiere Pillow.
Genera: assets/icons/icon.png, .ico multi-size, .icns, PNGs hicolor (Linux),
assets/banner.png, assets/github-social.png y recursos Android en android/.
"""
import struct
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
PACK = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(r"D:\MIS APPS\traductor-rust-logo-pack")

MASTER = PACK / "traductor-rust-logo-sin-fondo.png"      # 1024x1024 squircle
SYMBOL = PACK / "traductor-rust-simbolo-sin-fondo.png"   # 970x950 globo+rayo
BANNER = PACK / "traductor-rust-banner.png"              # 2400x816
SOCIAL = PACK / "traductor-rust-github-social-1280x640.png"


def resized(img: Image.Image, size: int) -> Image.Image:
    return img.resize((size, size), Image.LANCZOS)


def write_icns(master: Image.Image, dest: Path) -> None:
    """ICNS manual: entradas PNG con OSType por tamaño (icp4..ic10)."""
    entries = {
        b"icp4": 16, b"icp5": 32, b"ic11": 32, b"icp6": 64,
        b"ic07": 128, b"ic08": 256, b"ic09": 512, b"ic10": 1024,
    }
    chunks = b""
    for ostype, size in entries.items():
        buf = _png_bytes(resized(master, size))
        chunks += ostype + struct.pack(">I", len(buf) + 8) + buf
    dest.write_bytes(b"icns" + struct.pack(">I", len(chunks) + 8) + chunks)


def _png_bytes(img: Image.Image) -> bytes:
    import io
    b = io.BytesIO()
    img.save(b, format="PNG")
    return b.getvalue()


def main() -> None:
    for p in (MASTER, SYMBOL, BANNER, SOCIAL):
        if not p.exists():
            raise SystemExit(f"Falta en el pack: {p}")

    master = Image.open(MASTER).convert("RGBA")
    symbol = Image.open(SYMBOL).convert("RGBA")

    icons = ROOT / "assets" / "icons"
    icons.mkdir(parents=True, exist_ok=True)

    # --- Escritorio ---
    resized(master, 1024).save(icons / "icon.png")
    master.save(
        icons / "rustytranslate.ico",
        format="ICO",
        sizes=[(16, 16), (20, 20), (24, 24), (32, 32), (40, 40),
               (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    write_icns(master, icons / "rustytranslate.icns")

    # Linux / freedesktop hicolor
    for size in (16, 32, 48, 64, 128, 256, 512):
        d = icons / "hicolor" / f"{size}x{size}" / "apps"
        d.mkdir(parents=True, exist_ok=True)
        resized(master, size).save(d / "rustytranslate.png")
    d = icons / "hicolor" / "scalable" / "apps"
    d.mkdir(parents=True, exist_ok=True)
    resized(master, 512).save(d / "rustytranslate.png")

    # --- GitHub ---
    Image.open(BANNER).save(ROOT / "assets" / "banner.png")
    Image.open(SOCIAL).save(ROOT / "assets" / "github-social.png")

    # --- Android ---
    res = ROOT / "android" / "app" / "src" / "main" / "res"
    densities = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
    for name, px in densities.items():
        d = res / f"mipmap-{name}"
        d.mkdir(parents=True, exist_ok=True)
        resized(master, px).save(d / "ic_launcher.png")
        resized(master, px).save(d / "ic_launcher_round.png")

    # Adaptive icon: lienzo 108dp (432px) con el símbolo en la safe zone (~66dp)
    fg = Image.new("RGBA", (432, 432), (0, 0, 0, 0))
    glyph = resized(symbol.crop(symbol.getbbox() or symbol.getdata().getbbox()), 288)
    fg.alpha_composite(glyph, ((432 - glyph.width) // 2, (432 - glyph.height) // 2))
    fd = res / "drawable-xxxhdpi"
    fd.mkdir(parents=True, exist_ok=True)
    fg.save(fd / "ic_launcher_foreground.png")

    anydpi = res / "mipmap-anydpi-v26"
    anydpi.mkdir(parents=True, exist_ok=True)
    adaptive = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        "<adaptive-icon xmlns:android=\"http://schemas.android.com/apk/res/android\">\n"
        '    <background android:drawable="@color/ic_launcher_background"/>\n'
        '    <foreground android:drawable="@drawable/ic_launcher_foreground"/>\n'
        "</adaptive-icon>\n"
    )
    (anydpi / "ic_launcher.xml").write_text(adaptive, encoding="utf-8")
    (anydpi / "ic_launcher_round.xml").write_text(adaptive, encoding="utf-8")

    values = res / "values"
    values.mkdir(parents=True, exist_ok=True)
    (values / "ic_launcher_background.xml").write_text(
        '<?xml version="1.0" encoding="utf-8"?>\n'
        "<resources>\n"
        '    <color name="ic_launcher_background">#16100B</color>\n'
        "</resources>\n",
        encoding="utf-8",
    )
    print(f"Iconos generados desde {PACK} -> {icons} y {res}")


if __name__ == "__main__":
    main()
