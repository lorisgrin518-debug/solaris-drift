import sys, os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from decor import *
from decor import rock
mix=lambda a,b,t:tuple(x+(y-x)*min(1,max(0,t)) for x,y in zip(a,b))
up=lambda c=(0,0,0),k=.5:(lambda p:(V((0,1,0))+k*V((p.x-c[0],0,p.z-c[2]))))
def ribbon(bm,pts,w,side,fold=0):
    """Lame de feuille : suite de points, largeur a chaque point, pliee en gouttiere si fold > 0."""
    rows=[]; n=len(pts)
    for i,p in enumerate(pts):
        p=V(p); d=(V(pts[min(i+1,n-1)])-V(pts[max(i-1,0)])).normalized(); s=(V(side)-d*V(side).dot(d)).normalized(); q=w[i]
        if q<=0: rows.append([bm.verts.new(p)]); continue
        a=[p-s*q]+([p-s.cross(d)*q*fold] if fold else [])+[p+s*q]; rows.append([bm.verts.new(x) for x in a])
    for a,b in zip(rows,rows[1:]):
        if len(b)==1: [bm.faces.new((a[k],a[k+1],b[0])) for k in range(len(a)-1)]
        elif len(a)==1: [bm.faces.new((a[0],b[k+1],b[k])) for k in range(len(b)-1)]
        else: [bm.faces.new((a[k],a[k+1],b[k+1],b[k])) for k in range(len(a)-1)]
def horn(b,pts,rad,seg,rows,mat,tint,**k):
    """Tige courbe de section variable : rad(t,angle)."""
    pts=[V(p) for p in pts]; n=len(pts)-1
    def c(t):
        d=t*n; i=min(int(d),n-1); f=d-i; e=[pts[max(0,i-1)],pts[i],pts[i+1],pts[min(n,i+2)]]
        return .5*((2*e[1])+(e[2]-e[0])*f+(2*e[0]-5*e[1]+4*e[2]-e[3])*f*f+(3*e[1]-e[0]-3*e[2]+e[3])*f**3)
    def fn(u,v):
        d=(c(min(1,v+.02))-c(max(0,v-.02))).normalized(); x=V((0,0,1)); x=(x-d*x.dot(d)); x=(x if x.length>1e-3 else V((1,0,0))).normalized(); y=x.cross(d); a=-u*TAU; q=rad(v,a)+.001; return c(v)+x*math.cos(a)*q+y*math.sin(a)*q
    b.skin(fn,seg,rows,mat,tint,size=(rad(.3,0)*6,sum((q-p).length for p,q in zip(pts,pts[1:]))),**k)
