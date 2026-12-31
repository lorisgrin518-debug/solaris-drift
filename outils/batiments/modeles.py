import sys, os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from outils import *
def planks(b,w,d,y,n,t=.05,tint=WOOD,gap=.015,z0=0,x0=0):
    """Plancher : lames posees le long de X."""
    p=d/n
    for i in range(n): b.box((w+R.uniform(-.06,.05),t,p-gap),at(x0+R.uniform(-.02,.02),y+R.uniform(-.006,.006),z0-d/2+p*(i+.5))@ry(R.uniform(-.006,.006)),'bois',tint,bevel=.01,jit=.16)
def crate(b,w,h,d,m,tint=PALE,frame=WOOD):
    n=max(3,round(h/.2)); g=h/n
    for i in range(n):
        for sz,mm in (((w-.05,g-.012,.025),at(0,g*(i+.5),d/2-.03)),((w-.05,g-.012,.025),at(0,g*(i+.5),-d/2+.03)),((.025,g-.012,d-.05),at(w/2-.03,g*(i+.5),0)),((.025,g-.012,d-.05),at(-w/2+.03,g*(i+.5),0))): b.box(sz,m@mm,'bois',tint,bevel=.006,jit=.14)
    for x in(-1,1):
        for z in(-1,1): b.box((.08,h,.08),m@at(x*(w/2-.03),h/2,z*(d/2-.03)),'bois',frame)
    for z in(-1,1):
        for y in(.05,h-.05): b.box((w-.1,.085,.03),m@at(0,y,z*(d/2-.002)),'bois',frame)
        b.box((math.hypot(w-.2,h-.2),.07,.025),m@at(0,h/2,z*(d/2-.006))@rz(math.atan2(h-.2,w-.2)*z),'bois',frame)
    for x in(-1,1):
        for y in(.05,h-.05): b.box((.03,.085,d-.1),m@at(x*(w/2-.002),y,0),'bois',frame)
    k=max(3,round(w/.2))
    for i in range(k): b.box((w/k-.012,.03,d),m@at(-w/2+w/k*(i+.5),h+.005,0),'bois',tint,bevel=.006,jit=.14)
def barrel(b,r,h,m,tint):
    b.cyl(r,h,m@at(0,h/2,0),'tole',tint,seg=28,bevel=.02,cuts=2)
    for y in(.03,h*.35,h*.66,h-.03): b.cyl(r+.016,.035,m@at(0,y,0),'tole',tint,seg=28,bevel=.012)
    b.cyl(r-.035,.012,m@at(0,h-.004,0),'tole',GUN,seg=24,bevel=0); b.cyl(.045,.03,m@at(r*.5,h+.01,0),'acier',STEEL,seg=12)
def lantern(b,m):
    b.cyl(.075,.03,m@at(0,.015,0),'acier',GUN,seg=12); b.cyl(.075,.03,m@at(0,.21,0),'acier',GUN,seg=12,r2=.04); b.cyl(.045,.15,m@at(0,.11,0),'lueur',(1,1,1),seg=12)
    for a in range(4): b.cyl(.007,.18,m@ry(a*TAU/4)@at(.065,.11,0),'acier',GUN,seg=6,bevel=0)
    b.tube([m@V((.05,.22,0)),m@V((.03,.30,0)),m@V((-.03,.30,0)),m@V((-.05,.22,0))],.006,'acier',GUN,seg=5)
def sack(b,m,tint=CREAM):
    b.ball((.30,.17,.21),m@at(0,.15,0),'toile',tint,sub=3,wob=.22,flatten=-.11); b.ball((.05,.045,.09),m@at(.31,.17,0),'toile',tint,sub=2,wob=.3); b.cyl(.045,.03,m@at(.27,.165,0)@rz(math.pi/2),'bois',DARK,seg=10)
