"""Tile only a region of a sheet: x0 y0 x1 y1 in full-resolution pixels.

Usage: python crop.py SHEET.TIF OUT_PREFIX X0 Y0 X1 Y1 COLS ROWS
Needs Pillow.
"""
import sys
from PIL import Image
Image.MAX_IMAGE_PIXELS=None
src,out=sys.argv[1],sys.argv[2]
x0,y0,x1,y1,cols,rows=map(int,sys.argv[3:9])
im=Image.open(src).convert("L")
tw,th=(x1-x0)//cols,(y1-y0)//rows; ov=200
for r in range(rows):
  for c in range(cols):
    b=(max(0,x0+c*tw-ov),max(0,y0+r*th-ov),min(im.size[0],x0+(c+1)*tw+ov),min(im.size[1],y0+(r+1)*th+ov))
    t=im.crop(b); t.thumbnail((1800,1800)); t.save(f"{out}_{r}{c}.png")