LEAF=(.36,.58,.24); LIGHT=(.62,.78,.36); STRAW=(.86,.72,.42)
def palm(v):
    def f():
        b=Building(); b.piece(core=True); H,L=((4.5,.75),(3.7,-.5))[v]; top=V((L,H,.25*L))
        horn(b,[(0,-.4,0),(.05*L,.2,0),(L*.35,H*.45,.05*L),top],lambda t,a:(.30-.15*t+.16*max(0,.10-t)/.1)*(1+.13*((t*24)%1)+.04*math.cos(a*5+int(t*24)*2)),11,72,'bois',(.80,.62,.46),angle=30,jit=.03)
        def frond(a,e,l,c0,c1,droop):
            bm=bmesh.new(); d=V((math.cos(a),0,math.sin(a))); s=V((-math.sin(a),0,math.cos(a))); P=lambda t:top+d*(l*(t*math.cos(e)+.05))+V((0,1,0))*(l*(t*math.sin(e)-droop*t*t)+.05)
            ribbon(bm,[P(i/7) for i in range(8)],[.045*(1-i/8) for i in range(8)],s,.5)
            for i in range(17):
                t=.12+.88*i/16.5; q=P(t); g=(P(min(1,t+.03))-P(t-.03)).normalized(); w=l*.30*math.sin(min(1,t*1.15+.10)*math.pi*.93)**.7+.05
                for sg in(-1,1): o=(s*sg*.9+g*.75+V((0,R.uniform(-.40,-.12),0))).normalized(); m=q+o*w*.5+V((0,.015,0)); e2=q+o*w+V((0,-.16*w,0)); ribbon(bm,[q,m,e2],[.026,.034,0],g)
            b.add(bm,M.Identity(4),'feuille',lambda p:mix(c0,c1,(p-top).length/l),nor=lambda p:V((0,1.1,0))+.45*(p-top),jit=.10)
        for i in range(16): frond(i*2.4+R.uniform(-.2,.2),(1.15,.75,.35)[i%3]+R.uniform(-.1,.1),R.uniform(1.9,2.4),(.24,.42,.18),(.50,.70,.30),(.55,.75,.70)[i%3])
        for i in range(6): frond(i*1.05+.4,-.55,R.uniform(1.0,1.4),(.52,.38,.22),(.78,.60,.36),.45)
        for i in range(3):
            a=i*2.1+.6; c=top+V((math.cos(a)*.34,-.42,math.sin(a)*.34)); b.tube([top,top+V((math.cos(a)*.25,.02,math.sin(a)*.25)),c],.018,'bois',(.90,.70,.36),seg=5)
            for k in range(13): b.ball((.05,.065,.05),at(c.x+R.uniform(-.10,.10),c.y+R.uniform(-.20,.14),c.z+R.uniform(-.10,.10)),'feuille',(.78,.36,.14) if k%3 else (.92,.58,.20),sub=1)
        return b
    return f
def grass(v):
    def f():
        b=Building(); b.piece(core=True); dry=v>1; c0,c1=((.50,.38,.22),(.93,.80,.50)) if dry else ((.22,.36,.15),(.60,.76,.32)); bm=bmesh.new()
        for i in range(15 if v%2 else 12):
            a=i*2.4+R.uniform(-.3,.3); d=V((math.cos(a),0,math.sin(a))); s=V((-d.z,0,d.x)); p=d*R.uniform(.02,.16); h=R.uniform(.38,.66)*(1 if v%2 else 1.15); o=R.uniform(.12,.42); w=R.uniform(.016,.026)
            ribbon(bm,[p+d*(o*t**2)+V((0,h*(t-.28*t*t*(o/.42))*1.1,0)) for t in(0,.35,.7,1)],[w*.8,w,w*.7,0],s)
        b.add(bm,M.Identity(4),'feuille',lambda p:mix(c0,c1,p.y/.45),nor=up(k=1.0),jit=.03)
        if v==0:
            for k in range(4): a=k*1.7; p=V((math.cos(a)*.16,.42+.06*k,math.sin(a)*.16)); b.tube([(p.x*.4,0,p.z*.4),tuple(p)],.006,'feuille',(.36,.52,.24),seg=3,smooth=False); b.ball((.035,.028,.035),at(*p),'feuille',(.98,.84,.52),sub=1)
        return b
    return f
def gem(b,r,h,m,mat,c0,c1):
    """Prisme irregulier a pointe decentree."""
    bm=bmesh.new(); n=6; q=[(i/n*TAU+R.uniform(-.16,.16),R.uniform(.82,1.12)) for i in range(n)]; tip=bm.verts.new((R.uniform(-.25,.25)*r,h,R.uniform(-.25,.25)*r))
    rings=[[bm.verts.new((math.cos(a)*r*k*s,y*h+(R.uniform(-.05,.05)*h if y>.5 else 0),math.sin(a)*r*k*s)) for a,k in q] for s,y in((.70,0),(.92,.30),(1.0,.72),(.62,.88))]
    for A,B in zip(rings,rings[1:]): [bm.faces.new((A[i],B[i],B[(i+1)%n],A[(i+1)%n])) for i in range(n)]
    [bm.faces.new((rings[-1][i],tip,rings[-1][(i+1)%n])) for i in range(n)]
    o=m@V((0,0,0)); d=((m@V((0,1,0)))-o); b.add(bm,m,mat,lambda p:mix(c0,c1,(p-o).dot(d)/h),flat=True,jit=.06)
