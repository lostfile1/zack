#!/usr/bin/env python3
"""embed.py WASM TEMPLATE OUT: put the wasm module into the page as base64."""
import base64
import sys

wasm, template, out = sys.argv[1:4]
page = open(template, encoding="utf-8").read()
marker = "/*WASM_BASE64*/"
if page.count(marker) != 1:
    sys.exit(f"{template}: expected exactly one {marker}")
data = base64.b64encode(open(wasm, "rb").read()).decode()
open(out, "w", encoding="utf-8").write(page.replace(marker, data))
print(f"{out}: {len(data) // 1024} KB of wasm embedded")