def hull(b,w,h,m,tint,porthole=False,stripe=None):
    """Panneau de coque recupere : tole epaisse, nervures, rivets."""
    b.box((w-.015,h,.06),m@at(0,h/2,0),'tole',tint,bevel=.018,cut=.4)
    for s in(1,-1):
        for y in(.08,h-.08): b.box((w-.04,.09,.025),m@at(0,y,s*.036),'tole',tint)
        for x in(-1,1): b.box((.07,h-.26,.025),m@at(x*(w/2-.06),h/2,s*.036),'tole',tint)
        b.rivets([m@V((-w/2+.1+i*(w-.2)/5,y,s*.05)) for i in range(6) for y in(.08,h-.08)],.014,'acier',STEEL)
        if stripe: b.box((w-.16,.16,.012),m@at(0,h*.62,s*.034),'tole',stripe,bevel=.003)
        if porthole:
            b.sheet(lambda u,v:(math.cos(u*TAU)*(.17+.07*math.cos(v*TAU)*.5),math.sin(u*TAU)*(.17+.07*math.cos(v*TAU)*.5),math.sin(v*TAU)*.035),24,8,'acier',STEEL,thick=.004,m=m@at(0,h*.66,s*.04),wrap=True)
            b.cyl(.15,.02,m@at(0,h*.66,s*.036)@rx(math.pi/2),'cristal',(1,1,1),seg=20,bevel=0)
def depot():
    b=Building(); b.piece(core=True)
    for x in(-1.35,0,1.35): b.box((.16,.12,3.3),at(x,.03,0),'bois',DARK)
    # pilotis : ils ne se voient que sur un terrain en pente
    for x in(-1.0,0,1.0):
        for z in(-1,1): b.beam((x*1.45,-1.3,z*1.5),(x*1.45,.08,z*1.5),.085,'bois',DARK,wob=.02,cuts=3,seg=12)
    planks(b,3.4,3.4,.13,13)
    b.piece(); crate(b,1.0,.82,1.0,at(-.95,.16,-.95)@ry(.05))
    b.piece(); crate(b,.72,.55,.72,at(-.88,1.02,-.92)@ry(.42),tint=(.86,.62,.42))
    # malle de vol en tole orange
    b.piece(); m=at(.35,.16,-1.05)@ry(-.06); b.box((1.15,.56,.74),m@at(0,.28,0),'tole',ORANGE,bevel=.05); b.box((1.18,.16,.77),m@at(0,.62,0),'tole',ORANGE,bevel=.05); b.box((1.0,.05,.6),m@at(0,.71,0),'tole',HULL)
    for x in(-.38,.38): b.box((.11,.74,.79),m@at(x,.36,0),'acier',GUN); b.box((.09,.12,.05),m@at(x,.55,.40),'acier',STEEL)
    b.tube([m@V((-.14,.34,.39)),m@V((-.1,.30,.46)),m@V((.1,.30,.46)),m@V((.14,.34,.39))],.016,'acier',GUN)
    for x,z,t,h in((1.12,.92,RUST,.88),(.42,1.15,TEAL,.88),(1.20,.14,ORANGE,.80)): b.piece(); barrel(b,.32,h,at(x,.16,z)@ry(R.random()*6),t)
    b.piece(); crate(b,.78,.42,.62,at(-1.05,.16,.12)@ry(-.12),tint=(.74,.55,.40))
    # sacs
    b.piece(); sack(b,at(-1.08,.16,.98)@ry(.2)); sack(b,at(-.55,.16,1.08)@ry(1.3),OCHRE); sack(b,at(-.80,.42,1.02)@ry(.7),(.80,.70,.52))
    # toile jetee sur la grande caisse
    b.piece(); rr=[R.uniform(0,TAU) for _ in range(4)]
    def drape(u,v):
        x,z=(u-.5)*1.35,(v-.5)*1.25; ex=max(0,abs(x)-.41); ez=max(0,abs(z)-.36); drop=ex+ez; y=.655-drop*1.0-.0*0
        sx=min(abs(x),.41+.05*(1 if ex else 0)+ex*.12); sz=min(abs(z),.36+.05*(1 if ez else 0)+ez*.12); f=.02*math.sin(u*19+rr[0])*min(1,drop*8)+.02*math.sin(v*17+rr[1])*min(1,drop*8)
        return (math.copysign(sx,x)+f,y+.012*math.sin(x*7)*math.sin(z*6),math.copysign(sz,z)+f)
    b.sheet(drape,30,28,'toile',GREEN,size=(1.35,1.25),m=at(.35,.27,-1.05)@ry(-.06),thick=.016)
    # mat et lanterne
    b.piece(); b.beam((1.5,.1,-1.5),(1.5,2.35,-1.5),.055,'bois',WOOD,r2=.042,wob=.02,cuts=5); b.beam((1.55,2.2,-1.5),(1.02,2.26,-1.38),.028,'bois',WOOD); b.beam((1.5,1.85,-1.5),(1.18,2.24,-1.42),.02,'bois',DARK); b.cyl(.075,.09,at(1.5,2.2,-1.5),'bois',DARK,seg=12); lantern(b,at(1.06,1.94,-1.39))
    return b