def crystal(v):
    def f():
        b=Building(); b.piece(core=True); L=(((.36,2.4,0,0),(.24,1.7,.40,.36),(.20,1.25,.36,.55),(.17,1.0,.42,.50),(.12,.7,.52,.75),(.10,.55,.5,.6)),((.30,1.8,.14,.16),(.29,2.1,.16,.14),(.20,1.3,.46,.52),(.15,.9,.5,.6),(.12,.65,.55,.8),(.10,.5,.6,.7)),((.40,1.7,0,.08),(.26,1.5,.42,.48),(.22,1.2,.46,.60),(.18,1.0,.44,.42),(.14,.8,.55,.85),(.11,.6,.58,.6)))[v]
        for i,(r,h,x,t) in enumerate(L): gem(b,r,h,ry(i*2.5+R.uniform(-.2,.2))@at(x,-.12,0)@rz(-t),'gemme',(.03,.30,.36),(.45,.98,.92))
        for k in range(7): a=k*.9; s=R.uniform(.14,.30); rock(b,(s*1.2,s*.7,s),at(math.cos(a)*.62,s*.1,math.sin(a)*.62),(.50,.45,.46),sub=2,cuts=5)
        return b
    return f
def gourd(v):
    def f():
        b=Building(); b.piece(core=True); O=(((.92,.52,.16),(.98,.74,.28)),((.86,.62,.22),(.60,.62,.24)),((.94,.42,.14),(.98,.66,.30)))[v]
        for i,(r,x,z) in enumerate(((.58,0,0),(.42,.86,.35),(.32,-.52,.64))):
            c=V((x,r*.72,z)); n=9; tilt=at(*c)@ry(i*2+v)@rz((.10,.55,-.4)[i])
            def P(u,w): a=-u*TAU; p=w*math.pi*.985+.015; g=abs(math.cos(a*n/2))**.7; q=math.sin(p)*r*(.86+.16*g); y=-math.cos(p)*r*.76; y-=.20*r*max(0,w-.82)/.18; return (math.cos(a)*q,y,math.sin(a)*q)
            b.skin(P,n*4,12,'feuille',lambda p,c=c,r=r:mix(O[0],O[1],.5+.5*math.cos(math.atan2(p.z-c.z,p.x-c.x)*n)*.6),m=tilt,angle=80,cap=True)
            t=tilt@V((0,r*.56,0)); u=(tilt.to_3x3()@V((0,1,0))); b.tube([t,t+u*.16*r/.5,t+u*.30*r/.5+V((.10,0,.04))],.035*r/.5,'bois',(.62,.66,.36),seg=6)
        b.tube([(.1,.9,.05),(.5,.30,.60),(.95,.05,.95),(.2,.05,1.15),(-.6,.05,1.05),(-1.0,.04,.4)],.022,'feuille',(.42,.56,.24),seg=5)
        for k,(x,z) in enumerate(((.45,.75),(.98,.98),(.25,1.18),(-.5,1.12),(-1.0,.45),(-.75,-.35),(.55,-.55),(.0,-.7))):
            bm=bmesh.new(); s=R.uniform(.20,.32); a0=R.random()*6; c=V((x,.16+R.uniform(0,.12),z)); o=bm.verts.new(c); q=[bm.verts.new(c+V((math.cos(a0+j/10*TAU)*s*(1 if j%2 else .72),.05-.10*(j%2)+.05*math.sin(j*2),math.sin(a0+j/10*TAU)*s*(1 if j%2 else .72)))) for j in range(10)]; [bm.faces.new((o,q[(j+1)%10],q[j])) for j in range(10)]
            b.add(bm,M.Identity(4),'feuille',lambda p,c=c,s=s:mix((.26,.44,.18),(.52,.70,.30),(p-c).length/s),nor=lambda p,c=c:V((0,1,0))+(p-c)*1.5); b.tube([(x*.9,0,z*.9),tuple(c)],.012,'feuille',(.42,.56,.24),seg=4,smooth=False)
        return b
    return f
