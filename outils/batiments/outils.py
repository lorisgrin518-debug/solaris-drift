# Outils de modelage : tout est en repère du jeu (Y vers le haut, metres).
import bpy, bmesh, math, random, json, struct
import numpy as np
from mathutils import Vector as V, Matrix as M, Quaternion, noise as mn
from mathutils.bvhtree import BVHTree
R=random.Random(3)
TAU=math.tau
def rx(a): return M.Rotation(a,4,'X')
def ry(a): return M.Rotation(a,4,'Y')
def rz(a): return M.Rotation(a,4,'Z')
def at(x,y,z): return M.Translation((x,y,z))
# metres couverts par une repetition de texture
SCALE=dict(bois=1.1,tole=1.6,acier=1.2,toile=1.3,pierre=1.5,cellules=.68)
# matieres sans texture, ou la couleur vient seulement des sommets
SOFT=('feuille','gemme','nid','petale','braise')
CREAM=(.93,.86,.72); RED=(.80,.24,.17); TEAL=(.22,.52,.52); WOOD=(.80,.64,.48); DARK=(.46,.35,.27); PALE=(1.,.88,.72)
HULL=(.90,.89,.86); ORANGE=(.93,.47,.16); RUST=(.68,.40,.26); STEEL=(.80,.82,.85); GUN=(.34,.35,.38); BASALT=(.50,.44,.42); SAND=(.95,.74,.52); OCHRE=(.86,.60,.26); GREEN=(.40,.50,.30)
class Building:
    def __init__(s): s.pieces=[]
    def piece(s,core=False,move='',pivot=None): s.pieces.append(dict(core=core,move=move,pivot=pivot,tris=[])); return s
    def add(s,bm,m,mat,tint,uv='box',jit=.07,angle=50,flat=False,nor=None):
        """Transforme une forme locale, calcule normales adoucies, UV et tangentes, puis la range dans la piece courante."""
        k=1+R.uniform(-jit,jit); tint=(lambda f: lambda p: tuple(c*k for c in f(p)))(tint) if callable(tint) else tuple(c*k*(1+R.uniform(-jit,jit)*.25) for c in tint)
        bmesh.ops.recalc_face_normals(bm,faces=bm.faces) if uv!='cloth' else None
        bmesh.ops.triangulate(bm,faces=bm.faces); bm.normal_update()
        off=(R.random(),R.random()); sc=1/SCALE.get(mat,1.); cos=math.cos(math.radians(angle)); n3=m.to_3x3().inverted().transposed()
        ext=[max(v.co[i] for v in bm.verts)-min(v.co[i] for v in bm.verts) for i in range(3)]; lng=max(range(3),key=lambda i:ext[i])
        lay=bm.loops.layers.uv.active
        area={f:f.calc_area() for f in bm.faces}
        for f in bm.faces:
            n=f.normal; dom=max(range(3),key=lambda i:abs(n[i])); ax=[i for i in range(3) if i!=dom]
            if lng in ax: ax=[lng,[i for i in ax if i!=lng][0]]
            ca=f.calc_center_median(); a0=math.atan2(ca.z,ca.x); rad=max(.02,max(math.hypot(l.vert.co.x,l.vert.co.z) for l in f.loops)); cs=[]
            for l in f.loops:
                p=l.vert.co
                if flat: no=n.copy()
                else:
                    no=V((0,0,0))
                    for g in l.vert.link_faces:
                        if g.normal.dot(n)>cos: no+=g.normal*area[g]
                    no=no.normalized() if no.length>1e-9 else n.copy()
                if uv=='uv': t=(l[lay].uv.x,l[lay].uv.y)
                elif uv=='cloth': t=(l[lay].uv.x*sc+off[0],l[lay].uv.y*sc+off[1])
                elif uv=='cyl' and abs(n.y)<.75:
                    a=math.atan2(p.z,p.x) if math.hypot(p.x,p.z)>1e-5 else a0
                    a=a0+(a-a0+math.pi)%TAU-math.pi; t=(p.y*sc+off[0],a*rad*sc+off[1])
                else: t=(p[ax[0]]*sc+off[0],p[ax[1]]*sc+off[1])
                cs.append((p,no,t))
            (p0,_,t0),(p1,_,t1),(p2,_,t2)=cs; du1,dv1,du2,dv2=t1[0]-t0[0],t1[1]-t0[1],t2[0]-t0[0],t2[1]-t0[1]; det=du1*dv2-du2*dv1
            tan=((p1-p0)*dv2-(p2-p0)*dv1)*(1 if det>=0 else -1) if abs(det)>1e-12 else n.orthogonal(); w=1. if det>=0 else -1.
            tri=[]
            for p,no,t in cs:
                nn=(V(nor(m@p)) if nor else n3@no).normalized(); tt=m.to_3x3()@tan; tt=(tt-nn*tt.dot(nn)); tt=tt.normalized() if tt.length>1e-9 else nn.orthogonal().normalized()
                tri.append((m@p,nn,t,tt,w))
            if m.determinant()<0: tri.reverse()
            s.pieces[-1]['tris'].append((mat,tint,tri))
        bm.free()
    # --- formes ---
    def box(s,size,m,mat,tint,bevel=.012,cut=.5,wob=0,**k):
        bm=bmesh.new(); bmesh.ops.create_cube(bm,size=1); bmesh.ops.scale(bm,vec=size,verts=bm.verts)
        if bevel: bmesh.ops.bevel(bm,geom=bm.edges[:],offset=min(bevel,min(size)*.3),segments=2 if bevel>=.03 else 1,profile=.6,affect='EDGES')
        for i in range(3):
            c=int(size[i]//cut)
            for j in range(1,c+1):
                co=[0,0,0]; no=[0,0,0]; co[i]=-size[i]/2+size[i]*j/(c+1); no[i]=1
                bmesh.ops.bisect_plane(bm,geom=bm.verts[:]+bm.edges[:]+bm.faces[:],plane_co=co,plane_no=no)
        if wob:
            o=V((R.uniform(0,50),R.uniform(0,50),R.uniform(0,50)))
            for v in bm.verts: v.co+=mn.noise_vector(v.co*1.7+o)*wob
        s.add(bm,m,mat,tint,**k)
    def cyl(s,r,h,m,mat,tint,r2=None,seg=20,bevel=.012,wob=0,cuts=0,**k):
        """Cylindre dressé (axe Y), centré ; r en bas, r2 en haut."""
        bm=bmesh.new(); bmesh.ops.create_cone(bm,cap_ends=True,segments=seg,radius1=r,radius2=r if r2 is None else r2,depth=h); bmesh.ops.rotate(bm,verts=bm.verts,matrix=M.Rotation(-math.pi/2,3,'X'))
        if bevel: bmesh.ops.bevel(bm,geom=[e for e in bm.edges if any(len(f.verts)>4 for f in e.link_faces)],offset=min(bevel,r*.4,h*.3),segments=2 if bevel>=.03 else 1,profile=.5,affect='EDGES')
        for j in range(1,cuts+1): bmesh.ops.bisect_plane(bm,geom=bm.verts[:]+bm.edges[:]+bm.faces[:],plane_co=(0,-h/2+h*j/(cuts+1),0),plane_no=(0,1,0))
        if wob:
            o=V((R.uniform(0,50),R.uniform(0,50),0))
            for v in bm.verts: v.co+=mn.noise_vector(v.co*2.2+o)*wob
        s.add(bm,m,mat,tint,uv=k.pop('uv','cyl'),**k)
    def beam(s,a,b,r,mat,tint,r2=None,**k):
        """Rondin ou tube entre deux points."""
        a,b=V(a),V(b); d=b-a; q=V((0,1,0)).rotation_difference(d.normalized()); s.cyl(r,d.length,M.Translation((a+b)/2)@q.to_matrix().to_4x4(),mat,tint,r2=r2,**k)
    def ball(s,r,m,mat,tint,sub=3,wob=0,freq=1.6,flatten=None,**k):
        bm=bmesh.new(); bmesh.ops.create_icosphere(bm,subdivisions=sub,radius=1); o=V((R.uniform(0,90),R.uniform(0,90),0))
        for v in bm.verts:
            p=v.co.copy(); q=p*(1+wob*mn.noise(p*freq+o)+wob*.4*mn.noise(p*freq*2.7+o))
            v.co=V((q.x*r[0],q.y*r[1],q.z*r[2]))
            if flatten is not None and v.co.y<flatten: v.co.y=flatten+(v.co.y-flatten)*.12
        s.add(bm,m,mat,tint,**k)
    def tube(s,pts,r,mat,tint,seg=8,smooth=True,**k):
        pts=[V(p) for p in pts]
        if smooth and len(pts)>2:
            q=[]; e=[pts[0]]+pts+[pts[-1]]
            for i in range(1,len(e)-2):
                for j in range(5):
                    t=j/5; a,b,c,d=e[i-1],e[i],e[i+1],e[i+2]; q.append(.5*((2*b)+(c-a)*t+(2*a-5*b+4*c-d)*t*t+(3*b-a-3*c+d)*t**3))
            pts=q+[pts[-1]]
        bm=bmesh.new(); lay=bm.loops.layers.uv.new(); rings=[]; run=[0]; u=None
        for i,p in enumerate(pts):
            d=(pts[min(i+1,len(pts)-1)]-pts[max(i-1,0)]).normalized(); u=(d.orthogonal() if u is None else u-d*u.dot(d)).normalized(); w=d.cross(u)
            rings.append([bm.verts.new(p+(u*math.cos(TAU*j/seg)+w*math.sin(TAU*j/seg))*r) for j in range(seg)])
            if i: run.append(run[-1]+(p-pts[i-1]).length)
        for i in range(len(rings)-1):
            for j in range(seg):
                f=bm.faces.new((rings[i][j],rings[i][(j+1)%seg],rings[i+1][(j+1)%seg],rings[i+1][j]))
                for l,(a,b) in zip(f.loops,((i,j),(i,j+1),(i+1,j+1),(i+1,j))): l[lay].uv=(run[a],b/seg*TAU*r)
        bm.faces.new(rings[0][::-1]); bm.faces.new(rings[-1]); bm.normal_update(); s.add(bm,M.Identity(4),mat,tint,uv='cloth',angle=80,**k)
    def sheet(s,fn,nu,nv,mat,tint,thick=.02,size=(1,1),m=M.Identity(4),wrap=False,**k):
        """Surface fine a deux faces : fn(u,v) -> point ; sert aux toiles, couvertures et toles pliees."""
        g=[[V(fn(i/nu,j/nv)) for j in range(nv+1)] for i in range(nu+1)]; bm=bmesh.new(); lay=bm.loops.layers.uv.new(); L=[]
        def nor(i,j):
            a=(g[(i+1)%nu if wrap else min(i+1,nu)][j]-g[(i-1)%nu if wrap else max(i-1,0)][j]); b=g[i][min(j+1,nv)]-g[i][max(j-1,0)]; n=a.cross(b); return n.normalized() if n.length>1e-9 else V((0,1,0))
        for sg in (.5,-.5): L.append([[bm.verts.new(g[i][j]+nor(i,j)*thick*sg) for j in range(nv+1)] for i in range(nu+1)])
        def face(vs,uv):
            f=bm.faces.new(vs)
            for l,t in zip(f.loops,uv): l[lay].uv=(t[0]/nu*size[0],t[1]/nv*size[1])
        for i in range(nu):
            for j in range(nv):
                q=((i,j),(i+1,j),(i+1,j+1),(i,j+1)); face([L[0][a][b] for a,b in q],q); face([L[1][a][b] for a,b in q[::-1]],q[::-1])
        rim=[((i,0),(i+1,0)) for i in range(nu)]+[((i+1,nv),(i,nv)) for i in range(nu)]+([] if wrap else [((nu,j),(nu,j+1)) for j in range(nv)]+[((0,j+1),(0,j)) for j in range(nv)])
        for a,b in rim: face([L[1][a[0]][a[1]],L[1][b[0]][b[1]],L[0][b[0]][b[1]],L[0][a[0]][a[1]]],[(a[0],a[1]+.05),(b[0],b[1]+.05),b,a])
        bm.normal_update(); s.add(bm,m,mat,tint,uv='cloth',angle=70,**k)
    def skin(s,fn,nu,nv,mat,tint,m=M.Identity(4),size=(1,1),cap=True,angle=60,**k):
        """Volume plein : peau d'une seule epaisseur enroulee autour d'un axe, fn(u,v) avec u qui tourne vu de dessus dans le sens horaire."""
        bm=bmesh.new(); lay=bm.loops.layers.uv.new(); g=[[bm.verts.new(fn(i/nu,j/nv)) for j in range(nv+1)] for i in range(nu)]
        for i in range(nu):
            for j in range(nv):
                q=((i,j),(i+1,j),(i+1,j+1),(i,j+1)); f=bm.faces.new([g[a%nu][b] for a,b in q])
                for l,(a,b) in zip(f.loops,q): l[lay].uv=(b/nv*size[1],a/nu*size[0])
        if cap:
            f=bm.faces.new([g[i][nv] for i in range(nu)])
            for l in f.loops: l[lay].uv=(l.vert.co.x,l.vert.co.z)
        bm.normal_update(); s.add(bm,m,mat,tint,uv='cloth',angle=angle,**k)
    def rivets(s,pts,r,mat,tint):
        for p in pts: s.ball((r,r,r),at(*p),mat,tint,sub=1,jit=.02)
    # --- export ---
    def export(s,path):
        tris=[t for p in s.pieces for t in p['tris']]; vs=[]; fs=[]
        for mat,_,tri in tris:
            if mat in('feu','cristal','lueur'): continue
            fs.append((len(vs),len(vs)+1,len(vs)+2)); vs+=[c[0] for c in tri]
        n=len(vs); vs+=[V((-20,0,-20)),V((-20,0,20)),V((20,0,20)),V((20,0,-20))]; fs+=[(n,n+1,n+2),(n,n+2,n+3)]
        bvh=BVHTree.FromPolygons(vs,fs); dirs=[]
        for i in range(40):
            z=(i+.5)/40; a=i*2.399963; r=math.sqrt(1-z); dirs.append(V((r*math.cos(a),r*math.sin(a),math.sqrt(z))))
        memo={}
        def shade(p,n):
            if p.y<.02: p=V((p.x,.02,p.z))
            key=(round(p.x,2),round(p.y,2),round(p.z,2),round(n.x,1),round(n.y,1),round(n.z,1))
            if key in memo: return memo[key]
            q=V((0,0,1)).rotation_difference(n); o=p+n*.012; occ=0
            for d in dirs:
                h=bvh.ray_cast(o,q@d,1.3)
                if h[0] is not None: occ+=(1-h[3]/1.3)**.8
            memo[key]=1-.62*min(1,occ/len(dirs)*1.25); return memo[key]
        blob=bytearray(); views=[]; acc=[]; meshes=[]; info=[]; total=0
        def push(a,kind,target,comp,mm=False):
            while len(blob)%4: blob.append(0)
            views.append(dict(buffer=0,byteOffset=len(blob),byteLength=a.nbytes,target=target)); blob.extend(a.tobytes())
            d=dict(bufferView=len(views)-1,componentType=comp,count=len(a) if a.ndim>1 else a.size,type=kind)
            if mm: d['min']=a.min(0).tolist(); d['max']=a.max(0).tolist()
            if comp==5121: d['normalized']=True
            acc.append(d); return len(acc)-1
        for p in s.pieces:
            pts=[c[0] for t in p['tris'] for c in t[2]]; lo=[min(q[i] for q in pts) for i in range(3)]; hi=[max(q[i] for q in pts) for i in range(3)]
            org=V(((lo[0]+hi[0])/2,lo[1] if p['move']=='flamme' else (lo[1]+hi[1])/2,(lo[2]+hi[2])/2))
            if p['core']: org=V((0,0,0))
            if p['pivot']: org=V(p['pivot'])
            prims=[]; mats=sorted({t[0] for t in p['tris']})
            for mat in mats:
                idx={}; rows=[]; ind=[]
                for mt,tint,tri in p['tris']:
                    if mt!=mat: continue
                    for co,no,uv,tan,w in tri:
                        q=co-org
                        if mat=='feu': f=min(1,max(0,q.y/.75)); c=(1,.62*(1-f)+.10*f,.16*(1-f)+.01*f)
                        elif mat in('lueur','cristal'): c=(1,1,1)
                        else:
                            soft=mat in SOFT; a=shade(co,no); a=.55+.45*a if soft else a; dust=0 if soft else max(0,1-co.y/.55)*.35; up=0 if soft else max(0,no.y)**3*.16; d=min(.45,dust+up)
                            lin=[(x if x<0 else x**2.2) for x in (tint(co) if callable(tint) else tint)]; sand=(.80,.50,.27); c=[(l*(1-d)+sd*d*.9)*(a**1.25) for l,sd in zip(lin,sand)]
                        row=tuple(round(float(x),4) for x in (*q,*no,*uv,*tan,w,*c)); i=idx.get(row)
                        if i is None: i=idx[row]=len(rows); rows.append(row)
                        ind.append(i)
                a=np.array(rows,np.float32); total+=len(ind)//3
                prims.append(dict(attributes=dict(POSITION=push(a[:,0:3].copy(),'VEC3',34962,5126,True),NORMAL=push(a[:,3:6].copy(),'VEC3',34962,5126),TEXCOORD_0=push(a[:,6:8].copy(),'VEC2',34962,5126),TANGENT=push(a[:,8:12].copy(),'VEC4',34962,5126),COLOR_0=push((np.clip(np.concatenate([a[:,12:15],np.ones((len(a),1),np.float32)],1),0,1)*255+.5).astype(np.uint8),'VEC4',34962,5121)),indices=push(np.array(ind,np.uint16),'SCALAR',34963,5123) if len(rows)<65535 else push(np.array(ind,np.uint32),'SCALAR',34963,5125)))
            meshes.append(dict(primitives=prims)); info.append(dict(pos=[round(x,4) for x in org],core=p['core'],move=p['move'],mats=mats))
        while len(blob)%4: blob.append(0)
        js=json.dumps(dict(asset=dict(version='2.0'),buffers=[dict(byteLength=len(blob))],bufferViews=views,accessors=acc,meshes=meshes),separators=(',',':')).encode(); js+=b' '*(-len(js)%4)
        open(path,'wb').write(struct.pack('<III',0x46546C67,2,28+len(js)+len(blob))+struct.pack('<II',len(js),0x4E4F534A)+js+struct.pack('<II',len(blob),0x004E4942)+blob)
        print('#',path.split('/')[-1],'pieces',len(info),'triangles',total,'Mo',round(len(blob)/1e6,2)); return info