def bed(b,x,z,cover):
    for sx in(-1,1):
        b.box((.07,.16,2.02),at(x+sx*.45,.33,z),'bois',WOOD)
        for zz,h in((-.98,.78),(.98,.50)): b.box((.085,h,.085),at(x+sx*.45,.16+h/2,z+zz),'bois',DARK)
    for i in range(3): b.box((.84,.10,.03),at(x,.44+i*.13+.02,z-.98),'bois',WOOD,jit=.12)
    b.box((.84,.16,.03),at(x,.36,z+.98),'bois',WOOD)
    for i in range(7): b.box((.86,.025,.12),at(x,.40,z-.8+i*.265),'bois',PALE)
    b.box((.84,.17,1.88),at(x,.495,z),'toile',CREAM,bevel=.05,cut=.3,wob=.012); b.box((.60,.11,.34),at(x,.62,z-.72)@rx(-.08),'toile',(1.05,1.,.92),bevel=.05,cut=.12,wob=.02)
    p=R.uniform(0,6)
    def cov(u,v):
        q=(u-.5)*1.24; e=max(0,abs(q)-.40); s=min(abs(q),.445+.02*math.sin(v*21+p)*min(1,e*9))
        return (x+math.copysign(s,q),.605-e*1.05+.012*math.sin(v*13+p+q*4)+.008*math.sin(q*16),z-.30+v*1.24+.03*math.sin(u*6+p)*(1-v))
    b.sheet(cov,28,24,'toile',cover,size=(1.24,1.24),thick=.022)
    b.sheet(lambda u,v:(lambda c:(c[0],c[1]+.022+.018*math.sin(v*math.pi),c[2]))(cov(u,v*.15)),28,4,'toile',CREAM,size=(1.24,.18),thick=.012)
