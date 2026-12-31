# Textures carrées qui se répètent sans raccord : couleur claire (teintée ensuite par sommet) + relief.
import numpy as np, sys, zlib, struct
out=sys.argv[-1]; N=512; rng=np.random.default_rng(7)
def png(path,a):
    a=(np.clip(a,0,1)*255+.5).astype(np.uint8); h,w,c=a.shape
    raw=b''.join(b'\0'+a[y].tobytes() for y in range(h)); ch=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    open(path,'wb').write(b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',w,h,8,6 if c==4 else 2,0,0,0))+ch(b'IDAT',zlib.compress(raw,9))+ch(b'IEND',b''))
fy,fx=np.meshgrid(np.fft.fftfreq(N)*N,np.fft.fftfreq(N)*N,indexing='ij')
def noise(power=1.6,sx=1.,sy=1.,lo=1.):
    f=np.sqrt((fx*sx)**2+(fy*sy)**2); amp=np.where(f>=lo,1/np.maximum(f,lo)**power,0); amp[0,0]=0
    n=np.fft.ifft2(np.fft.fft2(rng.standard_normal((N,N)))*amp).real; n=(n-n.mean())/n.std(); return n
def st(a,b,x): t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)
def col(*c): return np.array(c,float)[None,None,:]
def mix(a,b,t): return a*(1-t[...,None])+b*t[...,None]
def relief(h,k):
    gx=(np.roll(h,-1,1)-np.roll(h,1,1))*k; gy=(np.roll(h,-1,0)-np.roll(h,1,0))*k
    n=np.stack([-gx,-gy,np.ones_like(h)],-1); return n/np.linalg.norm(n,axis=-1,keepdims=True)*.5+.5
def save(name,c,h,k): png(f'{out}/{name}.png',np.broadcast_to(c,(N,N,3))); png(f'{out}/{name}_relief.png',relief(h,k)); print('#',name,round(float(c.mean()),2))
# bois : fil dans le sens U
g=noise(1.3,14,1,3); g2=noise(1.,30,1,8); crack=st(1.5,2.1,noise(1.1,22,1,5)); big=noise(2,3,1)
c=mix(col(.60,.47,.35),col(.86,.73,.58),st(-1.6,1.6,g+.35*g2)); c=c*(1+.05*big[...,None]); c=mix(c,col(.20,.14,.10),crack*.85)
save('bois',c,g*.25+g2*.12-crack*1.6,.9)
# peinture usee sur tole
w=noise(1.7)+.35*noise(.9); chip=st(1.55,1.7,w); rim=st(1.25,1.55,w)*(1-chip); dirt=st(-.3,2.2,noise(1.8,1,1)); scr=st(2.3,2.9,noise(1.,1,26,6))
c=mix(col(.93,.92,.89),col(.74,.66,.56),dirt*.55); c=mix(c,col(.50,.30,.19),rim*.7); c=mix(c,col(.33,.27,.25),chip); c=mix(c,col(.62,.6,.58),scr*.6)
save('tole',c,-chip*1.2-scr*.4+noise(2.2)*.1,1.1)
# acier nu
b=noise(.8,1,18,4); r=st(.6,1.9,noise(1.8)); c=mix(col(.66,.67,.69),col(.82,.83,.85),st(-1.5,1.5,b)); c=mix(c,col(.52,.33,.22),r*.75)
save('acier',c,b*.12+r*noise(.8)*.35,.7)
# toile tissee
yy,xx=np.mgrid[0:N,0:N]/N; k=2*np.pi*64; wv=np.sin(xx*k)*np.sign(np.sin(yy*k/2))*.5+np.sin(yy*k)*np.sign(np.sin(xx*k/2))*.5
stain=st(-.2,2.2,noise(2)); fold=noise(2.6,1,1)
c=mix(col(.93,.90,.84),col(.70,.60,.47),stain*.6)*(1+.05*wv[...,None])*(1+.03*noise(.7)[...,None])
save('toile',c,wv*.35+fold*.8,.8)
# pierre
a=noise(1.7); pit=st(1.2,1.9,noise(1.1,1,1,8)); c=mix(col(.68,.64,.60),col(.92,.89,.85),st(-1.8,1.8,a)); c=mix(c,col(.42,.38,.35),pit*.7)
save('pierre',c,a*.5+noise(1.)*.35-pit*1.1,1.3)
# cellules solaires : 4 x 4 par texture
q=4; u=(xx*q)%1; v=(yy*q)%1; edge=np.minimum(np.minimum(u,1-u),np.minimum(v,1-v)); corner=(np.abs(u-.5)+np.abs(v-.5))>.90
gap=((edge<.022)|corner).astype(float); bus=(np.minimum(np.abs(u-.3),np.abs(u-.7))<.012).astype(float); fing=(np.abs(((v*24)%1)-.5)<.07).astype(float)
cell=rng.uniform(.85,1.15,(q,q)); cell=cell[(yy*q).astype(int),(xx*q).astype(int)]
c=mix(col(.05,.10,.26),col(.09,.20,.44),st(-1.5,1.5,noise(1.4)))*cell[...,None]; c=mix(c,col(.30,.38,.52),fing*.35); c=mix(c,col(.70,.74,.78),bus); c=mix(c,col(.62,.66,.70),gap)
save('cellules',c,-gap*.5,.5)
