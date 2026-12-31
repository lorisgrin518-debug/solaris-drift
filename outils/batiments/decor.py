import sys, os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from modeles import *
CACTUS=(.42,.60,.34); FLESH=(.52,.68,.40)
STRATES=((.80,.44,.27),(.94,.62,.40),(.72,.37,.24),(.98,.74,.52),(.84,.49,.30),(.62,.32,.23),(.92,.60,.38),(1.0,.80,.58))
def rock(b,r,m,tint,cuts=7,wob=.42,sub=4,**k):
    """Bloc de pierre : boule bruitee puis taillee par des plans, comme une roche fendue."""
    bm=bmesh.new(); bmesh.ops.create_icosphere(bm,subdivisions=sub,radius=1); o=V((R.uniform(0,90),R.uniform(0,90),0))
    pl=[]
    for _ in range(cuts): n=V((R.uniform(-1,1),R.uniform(-.5,1),R.uniform(-1,1))).normalized(); pl.append((n,R.uniform(.62,.86)))
    for v in bm.verts:
        p=v.co*(1+wob*mn.noise(v.co*1.1+o))
        for n,d in pl:
            e=p.dot(n)-d
            if e>0: p-=n*e*.92
        p*=1+.05*mn.noise(p*4.5+o)+.025*mn.noise(p*11+o)
        v.co=V((p.x*r[0],p.y*r[1],p.z*r[2]))
    b.add(bm,m,'pierre',tint,angle=34,**k)
def rocks(v):
    def f():
        b=Building(); b.piece(core=True); t=((.54,.47,.44),(.66,.52,.42),(.48,.43,.43))[v]
        a,c,d=(((1.05,.85,.90),(.55,.42,.50),(.34,.28,.32)),((.80,1.25,.75),(.62,.55,.55),(.40,.30,.36)),((1.25,.62,.85),(.70,.62,.60),(.30,.24,.28)))[v]
        rock(b,a,at(0,a[1]*.32,0)@rz(R.uniform(-.2,.2)),t); rock(b,c,at(.98,c[1]*.18,.35)@ry(1),t,sub=3); rock(b,d,at(-.72,d[1]*.15,.72)@ry(2),t,sub=3)
        for k in range(5): a=R.random()*TAU; q=R.uniform(1.1,1.5); s=R.uniform(.07,.14); rock(b,(s*1.3,s,s),at(math.cos(a)*q,s*.3,math.sin(a)*q),t,cuts=4,sub=1)
        return b
    return f
def pebbles(v):
    def f():
        b=Building(); b.piece(core=True); t=((.62,.52,.46),(.92,.68,.48))[v]
        rock(b,(.26,.16,.21),at(0,.06,0),t,sub=2,cuts=5); rock(b,(.13,.09,.11),at(.30,.03,.10),t,sub=1,cuts=4); rock(b,(.09,.06,.08),at(-.22,.02,.20),t,sub=1,cuts=4)
        return b
    return f
def ribbed(b,pts,r,ribs=9,rows=14,tint=CACTUS,spines=True):
    """Bras de cactus cotele qui suit une courbe et se ferme en dome."""
    pts=[V(p) for p in pts]; L=[0]
    for p,q in zip(pts,pts[1:]): L.append(L[-1]+(q-p).length)
    def spine(t):
        d=t*L[-1]; i=max(k for k in range(len(L)) if L[k]<=d+1e-9); i=min(i,len(pts)-2); f=(d-L[i])/(L[i+1]-L[i]); e=[pts[max(0,i-1)],pts[i],pts[i+1],pts[min(len(pts)-1,i+2)]]
        return .5*((2*e[1])+(e[2]-e[0])*f+(2*e[0]-5*e[1]+4*e[2]-e[3])*f*f+(3*e[1]-e[0]-3*e[2]+e[3])*f**3)
    phase=R.random()*TAU
    def frame(t):
        c=spine(t); d=(spine(min(1,t+.02))-spine(max(0,t-.02))).normalized(); x=V((0,0,1)); x=(x-d*x.dot(d)).normalized(); return c,x,x.cross(d)
    rad=lambda t:r*(.86+.18*math.sin(min(1,t*1.4)*math.pi*.5))*(math.sqrt(max(0,1-((t-.86)/.14)**2)) if t>.86 else 1)+.002
    def fn(u,v):
        t=1-(1-v)**1.25; c,x,y=frame(t); a=-u*TAU; q=rad(t)*(1+.13*abs(math.cos(a*ribs/2+phase))**.8-.06); return c+x*math.cos(a)*q+y*math.sin(a)*q
    b.skin(fn,ribs*4,rows,'toile',tint,size=(r*6,L[-1]),angle=75,jit=.05)
    if spines:
        bm=bmesh.new()
        for i in range(ribs):
            for j in range(int(L[-1]/.15)):
                t=min(.97,(j+.6)*.15/L[-1]); c,x,y=frame(t); a=(i*TAU-2*phase)/ribs; n=x*math.cos(a)+y*math.sin(a); p=c+n*rad(t)*1.06
                for k in range(2): e=(n+V((R.uniform(-.7,.7),R.uniform(-.3,.7),R.uniform(-.7,.7)))).normalized(); s=n.cross(e).normalized()*.006; bm.faces.new([bm.verts.new(q) for q in(p-s,p+s,p+e*.085)]); 
        b.add(bm,M.Identity(4),'bois',(1.1,1.0,.80),flat=True)