def shelter():
    b=Building(); b.piece(core=True)
    for x in(-1.7,0,1.7): b.box((.16,.12,3.3),at(x,.03,0),'bois',DARK)
    for x in(-1.0,0,1.0):
        for z in(-1,1): b.beam((x*1.75,-1.3,z*1.5),(x*1.75,.08,z*1.5),.085,'bois',DARK,wob=.02,cuts=3,seg=12)
    planks(b,4.0,3.4,.13,13)
    # mur du fond et cote gauche en panneaux de coque
    for i,(x,h,t,p,s) in enumerate(((-1.47,2.0,HULL,False,ORANGE),(-.49,2.12,(.80,.80,.78),True,None),(.49,2.05,HULL,False,ORANGE),(1.47,1.92,(.74,.50,.34),False,None))):
        b.piece(); hull(b,.97,h,at(x,.15,-1.62)@rz(R.uniform(-.012,.012)),t,p,s)
    for z,h,t,p in((-1.1,1.98,(.78,.78,.76),False),(-.05,1.86,HULL,True)): b.piece(); hull(b,1.02,h,at(-1.92,.15,z)@ry(math.pi/2)@rz(R.uniform(-.01,.01)),t,p)
    # bas-cote en planches
    b.piece()
    for i in range(4): b.box((.045,.20,3.05),at(1.93,.28+i*.215,-.02)@rx(R.uniform(-.008,.008)),'bois',WOOD,jit=.16)
    for z in(-1.0,0,1.0): b.box((.05,.86,.09),at(1.885,.58,z),'bois',DARK)
    b.piece()
    for i in range(3): b.box((.045,.20,1.05),at(-1.93,.28+i*.215,1.0),'bois',WOOD,jit=.16)
    b.box((.05,.66,.09),at(-1.885,.48,.62),'bois',DARK)
    # charpente
    for x in(-1.93,1.93):
        for z,h in((1.6,2.2),(-1.6,2.68)): b.piece(); b.beam((x,.02,z),(x,h,z),.085,'bois',WOOD,r2=.068,wob=.025,cuts=5,seg=14); b.cyl(.10,.10,at(x,h-.12,z),'toile',PALE,seg=14)
    b.piece(); b.beam((-2.15,2.62,-1.6),(2.15,2.6,-1.6),.06,'bois',WOOD,wob=.02,cuts=8)
    for x in(-1.93,1.93): b.beam((x,2.68,-1.72),(x,2.16,1.72),.052,'bois',WOOD,wob=.02,cuts=6)
    b.beam((-2.0,2.36,-.32),(2.0,2.37,-.32),.045,'bois',DARK,wob=.02,cuts=8)
    # toile de toit : elle pend entre les perches, bord en feston
    def roof(u,v):
        x=(u-.5)*4.3; z=-1.82+v*1.62; base=2.76-(z+1.6)*.151; sag=.13*math.sin(min(1,max(0,(v-.05)/.88))*math.pi)*(1-abs(2*u-1)**6); hem=max(0,(v-.9)/.1)
        return (x,base-sag-.12*hem*(1+.35*math.sin(u*TAU*6))+.02*math.sin(u*23+v*5),z-.05*hem)
    b.piece(); b.sheet(roof,44,18,'toile',CREAM,size=(4.3,1.7),thick=.022)
    b.sheet(lambda u,v:(lambda p:(p[0],p[1]+.022,p[2]))(roof(.60+u*.17,.22+v*.36)),8,8,'toile',RED,size=(.7,.6),thick=.012); b.sheet(lambda u,v:(lambda p:(p[0],p[1]+.022,p[2]))(roof(.16+u*.11,.45+v*.28)),8,8,'toile',TEAL,size=(.5,.5),thick=.012)
    for x in(-1.93,1.93): b.tube([(x,2.42,-.25),(x*1.02,1.9,.6),(x,1.35,1.55)],.012,'toile',PALE,seg=6)
    b.piece(); bed(b,-1.1,-.4,RED); b.piece(); bed(b,.7,-.4,TEAL)
    # table de nuit et lanterne, tapis
    b.piece(); crate(b,.42,.40,.42,at(-.2,.16,-1.22)@ry(.1)); lantern(b,at(-.2,.59,-1.22))
    b.piece(); b.sheet(lambda u,v:((u-.5)*1.7-.1,.172+.006*math.sin(u*15),1.12+(v-.5)*.8+.012*math.sin(u*9)),24,8,'toile',RED,size=(1.7,.8),thick=.018)
    for v in(-.27,.27): b.sheet(lambda u,q:((u-.5)*1.68-.1,.184+.006*math.sin(u*15),1.12+v+(q-.5)*.10+.012*math.sin(u*9)),24,2,'toile',CREAM,size=(1.7,.1),thick=.008)
    return b
