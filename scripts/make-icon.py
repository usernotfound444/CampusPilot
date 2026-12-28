import struct,zlib,pathlib
out=pathlib.Path(__file__).resolve().parents[1]/'src-tauri'/'icons'
out.mkdir(parents=True,exist_ok=True)
def png(n):
 def chunk(t,d):return struct.pack('!I',len(d))+t+d+struct.pack('!I',zlib.crc32(t+d)&0xffffffff)
 rows=[]
 for y in range(n):
  row=bytearray([0])
  for x in range(n):
   a=x/n;b=y/n
   color=(18,27,43,255)
   if .16<a<.84 and .16<b<.84 and (a<.19 or a>.81 or b<.19 or b>.81):color=(42,63,85,255)
   if .25<a<.75 and abs(b-(.68-.42*(a-.25)))<.038:color=(76,224,190,255)
   if .25<a<.75 and abs(b-(.32+.42*(a-.25)))<.038:color=(76,224,190,255)
   if .48<a<.55 and .44<b<.76:color=(127,166,255,255)
   row.extend(color)
  rows.append(row)
 return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('!2I5B',n,n,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(b''.join(rows),9))+chunk(b'IEND',b'')
 for_dummy=None
for n,name in [(32,'32x32.png'),(128,'128x128.png'),(256,'128x128@2x.png')]: (out/name).write_bytes(png(n))
p=png(256)
(out/'icon.ico').write_bytes(struct.pack('<HHH',0,1,1)+struct.pack('<BBBBHHII',0,0,0,0,1,32,len(p),22)+p)