def flower(b,p,s=.11,tint=(.95,.30,.34)):
    p=V(p)
    for k in range(7): a=k*TAU/7; b.sheet(lambda u,v:p+V((math.cos(a)*s*v-math.sin(a)*(u-.5)*s*.75*math.sin(min(1,v+.12)*math.pi*.9),s*.75*math.sqrt(v),math.sin(a)*s*v+math.cos(a)*(u-.5)*s*.75*math.sin(min(1,v+.12)*math.pi*.9))),2,3,'toile',tint,thick=.004)
    b.ball((s*.28,s*.30,s*.28),at(*(p+V((0,s*.25,0)))),'toile',(1.0,.78,.25),sub=1)
def cactus(v):
    def f():
        b=Building(); b.piece(core=True)
        if v==0:
            ribbed(b,[(0,-.2,0),(.02,.7,0),(0,1.5,.02),(.02,2.1,0)],.27); ribbed(b,[(.10,.85,0),(.48,.88,.02),(.62,1.15,.02),(.62,1.62,0)],.15,7,14); ribbed(b,[(-.10,1.15,0),(-.42,1.18,0),(-.54,1.42,0),(-.54,1.88,0)],.13,7,14)
            flower(b,(.02,2.10,0)); flower(b,(.62,1.62,0),.08)
        elif v==1:
            for x,z,h,r in((0,0,1.55,.20),(.34,.12,1.15,.17),(-.30,.16,1.32,.17),(.06,-.32,.95,.16),(.10,.38,.70,.15)): ribbed(b,[(x*.6,-.2,z*.6),(x,.35,z),(x*1.15,h*.7,z*1.15),(x*1.2,h,z*1.2)],r,8,12)
            flower(b,(0,1.55,0),.09,(1.0,.72,.25)); flower(b,(-.36,1.32,.19),.08,(1.0,.72,.25))
        else:
            # figuier : raquettes empilees
            def pad(x,y,z,s,yaw,tilt,sub=0):
                m=at(x,y,z)@ry(yaw)@rz(tilt); b.ball((s*.72,s,s*.17),m@at(0,s*.92,0),'toile',FLESH,sub=3,wob=.05,uv='box',angle=80)
                bm=bmesh.new()
                for _ in range(26):
                    a=R.random()*TAU; q=math.sqrt(R.random())*.85; g=1 if R.random()>.5 else -1; p=V((math.cos(a)*q*s*.72,s*.92+math.sin(a)*q*s,g*s*.17*math.sqrt(max(0,1-q*q)))); e=V((R.uniform(-.5,.5),R.uniform(-.2,.6),g)).normalized(); w=V((.006,0,0)); bm.faces.new([bm.verts.new(t) for t in(p-w,p+w,p+e*.07)])
                b.add(bm,m,'bois',(1.1,1.0,.80),flat=True); return m
            m=pad(0,-.10,0,.46,.2,0); 
            for x,t,s in((-.20,.55,.38),(.22,-.5,.40),(.0,.06,.36)): p=m@V((x,.80-abs(x)*.5,0)); n=pad(p.x,p.y,p.z,s,.2+R.uniform(-.7,.7),t); q=n@V((0,s*1.80,0)); w=pad(q.x,q.y,q.z,s*.72,.2+R.uniform(-.9,.9),t*.4+R.uniform(-.3,.3)); [b.ball((.045,.07,.045),at(*(w@V((dx,s*.72*1.86-abs(dx)*.4,0)))),'toile',(.86,.22,.36),sub=2) for dx in(-.09,.05)]
        return b
    return f