def aloe(v):
    def f():
        b=Building(); b.piece(core=True); K=(1.0,.88,1.1)[v]
        for i in range(19):
            q=i/18; a=i*2.4+v; e=.38+1.05*q; l=(1.15-.35*q)*K; d=V((math.cos(a),0,math.sin(a))); w=.105*(1-.35*q)*K; N=5
            pts=[d*(l*t*math.cos(e+.35*t*(1-q*.5))+.04)+V((0,l*t*math.sin(e+.30*t)+.02,0)) for t in[k/N for k in range(N+1)]]; s=V((-d.z,0,d.x)); bm=bmesh.new(); W=[w*x for x in(.85,1,.86,.62,.34,0)]
            for th in(1,-.75): ribbon(bm,pts,W,s,.42*th)
            b.add(bm,M.Identity(4),'feuille',lambda p,l=l:mix(mix((.24,.50,.44),(.48,.80,.64),p.length/l*1.6),(.90,.46,.34),(p.length/l-.78)*4),jit=.08,nor=lambda p,th=th:V((0,.9,0))+V((p.x,0,p.z))*.9*(-1 if th>0 and p.y<.0 else 1))
            bm=bmesh.new()
            for k in range(1,N):
                for sg in(-1,1): c=pts[k]+s*sg*W[k]; g=(pts[k+1]-pts[k]).normalized(); bm.faces.new([bm.verts.new(x) for x in(c-g*.018,c+g*.018,c+s*sg*.045+g*.02)])
            b.add(bm,M.Identity(4),'feuille',(.96,.72,.52),nor=up(k=.8))
        if v!=1:
            b.tube([(0,.3,0),(.03,1.0,0),(.10,1.55,.02)],.02,'feuille',(.46,.56,.34),seg=6)
            for k in range(22): t=k/21; a=k*2.4; c=V((.055+.05*t,1.12+.50*t,.01)); b.beam(c,c+V((math.cos(a)*.10*(1.1-t),-.07*(1-t)+.02,math.sin(a)*.10*(1.1-t))),.016,'feuille',mix((.98,.62,.24),(.92,.30,.20),t),r2=.010,seg=5,bevel=0)
        return b
    return f
def lily(v):
    def f():
        b=Building(); b.piece(core=True)
        for n,(x,z,h,s) in enumerate((((0,0,1.35,1.0),(.30,.14,.95,.72)),((0,0,1.15,.95),(-.28,.10,.85,.66),(.12,-.28,.70,.55)),((0,0,1.5,1.1),))[v]):
            c=V((x*1.4+.06,h,z*1.4)); horn(b,[(x*.3,-.05,z*.3),(x*.8,h*.5,z*.8),c],lambda t,a:.034-.012*t,6,8,'feuille',(.38,.56,.30))
            for ring,(e,l,w,c0,c1) in enumerate(((.42,.52,.115,(.42,.20,.72),(.80,.62,1.0)),(.95,.42,.085,(.54,.28,.84),(.94,.80,1.0)))):
                for k in range(6 if ring==0 else 5):
                    a=k*TAU/(6 if ring==0 else 5)+ring*.5; d=V((math.cos(a),0,math.sin(a))); bm=bmesh.new(); L=l*s
                    ribbon(bm,[c+d*(L*t*math.cos(e-.9*t*(1-ring*.5))+.01)+V((0,L*(t*math.sin(e)+.25*t*(1-t)*2-.20*t*t*(1-ring)),0)) for t in(0,.25,.5,.75,1)],[w*s*q for q in(.35,.9,1,.62,0)],V((-d.z,0,d.x)),.35)
                    b.add(bm,M.Identity(4),'petale',lambda p,c=c,L=L:mix(c0,c1,(p-c).length/L),nor=lambda p,c=c:V((0,.6,0))+(p-c)*1.6,jit=.05)
            for k in range(6): a=k*1.05; e=c+V((math.cos(a)*.08,.24,math.sin(a)*.08))*s; b.beam(c,e,.007,'petale',(.95,.85,1),seg=4,bevel=0); b.ball((.022,.03,.022),at(*e),'lueur',(1,1,1),sub=1)
        for k in range(9):
            a=k*2.4; d=V((math.cos(a),0,math.sin(a))); l=R.uniform(.45,.75); bm=bmesh.new(); ribbon(bm,[d*(l*t*.8)+V((0,l*(1.25*t-1.0*t*t)+.01,0)) for t in(0,.3,.6,.85,1)],[.03,.07,.065,.035,0],V((-d.z,0,d.x)),.4); b.add(bm,M.Identity(4),'feuille',lambda p:mix((.20,.36,.22),(.46,.66,.36),p.y/.4),nor=up(k=.8))
        return b
    return f