def solar():
    b=Building(); b.piece(core=True); b.cyl(.62,.62,at(0,-.09,0),'pierre',BASALT,seg=28,bevel=.05,r2=.54); b.cyl(.27,.05,at(0,.24,0),'acier',STEEL,seg=24)
    b.rivets([(.21*math.cos(a*TAU/6),.27,.21*math.sin(a*TAU/6)) for a in range(6)],.026,'acier',GUN)
    b.piece(); b.cyl(.085,1.36,at(0,.92,0),'tole',HULL,seg=20,cuts=3); b.cyl(.115,.10,at(0,.33,0),'acier',STEEL,seg=20); b.cyl(.115,.16,at(0,1.50,0),'acier',GUN,seg=20)
    b.box((.26,.36,.15),at(0,.85,.13),'tole',ORANGE,bevel=.025); b.box((.14,.08,.02),at(0,.92,.21),'lueur',(1,1,1),bevel=0); b.tube([(.08,.68,.13),(.12,.45,.2),(.3,.22,.32),(.55,.08,.5),(.95,.03,.72)],.022,'tole',GUN)
    T=at(0,1.72,0)@rx(.45); b.piece(); b.cyl(.06,1.9,T@at(0,-.10,0)@rz(math.pi/2),'acier',STEEL,seg=16)
    for x in(-.72,.72):
        b.box((.05,.05,1.62),T@at(x-.36,-.06,0),'acier',STEEL); b.box((.05,.05,1.62),T@at(x+.36,-.06,0),'acier',STEEL)
    for x in(-.35,.35): b.tube([T@V((x,-.1,.55)),(0,1.18,.03)],.022,'acier',GUN,smooth=False)
    for x in(-.72,.72):
        b.piece(); m=T@at(x,0,0); b.box((1.32,.03,1.66),m,'tole',GUN,bevel=.004)
        for s in(-1,1): b.box((1.38,.075,.05),m@at(0,.012,s*.845),'acier',STEEL); b.box((.05,.075,1.64),m@at(s*.665,.012,0),'acier',STEEL)
        bm=bmesh.new(); lay=bm.loops.layers.uv.new(); q=[(-.64,.026,.82),(.64,.026,.82),(.64,.026,-.82),(-.64,.026,-.82)]; f=bm.faces.new([bm.verts.new(p) for p in q])
        for l,t in zip(f.loops,((0,2.5),(2,2.5),(2,0),(0,0))): l[lay].uv=t
        b.add(bm,m,'cellules',(1,1,1),uv='uv',jit=0,flat=True)
    return b