def bent(b,w,h,m,tint,amp=.10,rivet=True,mat='tole'):
    p=R.random()*6; f=lambda x,z:amp*(math.sin(x*2.1+p)+.6*math.sin(z*3.1+p*2))+.02*math.sin(x*13+z*9)
    b.sheet(lambda u,v:((u-.5)*w*(1+.05*math.sin(v*9+p)),f((u-.5)*w,(v-.5)*h),(v-.5)*h*(1+.07*math.sin(u*11+p))),12,10,mat,tint,thick=.035,size=(w,h),m=m)
    if rivet: b.rivets([m@V(((u-.5)*w,f((u-.5)*w,(v-.5)*h)+.02,(v-.5)*h)) for v in(.07,.93) for u in(.1,.3,.5,.7,.9)],.016,'acier',STEEL)
def scrap(v):
    def f():
        b=Building(); b.piece(core=True); T=((HULL,ORANGE),(TEAL,HULL),(ORANGE,RUST))[v]
        bent(b,1.5,1.05,at(0,.16,0)@ry(.3)@rx(.16),T[0]); bent(b,.95,1.2,at(.34,.36,.12)@ry(1.2)@rz(.30),T[1],.07)
        if v==0:
            gear(b,.26,at(-.62,.16,-.42)@rx(.35),RUST); b.cyl(.12,1.35,at(-.30,.34,.28)@ry(.6)@rz(1.25),'acier',STEEL,seg=18,cuts=3); ring(b,.125,.02,at(-.55,.27,.45)@ry(.6)@rz(1.25),'acier',GUN,n=18,k=6)
            b.tube([(.6,.1,-.5),(.4,.45,-.45),(.1,.35,-.6),(-.1,.55,-.35),(-.35,.2,-.5)],.025,'tole',RED,seg=7)
        elif v==1:
            m=at(-.35,.34,.10)@ry(.4)@rz(.12); b.cyl(.30,.80,m@rz(math.pi/2),'tole',ORANGE,seg=24,bevel=.06,cuts=2); [ring(b,.31,.02,m@at(x,0,0)@rz(math.pi/2),'acier',GUN,n=24,k=6) for x in(-.25,.25)]; b.cyl(.06,.12,m@at(0,.34,0),'acier',STEEL,seg=12)
            for k in range(4): b.beam((.1+k*.18,.05,-.75),(.25+k*.16,.42+.1*(k%2),.62),.028,'acier',RUST,seg=8)
            b.tube([(-.7,.05,-.5),(-.5,.4,-.4),(-.1,.3,-.62),(.3,.12,-.8)],.022,'tole',GUN,seg=7)
        else:
            m=at(-.30,.22,.20)@ry(-.5)@rx(.12); b.box((.78,.42,.52),m,'tole',HULL,bevel=.04); b.box((.60,.26,.03),m@at(0,.02,.26),'acier',GUN); [b.box((.10,.10,.02),m@at(-.2+k*.14,.04,.275),'lueur' if k==1 else 'acier',STEEL,bevel=0) for k in range(4)]
            for k in range(3): b.tube([m@V((.1*k-.1,.2,0)),m@V((.12*k-.1,.42,.1)),m@V((.3*k-.2,.38,.35)),m@V((.36*k-.3,.05,.55))],.016,'tole',(RED,TEAL,OCHRE)[k],seg=6)
            gear(b,.16,at(.55,.52,-.30)@rx(-.4),STEEL); b.beam((-.9,.05,-.4),(.5,.50,-.55),.045,'acier',RUST,seg=8)
        for k in range(6): a=R.random()*TAU; q=R.uniform(.6,1.05); b.box((R.uniform(.08,.2),.025,R.uniform(.06,.14)),at(math.cos(a)*q,.04,math.sin(a)*q)@ry(a*3)@rx(R.uniform(-.4,.4)),'tole',(T[0],T[1],GUN)[k%3])
        return b
    return f