def ember(v):
    def f():
        b=Building(); b.piece(core=True); C=(((0,.52,0,.62),(.58,.36,.22,.42)),((0,.62,0,.55),(-.45,.40,.30,.44),(.30,.32,-.42,.36)),((0,.46,0,.68),(-.62,.34,-.10,.40)))[v]
        for x,y,z,r in C:
            c=V((x,y,z)); b.ball((r*.72,r*.60,r*.72),at(*c),'feuille',(.15,.27,.13),sub=2,wob=.3)
            for k in range(4): a=k*1.6; b.beam((x*.3,-.05,z*.3),(x+math.cos(a)*r*.5,y,z+math.sin(a)*r*.5),.028,'bois',DARK,r2=.014,seg=5,bevel=0)
            n=int(150*r/.62); g=[bmesh.new() for _ in range(3)]
            for k in range(n):
                y0=1-1.55*(k+.5)/n; q=math.sqrt(1-y0*y0); a=k*2.39996; o=V((q*math.cos(a),y0*.84,q*math.sin(a))); p=c+o*r*R.uniform(.72,1.02); t=(o.cross(V((0,1,0)))+V((R.uniform(-1,1),R.uniform(-1,1),R.uniform(-1,1)))*.8).normalized(); d=(o*.75+t*.6+V((0,.25,0))).normalized(); l=R.uniform(.13,.20); ribbon(g[k%3],[p,p+d*l*.5,p+d*l+V((0,-.03,0))],[.018,.055,0],o.cross(d),.35)
            for bm,(c0,c1) in zip(g,(((.20,.36,.16),(.40,.60,.26)),((.24,.42,.18),(.52,.70,.30)),((.34,.36,.16),(.70,.58,.26)))): b.add(bm,M.Identity(4),'feuille',lambda p,c=c,r=r,c0=c0,c1=c1:mix(c0,c1,((p-c).length/r-.6)*2+.5*(p.y-c.y)/r),nor=lambda p,c=c:(p-c)+V((0,.25,0)))
            for k in range(int(16*r/.62)):
                y0=.95-1.2*(k+.5)/(16*r/.62); q=math.sqrt(max(0,1-y0*y0)); a=k*2.4+1; o=c+V((q*math.cos(a),y0*.84,q*math.sin(a)))*r*1.02
                for j in range(3): e=o+V((R.uniform(-.045,.045),R.uniform(-.05,.03),R.uniform(-.045,.045))); b.ball((.042,.042,.042),at(*e),'braise',(1.0,.42,.10) if j else (.95,.24,.08),sub=2 if j==0 else 1)
        return b
    return f
