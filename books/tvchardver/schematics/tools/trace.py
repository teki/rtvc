"""Follow orthogonal wires on a scanned sheet.

Starts at (x, Y) for each X, heading down, goes straight through crossings,
bridges small scan gaps and turns only at corners. Prints the corner points and
where the wire ends (END: nothing further, AMBIG: reached a box or junction).
Compare the end point with the row borders of the connector it reaches.

Usage: python trace.py SHEET.TIF Y X1,X2,...
Needs Pillow.
"""
import sys
from PIL import Image, ImageFilter
Image.MAX_IMAGE_PIXELS=None
im=Image.open(sys.argv[1]).convert("L").filter(ImageFilter.BoxBlur(4))
px=im.load(); W,H=im.size
def dark(x,y):
  return 0<=x<W and 0<=y<H and px[x,y]<200
def recenter(x,y,dx,dy):
  # move perpendicular to the centre of the line
  R=16
  if dx==0:
    a=x
    while dark(a-1,y) and x-a<R: a-=1
    b=x
    while dark(b+1,y) and b-x<R: b+=1
    return ((a+b)//2,y) if (x-a<R and b-x<R) else (x,y)
  a=y
  while dark(x,a-1) and y-a<R: a-=1
  b=y
  while dark(x,b+1) and b-y<R: b+=1
  return (x,(a+b)//2) if (y-a<R and b-y<R) else (x,y)
def runlen(x,y,dx,dy,maxl=200):
  n=0
  while n<maxl and dark(x+dx*(n+1),y+dy*(n+1)): n+=1
  return n
def trace(x,y,dx,dy,maxsteps=20000):
  path=[(x,y)]
  for _ in range(maxsteps):
    x,y=recenter(x,y,dx,dy)
    if runlen(x,y,dx,dy,40)>=40:
      x+=dx*4;y+=dy*4;continue
    n0=runlen(x,y,dx,dy,40); jumped=False
    for k in range(n0+2,n0+70,2):
      if all(dark(x+dx*(k+j),y+dy*(k+j)) for j in range(0,40,4)) and \
         not any(runlen(x+dx*n0+ndx*14,y+dy*n0+ndy*14,ndx,ndy,80)>=80 for ndx,ndy in ((dy,dx),(-dy,-dx))):
        x+=dx*k;y+=dy*k;jumped=True;break
    if jumped: continue
    # end of straight segment: step to the line end, then look sideways
    n=runlen(x,y,dx,dy,40); x+=dx*n; y+=dy*n
    turns=[]
    for ndx,ndy in ((dy,dx),(-dy,-dx)):
      # back off half a line width to the centre of the corner
      for back in range(0,16,2):
        cx,cy=x-dx*back,y-dy*back
        if runlen(cx+ndx*14,cy+ndy*14,ndx,ndy,80)>=80: turns.append((ndx,ndy,cx,cy));break
    if len(turns)!=1:
      path.append((x,y,"END" if not turns else "AMBIG"));return path
    dx,dy,x,y=turns[0]; x+=dx*20;y+=dy*20; path.append((x,y))
  return path
f=sys.argv[1]; y0=int(sys.argv[2])
for x0 in map(int,sys.argv[3].split(",")):
  p=trace(x0,y0,0,1)
  print(x0, " -> ".join(str(q) for q in p))