def mesa(v):
    """Butte de R=8 sur H=9, mise a l'echelle par la carte."""
    def f():
        b=Building(); b.piece(core=True); o=V((v*31.7+4,v*12.1,3)); H=9.
        prof=(((0,1.10),(.10,1.0),(.36,.93),(.40,.99),(.52,.84),(.56,.72),(.80,.66),(.84,.71),(.97,.64),(1.,.56)),((0,1.12),(.08,1.0),(.52,.90),(.56,.96),(.66,.92),(.70,.60),(.92,.54),(.95,.59),(1.,.50)))[v]
        def r(h):
            for (a,p),(c,q) in zip(prof,prof[1:]):
                if h<=c: t=(h-a)/(c-a); return p+(q-p)*t
            return prof[-1][1]
        def pt(u,h):
            a=-u*TAU; c,s=math.cos(a),math.sin(a); n=mn.noise(V((c*1.3,h*.5,s*1.3))+o)*.24+abs(mn.noise(V((c*4.2,h*.8,s*4.2))+o))*-.16+mn.noise(V((c*9,h*7,s*9))+o)*.045
            q=8*r(h)*(1+n); return V((q*c,h*H+.18*mn.noise(V((c*3,h*2,s*3))+o)*(h>.02),q*s))
        lv=[0]; 
        while lv[-1]<1: lv.append(min(1,lv[-1]+R.uniform(.055,.13)))
        if lv[-1]-lv[-2]<.03: lv.pop(-2)
        for i,(h0,h1) in enumerate(zip(lv,lv[1:])):
            last=i==len(lv)-2; b.skin(lambda u,w:pt(u,h0+(h1-h0)*w)*1.0,72,max(2,round((h1-h0)*26)),'pierre',STRATES[(i+v*3)%8],size=(48*.55,(h1-h0)*H*.55),cap=last,angle=42,jit=0)
        for k in range(16): a=R.random()*TAU; s=R.uniform(.35,1.1); q=8*R.uniform(1.0,1.22); rock(b,(s*1.2,s*.85,s),at(math.cos(a)*q,.8+s*.15,math.sin(a)*q)@ry(a*5),STRATES[k%3],sub=2 if s<.7 else 3)
        return b
    return f