def nest():
    b=Building(); b.piece(core=True); o=V((7,3,11)); bm=bmesh.new(); bmesh.ops.create_icosphere(bm,subdivisions=5,radius=1)
    for w in bm.verts:
        p=w.co; a=math.atan2(p.z,p.x); ridge=abs(math.sin(a*4.5+2.2*mn.noise(p*1.6+o)+p.y*2.5)); q=p*(1+.16*mn.noise(p*1.5+o)+.13*(1-ridge)**2.0+.04*mn.noise(p*7+o)); foot=1+.25*max(0,.35-p.y)**1.0; w.co=V((q.x*2.75*foot,q.y*1.75,q.z*2.75*foot))
    b.add(bm,at(0,-.05,0),'pierre',lambda p:mix((.30,.16,.24),(.58,.30,.42),p.y/1.7),angle=60,jit=0)
    # bouches ourlees, avec des oeufs qui luisent au fond
    for k,(a,e,r) in enumerate(((.5,.55,.55),(1.9,.35,.42),(3.0,.75,.50),(4.2,.40,.56),(5.4,.70,.40))):
        n=V((math.cos(a)*math.cos(e),math.sin(e),math.sin(a)*math.cos(e))); c=V((n.x*2.80,n.y*1.78+.02,n.z*2.80)); m=at(*c)@V((0,1,0)).rotation_difference(V((n.x,n.y*1.3,n.z)).normalized()).to_matrix().to_4x4()
        ring(b,r,.15,m,'pierre',(.62,.32,.44),n=22,k=8); b.ball((r*.96,.12,r*.96),m@at(0,-.02,0),'pierre',(.10,.04,.08),sub=2)
        for j in range(4): q=j*1.7; b.ball((r*.26,r*.34,r*.26),m@at(math.cos(q)*r*.45,.12,math.sin(q)*r*.45),'nid',lambda p,c=c:mix((.72,.16,.40),(1.0,.55,.62),(p.y-c.y)*2+.5),sub=2)
    # griffes de cristal
    for k in range(13):
        a=k*TAU/13*1.0+R.uniform(-.15,.15); q=(2.75,1.9,2.4)[k%3]; h=(1.9,3.1,2.4)[k%3]*R.uniform(.85,1.15); y=1.75*math.sqrt(max(0,1-(min(q,2.7)/2.95)**2))-.35; d=V((math.cos(a),0,math.sin(a))); p=d*q+V((0,y,0)); H=h
        horn(b,[p,p+d*h*.32+V((0,h*.36,0)),p+d*h*.42+V((0,h*.74,0)),p+d*h*.26+V((0,h,0))],lambda t,a,s=h*.115:s*(1-t)**.75*(1+.10*(math.cos(a*3)>0)),7,9,'nid',lambda c,p=p,H=H:mix((.22,.05,.16),(.98,.36,.60),(c.y-p.y)/H*1.15-.05),angle=30)
    for k in range(16): a=R.random()*TAU; q=R.uniform(2.9,3.6); s=R.uniform(.20,.40); gem(b,s*.35,s*3.2,at(math.cos(a)*q,-.45,math.sin(a)*q)@ry(-a)@rz(-R.uniform(.1,.7)),'nid',(.30,.07,.20),(.98,.42,.62))
    for k in range(7): a=k*.9+.3; horn(b,[(math.cos(a)*2.4,.42,math.sin(a)*2.4),(math.cos(a+.15)*3.1,.12,math.sin(a+.15)*3.1),(math.cos(a-.05)*3.7,-.12,math.sin(a-.05)*3.7),(math.cos(a+.10)*4.3,-.75,math.sin(a+.10)*4.3)],lambda t,q:.20*(1-t*.75),7,10,'pierre',(.42,.22,.32))
    return b
