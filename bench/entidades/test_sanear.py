"""Cargas hostiles contra el saneador de entidades (prototipo de ENT-3 para SVG de LLM).
Uso: python3 bench/entidades/test_sanear.py   (sale con codigo != 0 si algo pasa o si lo bueno se rechaza)"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sanear import sanitize  # noqa: E402

H = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">'
HOSTILE = {
    "script": H + "<script>alert(1)</script></svg>",
    "onload": H + '<rect onload="x()" width="3" height="3"/></svg>',
    "onclick-g": H + '<g onclick="x()"><rect width="3" height="3"/></g></svg>',
    "xlink-image": '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 128 128"><image xlink:href="http://x/a.png"/></svg>',
    "href-use": H + '<use href="#a"/></svg>',
    "doctype-entity": '<!DOCTYPE svg [<!ENTITY a "b">]>' + H + "</svg>",
    "billion-laughs": '<!DOCTYPE l [<!ENTITY a "aaaa"><!ENTITY b "&a;&a;&a;">]>' + H + "</svg>",
    "cdata": H + "<g><![CDATA[<script>]]></g></svg>",
    "comment": H + "<!-- x --></svg>",
    "pi": '<?xml-stylesheet href="x.css"?>' + H + "</svg>",
    "foreignObject": H + "<foreignObject><div/></foreignObject></svg>",
    "style-attr": H + '<rect style="fill:red" width="3" height="3"/></svg>',
    "style-tag": H + "<style>*{fill:red}</style></svg>",
    "text": H + "<text>hola</text></svg>",
    "fill-url": H + '<rect fill="url(javascript:1)" width="3" height="3"/></svg>',
    "fill-name": H + '<rect fill="red" width="3" height="3"/></svg>',
    "d-injection": H + '<path d="M0 0 L1 1 <script>"/></svg>',
    "transform-inject": H + '<g transform="translate(1) foo(2)"><rect width="3" height="3"/></g></svg>',
    "viewbox-big": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 99999 99999"><rect width="3" height="3"/></svg>',
    "wrong-ns": '<svg xmlns="http://evil" viewBox="0 0 128 128"><rect width="3" height="3"/></svg>',
    "id-injection": H + '<g id="a&quot; onload=&quot;x"><rect width="3" height="3"/></g></svg>',
    "id-bad": H + '<g id="A b"><rect width="3" height="3"/></g></svg>',
    "id-dup": H + '<g id="a"/><g id="a"/></svg>',
    "javascript-uri": H + '<a href="javascript:alert(1)"><rect width="3" height="3"/></a></svg>',
    "data-uri": H + '<rect fill="data:image/png;base64,AAAA" width="3" height="3"/></svg>',
    "nul": H + "<rect width=\"3\x00\" height=\"3\"/></svg>",
    "too-many-nodes": H + "".join('<rect width="3" height="3"/>' for _ in range(97)) + "</svg>",
    "too-big": H + "<g>" + "<rect width=\"3\" height=\"3\"/>" * 700 + "</g></svg>",
    "deep-groups": H + "<g><g><g><g><rect width=\"3\" height=\"3\"/></g></g></g></g></svg>",
    "huge-number": H + '<rect x="1e9" width="3" height="3"/></svg>',
    "text-inside-g": H + "<g>texto<rect width=\"3\" height=\"3\"/></g></svg>",
    "child-of-rect": H + '<rect width="3" height="3"><rect width="3" height="3"/></rect></svg>',
    "broken-xml": H + "<rect width=3></svg>",
    "html-wrapper": "<html><body>" + H + "</svg></body></html>",
    "empty": "",
}
GOOD = {
    "basico": H + '<g id="body"><rect x="10" y="10" width="40" height="30" fill="#e76f51" stroke="#264653" stroke-width="3"/></g></svg>',
    "path": H + '<path d="M10 10 L60 10 Q70 40 10 60 Z" fill="#2a9d8f"/></svg>',
    "transform": H + '<g id="car" transform="translate(10 4) scale(0.9)"><circle cx="30" cy="90" r="12" fill="#264653"/></g></svg>',
}

fallos = 0
for nombre, carga in HOSTILE.items():
    ok, limpio, errs, _ = sanitize(carga)
    if ok:
        fallos += 1
        print(f"FALLO: la carga hostil `{nombre}` paso: {limpio[:100]}")
for nombre, carga in GOOD.items():
    ok, limpio, errs, _ = sanitize(carga)
    if not ok:
        fallos += 1
        print(f"FALLO: el SVG valido `{nombre}` se rechazo: {errs}")
print(f"{len(HOSTILE)} cargas hostiles, {len(GOOD)} validas, fallos: {fallos}")
sys.exit(1 if fallos else 0)