def condenser():
    b=Building(); b.piece(core=True); b.cyl(1.12,.74,at(0,-.17,0),'pierre',BASALT,seg=36,bevel=.05,r2=1.04); b.cyl(.70,.07,at(0,.225,0),'acier',STEEL,seg=32); b.rivets([(.63*math.cos(a*TAU/10),.265,.63*math.sin(a*TAU/10)) for a in range(10)],.025,'acier',GUN)
    b.piece(); b.cyl(.44,1.12,at(0,.88,0),'cristal',(1,1,1),seg=32,bevel=0)
    for y in(.31,1.47): b.cyl(.53,.14,at(0,y,0),'tole',ORANGE,seg=32,bevel=.03)
    for a in range(6): b.cyl(.024,1.1,ry(a*TAU/6)@at(.49,.88,0),'acier',STEEL,seg=8,bevel=0)
    b.cyl(.505,.045,at(0,.9,0),'acier',GUN,seg=32); b.cyl(.30,.18,at(0,1.62,0),'acier',STEEL,seg=24,r2=.17); b.cyl(.13,.5,at(0,1.92,0),'acier',STEEL,seg=18)
    for k in range(3):
        a=k/3*TAU+.5; c,s=math.cos(a),math.sin(a); b.piece(); b.beam((c*.98,.15,s*.98),(c*.80,2.36,s*.80),.05,'bois',WOOD,r2=.04,wob=.02,cuts=5); b.cyl(.075,.09,at(c*.96,.28,s*.96),'acier',GUN,seg=12)
    # entonnoir : baleines et toile tendue
    n=10; b.piece()
    for i in range(n):
        a=i/n*TAU; c,s=math.cos(a),math.sin(a); b.tube([(c*.15,2.08,s*.15),(c*.75,2.34,s*.75),(c*1.42,2.80,s*1.42)],.02,'bois',DARK,seg=7)
    b.tube([(1.41*math.cos(i/40*TAU),2.80,1.41*math.sin(i/40*TAU)) for i in range(41)],.024,'acier',STEEL,seg=7,smooth=False)
    def cone(u,v):
        a=-u*TAU; ph=(u*n)%1; sag=math.sin(ph*math.pi); r=.14+1.27*v; y=2.12+.26*v+.44*v*v-.075*sag*v*(1.15-v*.5); r-=.07*sag*v*v; return (r*math.cos(a),y,r*math.sin(a))
    b.piece(); b.sheet(cone,n*6,12,'toile',CREAM,size=(5.2,1.3),thick=.018,wrap=False)
    # tonneau, tuyau et robinet
    b.piece(); m=at(1.28,0,.55); b.cyl(.40,.55,m@at(0,-.235,0),'pierre',BASALT,seg=20,bevel=.03)
    for i in range(14):
        a=i/14*TAU; b.sheet(lambda u,v:((.29+.055*math.sin(v*math.pi))*math.cos(a+(u-.5)*TAU/14*.96),.02+v*.82,(.29+.055*math.sin(v*math.pi))*math.sin(a+(u-.5)*TAU/14*.96)),2,6,'bois',WOOD,size=(.13,.82),m=m,thick=.03,jit=.16)
    for y,r in((.14,.335),(.43,.362),(.72,.335)): b.cyl(r,.05,m@at(0,y,0),'acier',GUN,seg=28,bevel=.006)
    b.cyl(.28,.02,m@at(0,.70,0),'cristal',(1,1,1),seg=24,bevel=0)
    b.piece(); b.tube([(.48,.42,.18),(.80,.46,.30),(1.0,.92,.42),(1.24,1.0,.53),(1.28,.82,.55)],.035,'acier',STEEL,seg=10); b.sheet(lambda u,v:(math.cos(u*TAU)*(.075+.014*math.cos(v*TAU)),math.sin(u*TAU)*(.075+.014*math.cos(v*TAU)),.014*math.sin(v*TAU)),16,6,'tole',RED,thick=.003,m=at(.90,.68,.47),wrap=True)
    # eolienne de pompe
    b.piece(); b.beam((-1.0,.05,-.72),(-1.0,3.30,-.72),.05,'tole',HULL,r2=.036,cuts=6); b.box((.16,.16,.42),at(-1.0,3.36,-.70),'tole',ORANGE,bevel=.04); b.box((.02,.30,.34),at(-1.0,3.42,-1.04),'tole',HULL,bevel=.006); b.tube([(-.95,.9,-.70),(-.8,.8,-.5),(-.45,.5,-.2)],.025,'tole',GUN)
    b.piece(move='tourne'); H=at(-1.0,3.36,-.44); b.cyl(.075,.10,H@rx(math.pi/2),'acier',STEEL,seg=16)
    for k in range(5): b.sheet(lambda u,v:((v-.5)*(.17-.07*u)*math.cos(.55-.3*u),.06+u*.62,(v-.5)*(.17-.07*u)*math.sin(.55-.3*u)),8,3,'tole',(HULL if k%2 else ORANGE),size=(.62,.17),thick=.012,m=H@rz(k*TAU/5))
    return b
