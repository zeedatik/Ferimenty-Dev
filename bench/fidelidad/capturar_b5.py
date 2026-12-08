"""Rasteriza en macOS el SVG compilado de los dos planos focales de B2a, sin navegador."""
import json
from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2] / "pruebas/fidelidad-a/bloques/b5-replay"


def capture(stem):
    html = (ROOT / f"{stem}.html").read_text()
    colors = dict(re.findall(r"(--[\w-]+):(#[\da-fA-F]{6})", html))
    start = html.index('<svg class="art"')
    art = ET.fromstring(html[start:html.index("</div>", start)].strip())
    assert len(art) == 1 and "data-fragment" in art[0].attrib
    width, height = int(art.attrib["width"]), int(art.attrib["height"])
    art.set("xmlns", "http://www.w3.org/2000/svg")
    art.insert(0, ET.Element("rect", width=str(width), height=str(height), fill=colors["--bg"]))
    svg = re.sub(r"var\((--[\w-]+)\)", lambda m: colors[m[1]], ET.tostring(art, encoding="unicode"))
    source = ROOT / f"{stem}.svg"
    png = ROOT / f"{stem}.png"
    source.write_text(svg)
    subprocess.run(["sips", "-s", "format", "png", source, "--out", png], check=True)
    pixels = subprocess.check_output(["ffmpeg", "-v", "error", "-i", png, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
    assert len(pixels) == width * height * 3
    row_size = width * 3
    background = bytes.fromhex(colors["--bg"][1:]) * width
    assert pixels[:row_size] == pixels[-row_size:] == background
    rows = [y for y in range(height) if pixels[y * row_size:(y + 1) * row_size] != background]
    visible = max(rows) - min(rows) + 1
    assert visible / height >= 0.18
    return {"filas_visibles": visible, "alto": height, "fraccion": visible / height}


if __name__ == "__main__":
    results = {stem: capture(stem) for stem in ["pangolin-b02", "ajolote-b01"]}
    print(json.dumps(results, indent=2))
    (ROOT / "medidas.json").write_text(json.dumps(results, indent=2) + "\n")