def wreck():
    """Troncon de vaisseau eventre, a demi enfoui ; axe le long de X, nez a +X."""
    b=Building(); A=rz(-.09)@at(0,1.15,0); L0,L1=-4.6,4.4; o=V((9,2,5))
    prof=((-4.6,1.72),(-3.6,1.95),(1.2,2.0),(2.6,1.72),(3.7,1.15),(4.4,.62))
    def rad(x):
        for (a,p),(c,q) in zip(prof,prof[1:]):
            if x<=c: t=(x-a)/(c-a); t=t*t*(3-2*t); return p+(q-p)*t
        return prof[-1][1]
    P=lambda x,a,k=1.:V((x,math.cos(a)*rad(x)*k,math.sin(a)*rad(x)*k))
    b.piece(core=True)
    # panneaux de coque : une grille, dont une partie est arrachee sur le flanc
    xs=[-4.6,-3.55,-2.5,-1.45,-.4,.65,1.7,2.7,3.6,4.4]; n=12
    for i,(x0,x1) in enumerate(zip(xs,xs[1:])):
        for k in range(n):
            a0,a1=k/n*TAU,(k+1)/n*TAU; mid=(a0+a1)/2
            if math.cos(mid)<-.75: continue
            hole=(i in(2,3,4) and k in(1,2)) or (i==3 and k==0) or (i==5 and k==2) or (i==0 and k in(0,1,10,2)) or (i==1 and k==10)
            if hole: continue
            t=ORANGE if (i==6 or (k in(2,9) and i in(1,5))) else ((.74,.74,.72) if (i*5+k*3)%7==0 else HULL)
            d=.05*(((i*7+k*5)%9)==0); w=.05*R.random()
            b.sheet(lambda u,v:A@(P(x0+.02+(x1-x0-.04)*u,a0+(a1-a0)*(.02+.96*v),1+d*u-w*math.sin(u*math.pi)*math.sin(v*math.pi)*.8)),4,4,'tole',t,thick=.05,size=(x1-x0,1.0),jit=.05)
    # couples et lisses visibles par la dechirure
    for x in xs[:-1]: b.sheet(lambda u,v:A@P(x+(v-.5)*.12,-u*TAU,.955),40,1,'acier',GUN,thick=.09,size=(12,.12),wrap=True)
    for k in range(12): b.tube([A@P(x,k/12*TAU,.93) for x in(-4.6,-3,-1,1,2.6)],.035,'acier',GUN,seg=6,smooth=False)
    b.piece(); f=[(x,z) for x in(-3.9,-2.6,-1.3,0,1.3) for z in(-.6,.6)]
    for x,z in f: b.box((1.25,.05,1.15),A@at(x,-.55,z),'acier',STEEL)
    for x in(-2.2,-.9): b.box((.55,.12,.55),A@at(x,-.18,.25),'toile',RED,bevel=.03); b.box((.12,.75,.55),A@at(x-.26,.20,.25)@rz(.15),'toile',RED,bevel=.03)
    b.box((.5,1.3,.5),A@at(.2,.1,-1.1),'tole',TEAL,bevel=.03); [b.box((.30,.06,.02),A@at(.2,.1+k*.2,-.84),'lueur' if k==1 else 'acier',STEEL,bevel=0) for k in range(4)]
    for k in range(5): b.tube([A@V((-1.8+k*.35,1.75,.5)),A@V((-1.75+k*.33,1.2-.1*k,.9)),A@V((-1.9+k*.4,.75+.12*(k%3),1.25))],.02,'tole',(RED,GUN,TEAL,GUN,OCHRE)[k],seg=6)
    # hublots et cockpit
    b.piece()
    for i,x in enumerate((-3.0,1.2,2.1)):
        for s in(-1,1):
            if s>0 and i==0: continue
            a=s*1.18; c=A@P(x,a,1.02); nn=(A.to_3x3()@V((0,math.cos(a),math.sin(a)))).normalized(); m=at(*c)@V((0,1,0)).rotation_difference(nn).to_matrix().to_4x4(); ring(b,.26,.05,m,'acier',STEEL,n=24,k=6); b.cyl(.24,.04,m,'cristal' if i==1 else 'acier',(1,1,1) if i==1 else GUN,seg=20,bevel=0)
    for k,a in enumerate((-.62,0,.62)): b.sheet(lambda u,v:A@P(2.85+.72*u,a-.27+.54*v,1.03),5,5,'cristal' if k!=1 else 'acier',(1,1,1) if k!=1 else GUN,thick=.03)
    b.sheet(lambda u,v:A@(V((4.4+.45*math.sin(v*math.pi/2),0,0))+V((0,math.cos(-u*TAU),math.sin(-u*TAU)))*(.64*math.cos(v*math.pi/2)+.004)),24,6,'tole',GUN,thick=.02,wrap=True)
    # aile brisee cote camera, l'autre plantee dans le sable
    b.piece()
    def wing(m,sp,t0):
        b.sheet(lambda u,v:m@V(((v-.5)*(2.3-1.0*u)-.5*u,.17*(1-u*.6)*math.sin(v*math.pi)+.05*math.sin(u*9)*u,u*sp)),12,8,'tole',t0,thick=.05,size=(sp,2)); b.sheet(lambda u,v:m@V(((.5-v)*(2.3-1.0*u)-.5*u,-.11*math.sin(v*math.pi)+.05*math.sin(u*9)*u,u*sp)),12,8,'tole',GUN,thick=.05,size=(sp,2))
        for q in(.25,.6): b.sheet(lambda u,v:m@V(((v-.5)*(2.2-1.0*q)-.5*q,.20*(1-q*.6)*math.sin(v*math.pi)+.05*math.sin(q*9)*q,(q+.09*u)*sp)),2,8,'tole',ORANGE,thick=.03)
    wing(A@at(.3,-.30,1.75)@rx(.16),2.6,HULL); wing(at(-2.4,.15,-3.4)@ry(.5)@rx(-1.0),1.9,(.74,.50,.34))
    # tuyere arriere
    b.piece(); N=at(-5.3,.95,.35)@rz(1.25)@rx(.25); lathe(b,((.34,.0),(.40,.25),(.62,.60),(.80,1.05),(.84,1.20)),N,'acier',GUN,n=30,thick=.05); [ring(b,r,.035,N@at(0,y,0),'acier',STEEL,n=30,k=6) for r,y in((.42,.25),(.64,.60),(.86,1.18))]; b.cyl(.30,.5,N@at(0,-.2,0),'tole',ORANGE,seg=20,bevel=.04)
    for k in range(3): b.tube([N@V((.25*math.cos(k*2),-.3,.25*math.sin(k*2))),V((-4.7,1.2+.3*k,.1*k)),A@V((-4.3,.3+.4*k,-.3+.3*k))],.035,'tole',(RED,GUN,TEAL)[k],seg=7)
    # tole arrachees et congere de sable
    b.piece(); bent(b,1.3,1.0,at(-.8,.12,3.1)@ry(.5)@rx(-.1),HULL,.09); bent(b,.9,.8,at(1.9,.10,2.7)@ry(1.3),ORANGE,.06); bent(b,1.0,.7,at(-3.6,.15,2.4)@rz(.3),(.74,.50,.34),.08)
    return b
DECOR=dict(Epave=wreck,Rocher1=rocks(0),Rocher2=rocks(1),Rocher3=rocks(2),Cailloux1=pebbles(0),Cailloux2=pebbles(1),Cactus1=cactus(0),Cactus2=cactus(1),Cactus3=cactus(2),Ferraille1=scrap(0),Ferraille2=scrap(1),Ferraille3=scrap(2),Mesa1=mesa(0),Mesa2=mesa(1))
if __name__=='__main__': fabrique(DECOR)
