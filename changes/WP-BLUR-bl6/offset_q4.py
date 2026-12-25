"""Độ lệch của thuật toán bóng đổ (WP-BLUR 3.7: chập ở `d = 1` rồi dịch `offset` bằng song tuyến) so lý tưởng (nhân Gaussian
dịch đúng `offset`), `f64`, mã sRGB, lớn nhất qua bóng đen/nền trắng và trắng/đen. Hình 40 × 40 px. Số ở WP-BLUR 11.7.
Còn hở: Q4 (tối đa 3 mã) CHƯA đạt khi σ dưới khoảng 2,5 px với offset lẻ; chờ quyết ở issue #325.

Lề 24 px đủ cho σ tới 4 px (`⌈4σ⌉ + 1 + offset`). Chạy: python3 changes/WP-BLUR-bl6/offset_q4.py
"""

import math
import sys

sys.stdout.reconfigure(encoding="utf-8")
enc=lambda x:(12.92*x if x<=.0031308 else 1.055*x**(1/2.4)-.055) if x>0 else 0
N,a,b=80,24,64
src=[1.0 if a<=i<b else 0.0 for i in range(N)]
at=lambda s,i:s[i] if 0<=i<len(s) else 0.0
def alg(s,off):
    K=math.ceil(4*s);w=[math.exp(-j*j/(2*s*s)) for j in range(K+1)];t=w[0]+2*sum(w[1:]);w=[v/t for v in w]
    bl=[sum(w[abs(j)]*at(src,i+j) for j in range(-K,K+1)) for i in range(N)]
    o=[]
    for p in range(N):
        u=p-off;f=math.floor(u);r=u-f;o.append((1-r)*at(bl,f)+r*at(bl,f+1))
    return o
def ideal(s,off):
    R=math.ceil(6*s);o=[]
    for p in range(N):
        c=p-off;g=[(math.exp(-(c-q)**2/(2*s*s)),at(src,q)) for q in range(math.ceil(c-R),math.floor(c+R)+1)]
        o.append(sum(x*y for x,y in g)/sum(x for x,_ in g))
    return o
def mx(s,ox,oy):
    A,B=(alg(s,ox),alg(s,oy)),(ideal(s,ox),ideal(s,oy));m=0
    for bw in (0,1): # 0: bóng đen nền trắng; 1: bóng trắng nền đen
        for y in range(N):
            for x in range(N):
                if a<=x<b and a<=y<b: continue
                f=[P[0][x]*P[1][y] for P in (A,B)]
                v=[round(255*enc(max(0,min(1,q if bw else 1-q)))) for q in f];m=max(m,abs(v[0]-v[1]))
    return m
for s in (0.25, 0.5, 1, 1.5, 2, 2.5, 3, 4): print(f'σ {s} px: offset (5,5; -3,25) {mx(s, 5.5, -3.25)}, (0,25; 0,25) {mx(s, .25, .25)}, (5; -3) {mx(s, 5, -3)}')