def monolith():
    b=Building(); b.piece(core=True); T=(.40,.36,.40); H=9.2; tw=lambda h:.30*h/H; ap=lambda h:1.06-.30*h/H
    def P(u,w):
        i=round(u*8); j=(-i)%8; h=w*H; a=(j//2)*math.pi/2+(.64 if j%2 else -.64)+tw(h); r=ap(h)/math.cos(.64)*(1+.035*mn.noise(V((j*3.1,h*1.3,2)))); y=h-.4
        if w>.96: y+=.55*math.cos(a-.6)
        return V((r*math.cos(a),y,r*math.sin(a)))
    b.skin(P,8,30,'pierre',T,size=(7,H),angle=25,jit=0)
    F=lambda k,h,y=0:at(0,h-.4,0)@ry(-(k*math.pi/2+tw(h)))@at(ap(h),0,0)@rz(.033)
    for k in range(4):
        # rainure lumineuse, encadree, et signes graves
        for i in range(22):
            h=1.1+i*.33
            if i%7==5: ring(b,.21,.035,F(k,h)@rz(math.pi/2),'cristal',(1,1,1),n=18,k=5); b.box((.05,.13,.13),F(k,h),'cristal',(1,1,1),bevel=0); continue
            if i%7 in(4,6): continue
            b.box((.05,.34,.05),F(k,h),'cristal',(1,1,1),bevel=0)
            if (i*5+k*3)%4<2: sg=1 if (i+k)%2 else -1; w=.16+.10*((i*3+k)%3); b.box((.05,.045,w),F(k,h)@at(0,.03,sg*(w/2+.06)),'cristal',(1,1,1),bevel=0); b.box((.05,.17,.045),F(k,h)@at(0,-.04,sg*(w+.05)),'cristal',(1,1,1),bevel=0)
        for sg in(-1,1): b.box((.10,7.2,.09),F(k,4.7)@at(-.01,0,sg*.52),'pierre',(.52,.46,.48),bevel=.02,cut=1.2)
    for i in range(10): a=i/10*TAU; b.box((.95,.42,.98),ry(-a)@at(1.75,.02+.07*(i%3),0)@rx(R.uniform(-.06,.06))@rz(R.uniform(-.10,.04)),'pierre',(.56,.48,.46),bevel=.05,wob=.05)
    for i in range(9): a=i*.72+.2; s=R.uniform(.16,.42); rock(b,(s*1.2,s*.8,s),at(math.cos(a)*R.uniform(2.5,3.3),s*.1,math.sin(a)*R.uniform(2.5,3.3))@ry(a),(.48,.42,.44),sub=2)
    return b
def halo():
    """Anneau brise qui tourne autour du monolithe, centre sur l'origine."""
    b=Building(); b.piece(core=True)
    for k in range(3):
        a0=k*TAU/3; pt=lambda t,r,y=0:(math.cos(a0+t*1.72)*r,y,math.sin(a0+t*1.72)*r)
        b.sheet(lambda u,v:V(pt(u,1.72+.10*math.sin(v*math.pi),(v-.5)*.42)),14,4,'pierre',(.50,.45,.47),thick=.16,size=(3,.5)); b.tube([pt(t/10*.92+.04,1.93) for t in range(11)],.045,'cristal',(1,1,1),seg=6)
        for t in(0,1): b.box((.34,.56,.20),at(*pt(t,1.76))@ry(-(a0+t*1.72)),'pierre',(.62,.55,.54),bevel=.03)
    return b
def sprout():
    """Jeune cactus des champs, leger car il y en a douze par parcelle."""
    b=Building(); b.piece(core=True); ribbed(b,[(0,-.05,0),(.01,.35,0),(0,.62,0),(0,.84,0)],.15,7,7); ribbed(b,[(.06,.34,0),(.20,.36,0),(.26,.48,0),(.26,.66,0)],.075,5,6,spines=False); flower(b,(0,.84,0),.08); return b
def meadow():
    """Plaque d'herbe basse et large, pour couvrir le sol du Reveil."""
    b=Building(); b.piece(core=True); bm=bmesh.new()
    for i in range(34):
        a=i*2.39996; q=.62*math.sqrt((i+.5)/34); p=V((math.cos(a)*q,0,math.sin(a)*q)); t=a+R.uniform(-1.2,1.2); d=V((math.cos(t),0,math.sin(t))); h=R.uniform(.16,.34)*(1.25-q); o=R.uniform(.05,.16); w=R.uniform(.018,.028); ribbon(bm,[p,p+d*o*.4+V((0,h*.65,0)),p+d*o+V((0,h,0))],[w,w*.8,0],V((-d.z,0,d.x)))
    b.add(bm,M.Identity(4),'feuille',lambda p:mix((.20,.36,.13),(.58,.76,.30),p.y/.26),nor=up(k=.5),jit=.03); return b
def flowers(v):
    def f():
        b=meadow(); c0,c1,n=(((.62,.36,.86),(.94,.84,1.0),6),((.98,.66,.18),(1.0,.90,.46),7))[v]
        for i in range(8):
            a=i*2.4+.5; q=.10+.42*(i/8)**.6; h=R.uniform(.30,.50); c=V((math.cos(a)*q,h,math.sin(a)*q)); b.tube([(c.x*.8,0,c.z*.8),tuple(c)],.007,'feuille',(.36,.54,.24),seg=3,smooth=False); s=R.uniform(.055,.080); bm=bmesh.new(); t=R.random()*6
            for k in range(n): e=t+k*TAU/n; d=V((math.cos(e),0,math.sin(e))); ribbon(bm,[c,c+d*s*.6+V((0,s*.25,0)),c+d*s*1.15+V((0,s*.18,0))],[s*.12,s*.36,0],V((-d.z,0,d.x)))
            b.add(bm,M.Identity(4),'feuille',lambda p,c=c,s=s:mix(c0,c1,(p-c).length/s),nor=lambda p:V((0,1,0)),jit=.06); b.ball((s*.24,s*.20,s*.24),at(c.x,c.y+s*.10,c.z),'feuille',(1.0,.84,.30) if v==0 else (.62,.34,.14),sub=1)
        return b
    return f
def shrub():
    """Buisson sans baies, pour ne pas le confondre avec le buisson-braise qui se recolte."""
    b=Building(); b.piece(core=True)
    for x,y,z,r in((0,.38,0,.44),(.42,.26,.16,.30),(-.30,.24,.30,.28)):
        c=V((x,y,z)); b.ball((r*.78,r*.66,r*.78),at(*c),'feuille',(.16,.30,.16),sub=2,wob=.25); g=[bmesh.new(),bmesh.new()]; n=int(120*r/.44)
        for k in range(n):
            y0=1-1.5*(k+.5)/n; q=math.sqrt(1-y0*y0); a=k*2.39996; o=V((q*math.cos(a),y0*.84,q*math.sin(a))); p=c+o*r*R.uniform(.72,1.0); d=(o*.9+V((R.uniform(-.5,.5),.35,R.uniform(-.5,.5)))).normalized(); l=R.uniform(.12,.18); t=o.cross(d); t=t if t.length>.05 else V((1,0,0)); ribbon(g[k%2],[p,p+d*l*.5,p+d*l],[.014,.034,0],t)
        for bm,(c0,c1) in zip(g,(((.20,.38,.20),(.44,.66,.36)),((.26,.44,.20),(.62,.78,.42)))): b.add(bm,M.Identity(4),'feuille',lambda p,c=c,r=r,c0=c0,c1=c1:mix(c0,c1,((p-c).length/r-.6)*2+.5*(p.y-c.y)/r),nor=lambda p,c=c:(p-c)+V((0,.25,0)))
    return b
VIE=dict(Prairie1=meadow,Fleurs1=flowers(0),Fleurs2=flowers(1),Buisson1=shrub,Palmier1=palm(0),Palmier2=palm(1),Herbe1=grass(0),Herbe2=grass(1),Herbe3=grass(2),Herbe4=grass(3),Nid=nest,Monolithe=monolith,Anneau=halo,Pousse=sprout,
    **{f'{n}{i+1}':g(i) for n,g in(('Cristal',crystal),('Courge',gourd),('Aloes',aloe),('Lys',lily),('Braise',ember)) for i in range(3)})
if __name__=='__main__': fabrique(VIE)
