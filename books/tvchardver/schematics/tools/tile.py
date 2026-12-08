"""Cut a scanned sheet into overlapping tiles small enough to read (max 1800 px).

Usage: python tile.py SHEET.TIF OUT_PREFIX COLS ROWS  -> OUT_PREFIX_<row><col>.png
Needs Pillow.
"""
import sys
from PIL import Image
Image.MAX_IMAGE_PIXELS=None
src,out,cols,rows=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4])
im=Image.open(src).convert("L"); W,H=im.size
tw,th=W//cols,H//rows; ov=250
for r in range(rows):
  for c in range(cols):
    box=(max(0,c*tw-ov),max(0,r*th-ov),min(W,(c+1)*tw+ov),min(H,(r+1)*th+ov))
    t=im.crop(box); t.thumbnail((1800,1800)); t.save(f"{out}_{r}{c}.png")
    print(f"{out}_{r}{c}.png",box)