def campfire():
    b=Building(); b.piece(core=True)
    b.ball((.86,.07,.86),at(0,.0,0),'pierre',(.36,.30,.27),sub=4,wob=.16,freq=2.5); b.ball((.50,.09,.50),at(0,.02,0),'pierre',(.17,.15,.15),sub=3,wob=.25,freq=3)
    for k in range(11):
        a=k/11*TAU+R.uniform(-.08,.08); r=R.uniform(.13,.19); b.piece(); b.ball((r*1.25,r*.95,r),at(math.cos(a)*.76,.08,math.sin(a)*.76)@ry(R.random()*6),'pierre',BASALT if k%3 else (.62,.50,.42),sub=3,wob=.45,freq=1.3,angle=32,jit=.18)
    for k in range(6):
        a=k/6*TAU+R.uniform(-.2,.2); c,s=math.cos(a),math.sin(a); b.piece(); b.beam((c*.46,.07,s*.46),(-c*.05+.03*s,.50,-s*.05),.062,'bois',(.40,.28,.20),r2=.045,wob=.05,cuts=4,seg=12); b.ball((.05,.05,.05),at(-c*.045+.03*s,.49,-s*.045),'lueur',(1,1,1),sub=1)
    b.piece()
    for k in range(9): a=R.random()*TAU; r=R.uniform(.05,.30); b.ball((.05,.035,.05),at(math.cos(a)*r,.09,math.sin(a)*r),'lueur' if k%2 else 'pierre',(.14,.12,.12),sub=1,wob=.4)
    # flammes : langues torsadees, chacune bouge a son rythme
    for k,(x,z,h,r) in enumerate(((0,0,.92,.17),(.14,.07,.62,.12),(-.13,.09,.68,.12),(.02,-.15,.56,.12),(-.05,.16,.44,.09))):
        b.piece(move='flamme'); p=R.random()*6
        b.sheet(lambda u,v:((lambda w:(x+math.cos(u*TAU+v*1.6)*w+.07*math.sin(v*4+p)*v,.10+v*h,z+math.sin(u*TAU+v*1.6)*w+.07*math.cos(v*3.4+p)*v))(r*(math.sin(min(1,v*1.02+.16)**.75*math.pi)*(1+.18*math.cos(u*TAU*3))+.004))),16,12,'feu',(1,1,1),thick=.002,wrap=True)
    # trepied et marmite, places derriere les flammes hautes
    top=(0,1.72,0); b.piece()
    for k in range(3): a=k/3*TAU+.55; b.beam((math.cos(a)*1.02,.0,math.sin(a)*1.02),(-math.cos(a)*.07,1.84,-math.sin(a)*.07),.034,'bois',WOOD,r2=.026,wob=.02,cuts=5,seg=10)
    b.cyl(.075,.12,at(0,1.71,0),'toile',PALE,seg=12)
    b.piece(); b.tube([(0,1.66,0),(0,1.34,0)],.010,'acier',GUN,smooth=False,seg=6); b.tube([(-.20,1.14,0),(-.13,1.31,0),(0,1.35,0),(.13,1.31,0),(.20,1.14,0)],.011,'acier',GUN,seg=6)
    prof=[(0,.86),(.12,.865),(.20,.91),(.235,1.0),(.225,1.09),(.205,1.14),(.225,1.16)]
    def pot(u,v): i=v*(len(prof)-1); j=min(int(i),len(prof)-2); t=i-j; r=prof[j][0]*(1-t)+prof[j+1][0]*t; return (r*math.cos(-u*TAU),prof[j][1]*(1-t)+prof[j+1][1]*t,r*math.sin(-u*TAU))
    b.sheet(pot,24,12,'acier',GUN,thick=.016,size=(1.4,.6),wrap=True); b.cyl(.20,.01,at(0,1.10,0),'toile',(.78,.36,.14),seg=20,bevel=0)
    return b
out=sys.argv[-1]; name=sys.argv[-2]; R.seed(name)
fn=dict(Depot=depot,Shelter=shelter,Solar=solar,Condenser=condenser,Campfire=campfire)[name]
info=fn().export(f'{out}/{name.lower()}.glb'); json.dump(info,open(f'{out}/{name}.json','w'))
