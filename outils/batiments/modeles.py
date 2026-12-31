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

LEAF=(.42,.66,.26); SOIL=(.52,.36,.26); BRICK=(.66,.38,.27); LINEN=(1.05,1.,.92)
def stilts(b,xs,zs,depth=1.3):
    for x in xs:
        for z in zs: b.beam((x,-depth,z),(x,.08,z),.08,'bois',DARK,wob=.02,cuts=2,seg=10)
def floor(b,w,d,n):
    b.piece(core=True)
    for x in(-w/2+.3,0,w/2-.3): b.box((.16,.12,d-.1),at(x,.03,0),'bois',DARK)
    stilts(b,(-w/2+.25,0,w/2-.25),(-d/2+.2,d/2-.2)); planks(b,w,d,.13,n)
def wavy(b,w,h,m,tint,n=9):
    """Tole ondulee dressee."""
    b.sheet(lambda u,v:((u-.5)*w,v*h,.03*math.sin(u*n*TAU)),n*6,3,'tole',tint,thick=.012,size=(w,h),m=m)
def ring(b,R0,r,m,mat,tint,n=36,k=8): b.sheet(lambda u,v:((R0+r*math.cos(v*TAU))*math.cos(-u*TAU),r*math.sin(v*TAU),(R0+r*math.cos(v*TAU))*math.sin(-u*TAU)),n,k,mat,tint,thick=.003,m=m,wrap=True,size=(R0*6,r*6))
def lathe(b,prof,m,mat,tint,n=20,thick=.014):
    """Forme tournee : profil (rayon, hauteur) de bas en haut."""
    def f(u,v): i=v*(len(prof)-1); j=min(int(i),len(prof)-2); t=i-j; r=prof[j][0]*(1-t)+prof[j+1][0]*t; return (r*math.cos(-u*TAU),prof[j][1]*(1-t)+prof[j+1][1]*t,r*math.sin(-u*TAU))
    b.sheet(f,n,(len(prof)-1)*2,mat,tint,thick=thick,m=m,wrap=True,size=(.8,.5))
def tuft(b,x,y,z,h,n,tint=LEAF,spread=.55,w=.075):
    p=R.uniform(0,TAU)
    for i in range(n):
        a=p+i*2.4; q=(.35+.65*(i+1)/n); hh=h*R.uniform(.75,1.1)*(1.15-.4*q); s=spread*q*h
        b.sheet(lambda u,v:(x+math.cos(a)*s*v**1.5-math.sin(a)*(u-.5)*w*2*math.sin(min(1,v*.92+.08)*math.pi)**.7,y+hh*(v-.42*q*v*v*v)+abs(u-.5)*.03,z+math.sin(a)*s*v**1.5+math.cos(a)*(u-.5)*w*2*math.sin(min(1,v*.92+.08)*math.pi)**.7),2,5,'toile',tint,thick=.004,size=(.1,h),jit=.16)
def pot(b,m,tint=RUST): lathe(b,((.0,.0),(.10,.0),(.13,.17),(.15,.18),(.15,.21),(.12,.21)),m,'pierre',tint,n=16); b.cyl(.12,.02,m@at(0,.18,0),'pierre',SOIL,seg=14,bevel=0)
def book(b,m,tint): b.box((.26,.045,.19),m@at(0,.022,0),'toile',tint,bevel=.006); b.box((.245,.032,.18),m@at(.012,.022,0),'toile',LINEN,bevel=0)
def awning(b,w,z0,z1,y0,y1,tint,patch=None,sag=.10):
    fn=lambda u,v:((u-.5)*w,y0+(y1-y0)*v-sag*math.sin(min(1,v/.9)*math.pi)*(1-abs(2*u-1)**6)-.10*max(0,(v-.9)/.1)*(1+.35*math.sin(u*TAU*5)),z0+(z1-z0)*v)
    b.piece(); b.sheet(fn,32,12,'toile',tint,size=(w,abs(z1-z0)),thick=.02)
    if patch: b.sheet(lambda u,v:(lambda p:(p[0],p[1]+.02,p[2]))(fn(.62+u*.16,.25+v*.35)),6,6,'toile',patch,size=(.6,.5),thick=.012)
def cross(b,m,s=1.,mat='toile'): b.box((.62*s,.20*s,.03),m,mat,RED,bevel=.005); b.box((.20*s,.62*s,.034),m,mat,RED,bevel=.005)
def battery():
    b=Building(); b.piece(core=True); b.box((2.3,.62,1.4),at(0,-.17,0),'pierre',BASALT,bevel=.05); b.box((2.1,.05,1.15),at(0,.15,0),'acier',GUN)
    for i,x in enumerate((-.70,0,.70)):
        t=(ORANGE,HULL,TEAL)[i]; b.piece(); b.box((.58,1.05,.82),at(x,.70,0),'tole',t,bevel=.05)
        for y in(.24,1.16): b.box((.61,.07,.85),at(x,y,0),'acier',GUN)
        b.box((.34,.60,.04),at(x,.76,.415),'acier',GUN); b.box((.25,.50,.03),at(x,.76,.43),'lueur',(1,1,1),bevel=0)
        for k in range(4): b.box((.27,.022,.02),at(x,.60+k*.107,.45),'acier',GUN,bevel=0)
        for k in range(5): b.box((.40,.035,.05),at(x,.42+k*.15,-.42),'acier',STEEL)
        for s in(-1,1): b.cyl(.05,.14,at(x+s*.15,1.29,0),'pierre',LINEN,seg=12); ring(b,.05,.016,at(x+s*.15,1.29,0),'pierre',LINEN,n=12,k=6); b.cyl(.022,.08,at(x+s*.15,1.39,0),'acier',STEEL,seg=8)
    b.piece()
    for x in(-.35,.35): b.tube([(x-.20,1.41,0),(x-.08,1.52,.03),(x+.08,1.52,.03),(x+.20,1.41,0)],.02,'tole',RED,seg=7)
    b.tube([(.85,1.41,0),(1.06,1.38,.05),(1.10,.9,.1),(1.08,.3,.12),(1.3,.06,.25),(1.6,.0,.45)],.026,'tole',GUN)
    return b
def pylon():
    b=Building(); b.piece(core=True); b.cyl(.60,.62,at(0,-.10,0),'pierre',BASALT,seg=24,bevel=.05,r2=.50); b.cyl(.20,.12,at(0,.26,0),'acier',GUN,seg=16)
    b.piece(); b.beam((0,.1,0),(0,3.85,0),.115,'bois',WOOD,r2=.082,wob=.03,cuts=8,seg=16)
    for k in range(7): b.cyl(.016,.24,at((-1)**k*.14,.9+k*.3,0)@rz(math.pi/2),'acier',STEEL,seg=6,bevel=0)
    b.piece(); b.box((1.7,.12,.11),at(0,3.45,.09),'bois',WOOD); b.box((1.1,.10,.10),at(0,3.02,.09),'bois',WOOD)
    for s in(-1,1): b.beam((s*.05,2.95,.12),(s*.62,3.42,.12),.025,'acier',GUN,seg=8)
    for x,y in((-.75,3.51),(-.40,3.51),(.40,3.51),(.75,3.51),(-.46,3.07),(.46,3.07)):
        for k in range(3): b.cyl(.062-.010*k,.045,at(x,y+.03+k*.05,.09),'pierre',(.62,.80,.78),seg=12,bevel=.01)
    b.piece(); b.cyl(.19,.50,at(.26,2.45,0),'tole',HULL,seg=18,bevel=.03)
    for a in range(8): b.box((.03,.40,.05),at(.26,2.45,0)@ry(a*TAU/8)@at(0,0,.20),'tole',GUN)
    b.tube([(.26,2.72,0),(.34,2.92,.05),(.44,3.05,.09)],.016,'tole',GUN); b.tube([(.75,3.63,.09),(.55,3.35,.16),(.30,3.0,.14),(.26,2.72,0)],.013,'tole',GUN); b.tube([(-.75,3.63,.09),(-.3,3.40,.18),(.40,3.63,.09)],.013,'tole',GUN)
    b.piece(); b.beam((0,2.0,.08),(0,2.12,.42),.02,'acier',GUN,seg=8); b.cyl(.11,.09,at(0,2.09,.44),'tole',ORANGE,seg=14,r2=.04); b.ball((.065,.075,.065),at(0,2.02,.44),'lueur',(1,1,1),sub=2)
    return b
def collector():
    b=Building(); b.piece(core=True); b.cyl(.85,.66,at(0,-.13,0),'pierre',BASALT,seg=30,bevel=.05,r2=.76)
    for k in range(3):
        a=k/3*TAU+.4; c,s=math.cos(a),math.sin(a); b.piece(); b.beam((c*.72,.18,s*.72),(c*.10,1.75,s*.10),.045,'tole',RED,seg=12,cuts=3); b.beam((c*.56,.58,s*.56),(c*.40,1.0,s*.40),.052,'tole',HULL,seg=12); b.cyl(.10,.06,at(c*.72,.22,s*.72),'acier',GUN,seg=12)
    b.piece(); b.cyl(.075,2.75,at(0,1.6,0),'acier',STEEL,seg=16,cuts=4); b.cyl(.15,.12,at(0,1.75,0),'tole',RED,seg=16); b.cyl(.13,.16,at(0,2.92,0),'acier',GUN,seg=16); b.tube([(.08,2.8,.02),(.14,2.0,.06),(.10,1.2,.08),(.32,.5,.30),(.42,.35,.45)],.018,'tole',GUN)
    b.piece(); b.box((.40,.46,.26),at(.42,.50,.42)@ry(.7),'tole',ORANGE,bevel=.03); b.box((.26,.17,.02),at(.42,.56,.42)@ry(.7)@at(0,0,.135),'cristal',(1,1,1),bevel=0)
    for k in range(3): b.cyl(.02,.02,at(.42,.40,.42)@ry(.7)@at(-.08+k*.08,0,.14)@rx(math.pi/2),'lueur',(1,1,1),seg=8,bevel=0)
    H=at(0,3.12,0)@rx(.75); b.piece(move='balaie',pivot=(0,3.0,0)); b.beam((0,2.98,0),(0,3.14,.02),.07,'acier',GUN,seg=12)
    b.sheet(lambda u,v:((.04+.86*v)*math.cos(-u*TAU),.04+.34*v*v,(.04+.86*v)*math.sin(-u*TAU)),36,8,'tole',HULL,thick=.016,m=H,wrap=True,size=(5,1)); ring(b,.90,.022,H@at(0,.38,0),'acier',STEEL,k=6)
    for k in range(8): a=k/8*TAU; b.tube([H@V((math.cos(a)*r,.015+.34*(r/.9)**2-.03,math.sin(a)*r)) for r in(.05,.35,.62,.88)],.014,'acier',GUN,seg=5)
    for k in range(3): a=k/3*TAU; b.beam(H@V((math.cos(a)*.72,.26,math.sin(a)*.72)),H@V((math.cos(a)*.05,.80,math.sin(a)*.05)),.013,'acier',STEEL,seg=6)
    b.ball((.10,.16,.10),H@at(0,.84,0),'cristal',(1,1,1),sub=1,flat=True)
    return b
def wall():
    b=Building(); b.piece(core=True)
    for k in range(8): r=R.uniform(.20,.28); b.ball((r*1.2,.42,r),at(-1.5+k*.43,-.10,R.uniform(-.06,.10))@ry(R.random()*6),'pierre',BASALT if k%3 else (.62,.50,.42),wob=.4,sub=3,angle=32,jit=.16)
    for k in range(9):
        x=-1.52+k*.38; h=1.62+((k*7)%4)*.11; b.piece(); b.beam((x,-.85,0),(x+R.uniform(-.03,.03),h,R.uniform(-.03,.03)),.185,'bois',WOOD,r2=.165,wob=.05,cuts=6,seg=14,jit=.14); b.cyl(.165,.40,at(x,h+.18,0),'bois',PALE,r2=.012,seg=14,bevel=0)
    for y in(.62,1.28): b.piece(); b.beam((-1.68,y,.20),(1.68,y+R.uniform(-.04,.04),.20),.062,'bois',DARK,wob=.03,cuts=6); [b.cyl(.085,.10,at(-1.14+k*.76,y,.20)@rz(math.pi/2),'toile',PALE,seg=10) for k in range(4)]
    b.piece(); m=at(.52,.36,.29)@rz(.05); b.box((.95,.80,.04),m@at(0,.40,0),'tole',HULL,bevel=.015); b.box((.80,.12,.01),m@at(0,.52,.025),'tole',ORANGE,bevel=0); b.rivets([m@V((x,y,.025)) for x in(-.41,0,.41) for y in(.07,.73)],.02,'acier',STEEL)
    b.piece()
    for x in(-1.1,-.2,1.25): b.beam((x,.05,.75),(x+.05,.95,.16),.05,'bois',WOOD,r2=.045,cuts=2,wob=.02,seg=10); b.cyl(.05,.2,at(x-.012,-.02,.80)@rx(-.6),'bois',DARK,seg=10)
    return b
def turret():
    b=Building(); b.piece(core=True)
    for x in(-1,1):
        for z in(-1,1): b.box((.46,.75,.46),at(x*.80,-.22,z*.80),'pierre',BASALT,bevel=.04)
    b.box((1.5,.10,1.5),at(0,.02,0),'pierre',SAND,bevel=.03)
    for x in(-1,1):
        for z in(-1,1): b.piece(); b.beam((x*.82,.1,z*.82),(x*.70,1.66,z*.70),.095,'bois',WOOD,r2=.08,wob=.025,cuts=4,seg=12)
    b.piece()
    for a in range(3):
        m=ry(a*TAU/4+TAU/4)
        for s in(-1,1): b.beam(m@V((-s*.76,.35,.78)),m@V((s*.71,1.45,.72)),.035,'bois',DARK,seg=8)
    b.piece()
    for s in(-1,1): b.beam((s*.22,-.1,1.15),(s*.20,1.72,.86),.034,'bois',WOOD,seg=8,cuts=2)
    for k in range(6): b.cyl(.024,.46,at(0,.15+k*.28,1.11-k*.044)@rz(math.pi/2),'bois',PALE,seg=8,bevel=0)
    b.piece(); planks(b,1.98,1.98,1.68,9,t=.07)
    for x in(-.85,.85): b.box((.12,.12,1.9),at(x,1.60,0),'bois',DARK)
    for i,(m,t) in enumerate(((at(0,1.72,-.94),HULL),(at(-.94,1.72,0)@ry(math.pi/2),(.74,.50,.34)),(at(.94,1.72,0)@ry(math.pi/2),HULL))): b.piece(); b.box((1.7,.46,.05),m@at(0,.25,0),'tole',t,bevel=.015); b.box((1.5,.09,.01),m@at(0,.33,.03),'tole',ORANGE,bevel=0); b.rivets([m@V((x,.06,s*.03)) for x in(-.75,-.25,.25,.75) for s in(-1,1)],.018,'acier',STEEL)
    b.piece()
    for x in(-.62,.62): b.ball((.27,.12,.16),at(x,1.82,.80),'toile',OCHRE,wob=.15,flatten=-.08); b.ball((.25,.11,.15),at(x*.95,1.99,.80),'toile',CREAM,wob=.15,flatten=-.08)
    b.piece(); b.cyl(.30,.10,at(0,1.77,0),'acier',GUN,seg=20); b.cyl(.13,.40,at(0,1.98,0),'acier',STEEL,seg=16)
    b.piece(move='vise',pivot=(0,2.25,0)); b.cyl(.24,.10,at(0,2.18,0),'acier',GUN,seg=18); b.box((.46,.36,.78),at(0,2.40,-.08),'tole',ORANGE,bevel=.06); b.box((.30,.10,.42),at(0,2.61,-.12),'tole',HULL,bevel=.03)
    for s in(-1,1):
        b.box((.05,.40,.36),at(s*.27,2.34,-.02),'acier',GUN); b.cyl(.045,.95,at(s*.12,2.42,.72)@rx(math.pi/2),'acier',STEEL,seg=12); b.cyl(.072,.42,at(s*.12,2.42,.50)@rx(math.pi/2),'acier',GUN,seg=12); b.cyl(.068,.12,at(s*.12,2.42,1.20)@rx(math.pi/2),'acier',GUN,seg=12)
        for k in range(4): ring(b,.075,.010,at(s*.12,2.42,.36+k*.09)@rx(math.pi/2),'acier',STEEL,n=12,k=5)
    b.cyl(.085,.26,at(0,2.62,-.34)@rx(math.pi/2),'cristal',(1,1,1),seg=12,bevel=0); b.box((.20,.26,.22),at(.40,2.30,-.10),'tole',GREEN,bevel=.02); b.cyl(.035,.05,at(0,2.50,.33)@rx(math.pi/2),'lueur',(1,1,1),seg=10,bevel=0)
    return b
def absorber():
    b=Building(); b.piece(core=True); b.cyl(1.22,.74,at(0,-.16,0),'pierre',BASALT,seg=36,bevel=.05,r2=1.12); b.cyl(.72,.08,at(0,.24,0),'acier',GUN,seg=32); ring(b,.86,.03,at(0,.22,0),'cristal',(1,1,1),k=6)
    for k in range(3):
        a=k/3*TAU+.5; c,s=math.cos(a),math.sin(a); b.piece(); q=[(1.0,.18),(1.16,.8),(1.10,1.6),(.78,2.25),(.44,2.52)]
        b.tube([(c*r,y,s*r) for r,y in q],.065,'tole',HULL,seg=10); b.ball((.09,.09,.09),at(c*.42,2.53,s*.42),'cristal',(1,1,1),sub=1,flat=True)
        for r,y in((1.10,.5),(1.15,1.2)): b.cyl(.10,.12,at(c*r,y,s*r),'acier',GUN,seg=12)
        b.box((.22,.30,.20),at(c*1.0,.32,s*1.0)@ry(-a),'tole',ORANGE,bevel=.03)
    def shard(x,z,r,h,lean): 
        bm=bmesh.new(); bmesh.ops.create_cone(bm,cap_ends=True,segments=6,radius1=r*.55,radius2=r,depth=h*.55); bmesh.ops.rotate(bm,verts=bm.verts,matrix=M.Rotation(-math.pi/2,3,'X')); top=bm.verts.new((0,h*.72,0))
        up=[v for v in bm.verts if abs(v.co.y-h*.275)<1e-4]; up.sort(key=lambda v:math.atan2(v.co.z,v.co.x)); [bm.faces.remove(f) for f in list(bm.faces) if all(v in up for v in f.verts)]
        for i in range(6): bm.faces.new((up[i],up[(i+1)%6],top))
        b.add(bm,at(x,.26+h*.275,z)@rz(lean),'cristal',(1,1,1),flat=True)
    b.piece(); shard(0,0,.30,1.75,0); shard(.30,.12,.13,.75,-.35); shard(-.24,.20,.12,.62,.38); shard(-.05,-.30,.14,.80,.05)
    for r,y,t in((.72,.95,.20),(.60,1.60,-.24)): b.piece(move='anneau',pivot=(0,y,0)); ring(b,r,.045,at(0,y,0)@rx(t),'acier',STEEL); [b.box((.10,.13,.13),at(0,y,0)@rx(t)@ry(k*TAU/4)@at(r,0,0),'tole',ORANGE,bevel=.02) for k in range(4)]
    return b
def bedframe(b,w,d,h,top=.10):
    """Coffrage de planches autour de la terre."""
    for z in(-1,1):
        for i in range(2): b.box((w+.1,h/2-.01,.06),at(0,top-h/4-i*h/2,z*d/2),'bois',WOOD,jit=.15)
    for x in(-1,1):
        for i in range(2): b.box((.06,h/2-.01,d),at(x*w/2,top-h/4-i*h/2,0),'bois',WOOD,jit=.15)
def soil(b,w,d,y,z=0,h=.8,wob=.05): b.box((w,h,d),at(0,y-h/2,z),'pierre',SOIL,bevel=.07,cut=.22,wob=wob,angle=60)
def farm():
    b=Building(); b.piece(core=True); soil(b,4.4,3.6,.12); bedframe(b,4.45,3.65,1.4,.20)
    for x in(-1,1):
        for z in(-1,1): b.beam((x*2.22,-1.3,z*1.82),(x*2.22,.42,z*1.82),.06,'bois',DARK,seg=10,cuts=2,wob=.02)
    for r in range(3): b.piece(); soil(b,4.0,.58,.25,-1.15+r*1.15,.25,.06)
    for r in range(3):
        for g in((0,1),(2,3,4)):
            b.piece()
            for c in g:
                x,z=-1.65+c*.82,-1.15+r*1.15; tuft(b,x,.20,z,R.uniform(.50,.66),9,LEAF if (r+c)%3 else (.56,.70,.24))
                if (r*5+c)%3==0: [b.ball((.085,.075,.085),at(x+R.uniform(-.2,.2),.30,z+R.uniform(-.18,.18)),'pierre',ORANGE,sub=2) for _ in range(2)]
    b.piece(); b.cyl(.27,.72,at(1.95,.42,-1.45),'tole',TEAL,seg=22,bevel=.02)
    for y in(.12,.42,.74): ring(b,.275,.018,at(1.95,y,-1.45),'tole',TEAL,n=22,k=6)
    b.tube([(1.95,.12,-1.45),(2.1,.30,-1.0),(2.1,.30,0),(2.1,.30,1.3)],.028,'acier',STEEL,seg=7)
    for z in(-.58,.58): b.tube([(2.1,.30,z),(1.0,.27,z),(-1.0,.27,z),(-1.95,.25,z)],.018,'acier',GUN,seg=6)
    # epouvantail
    b.piece(); b.beam((-1.95,.0,-1.5),(-1.95,1.75,-1.5),.04,'bois',WOOD,seg=8,cuts=3,wob=.02); b.beam((-2.4,1.32,-1.5),(-1.5,1.36,-1.5),.03,'bois',WOOD,seg=8); b.ball((.15,.17,.15),at(-1.95,1.80,-1.5),'toile',OCHRE,wob=.12); b.cyl(.26,.025,at(-1.95,1.90,-1.5),'toile',CREAM,seg=18); b.cyl(.15,.16,at(-1.95,1.98,-1.5),'toile',CREAM,seg=16,r2=.11)
    b.sheet(lambda u,v:(-1.95+(u-.5)*(.86-.35*v),1.38-v*.62+.02*math.sin(u*17)*v,-1.44+.05*math.sin(u*math.pi)+.03*math.sin(u*14)*v),16,8,'toile',RED,size=(.8,.6),thick=.015)
    return b
def field():
    b=Building(); b.piece(core=True); soil(b,4.4,3.7,.30,0,.95); bedframe(b,4.5,3.76,1.6,.40)
    for z in(-1.15,0,1.15): b.piece(); soil(b,4.0,.72,.44,z,.30,.05)
    b.piece()
    for x in(-1,1):
        for z in(-1,0,1): b.beam((x*2.28,-1.3,z*1.9),(x*2.28,.98,z*1.9),.055,'bois',DARK,seg=10,cuts=2,wob=.03)
    b.piece()
    for x in(-2.28,2.28):
        for z in(-.95,.95): b.tube([(x,.90,z-.95),(x,.78,z),(x,.90,z+.95)],.012,'toile',PALE,seg=5)
    b.tube([(-2.28,.90,-1.9),(-1.1,.74,-1.9),(0,.80,-1.9),(1.1,.74,-1.9),(2.28,.90,-1.9)],.012,'toile',PALE,seg=5)
    b.piece()
    for z in(-.58,.58): b.sheet(lambda u,v:((u-.5)*4.1,.40-.06*math.sin(v*math.pi),z+(v-.5)*.20),8,6,'bois',PALE,size=(4,.2),thick=.02); b.box((3.95,.01,.12),at(0,.375,z),'cristal',(1,1,1),bevel=0)
    b.piece(); b.box((.42,.26,.035),at(1.9,.98,1.96)@rx(-.12),'bois',PALE); b.beam((1.9,.2,1.93),(1.9,1.0,1.93),.028,'bois',DARK,seg=8); tuft(b,1.9,.90,1.985,.16,5,LEAF,.6,.03)
    return b
def kitchen():
    b=Building(); floor(b,3.0,2.4,10)
    for x in(-.75,.75): b.piece(); wavy(b,1.50,1.75,at(x,.15,-1.14),RUST if x<0 else (.60,.62,.62),7)
    for x in(-1.42,1.42): b.piece(); b.beam((x,.1,-1.08),(x,2.30,-1.08),.06,'bois',WOOD,cuts=4,wob=.02); b.beam((x,.1,.35),(x,2.05,.35),.05,'bois',WOOD,cuts=4,wob=.02)
    b.piece(); b.beam((-1.5,2.28,-1.08),(1.5,2.28,-1.08),.045,'bois',DARK); b.beam((-1.5,2.0,.35),(1.5,2.0,.35),.04,'bois',DARK)
    awning(b,3.2,-1.2,.45,2.38,2.08,OCHRE,CREAM)
    b.piece(); m=at(-.60,.16,-.68); b.box((1.55,.72,.62),m@at(0,.36,0),'bois',WOOD); b.box((1.68,.07,.76),m@at(0,.75,0),'pierre',SAND,bevel=.015)
    for x in(-.39,.39): b.box((.70,.56,.03),m@at(x,.36,.32),'bois',PALE); b.ball((.03,.03,.03),m@at(x*.35,.40,.35),'acier',STEEL,sub=1)
    b.piece(); m=at(-.60,.945,-.62); b.box((.46,.035,.30),m@at(-.25,.02,0)@ry(.15),'bois',PALE); b.box((.22,.012,.045),m@at(-.22,.045,.03)@ry(.6),'acier',STEEL,bevel=.003); b.cyl(.018,.11,m@at(-.36,.05,.12)@ry(.6)@rz(math.pi/2),'bois',DARK,seg=8)
    for x,z,t in((.12,-.06,ORANGE),(.28,.06,OCHRE),(.22,-.16,RED)): b.ball((.085,.075,.085),m@at(x,.065,z),'pierre',t,sub=2)
    lathe(b,((.0,.0),(.07,.0),(.13,.09),(.14,.10)),m@at(.50,0,.05),'pierre',TEAL)
    b.piece(); m=at(.86,.15,-.66)
    for r in range(4):
        for k in range(4):
            if r<3 and k in(1,2): continue
            b.box((.215,.19,.72),m@at(-.33+k*.22+(.0 if r%2 else .01),.10+r*.20,0),'pierre',BRICK,bevel=.02,cut=.3,jit=.14)
    b.box((.96,.07,.80),m@at(0,.83,0),'pierre',BASALT,bevel=.02); b.box((.42,.50,.50),m@at(0,.28,.02),'pierre',(.12,.10,.10),bevel=0); [b.ball((.09,.06,.07),m@at(-.12+k*.08,.06,.27),'lueur' if k%2 else 'pierre',(.2,.15,.13),sub=1,wob=.3) for k in range(4)]
    for k,(x,r) in enumerate(((-.12,.13),(.14,.09),(0,.10))): b.sheet(lambda u,v:(x+.86+math.cos(u*TAU)*r*math.sin(min(1,v+.15)*math.pi)*.6,.19+v*.34,-.36+math.sin(u*TAU)*r*.4*math.sin(min(1,v+.15)*math.pi)),10,8,'feu',(1,1,1),thick=.002,wrap=True)
    b.piece(); lathe(b,((.0,.0),(.20,.0),(.24,.06),(.24,.26),(.26,.27)),at(.80,1.02,-.62),'acier',GUN); b.cyl(.23,.01,at(.80,1.23,-.62),'toile',(.78,.36,.14),seg=18,bevel=0); b.beam((.80,1.2,-.62),(.98,1.52,-.50),.014,'bois',PALE,seg=6)
    b.piece(); b.cyl(.10,1.75,at(1.20,1.85,-.92),'acier',STEEL,seg=16,cuts=3); [ring(b,.105,.014,at(1.20,y,-.92),'acier',GUN,n=16,k=5) for y in(1.3,1.9,2.45)]; b.cyl(.19,.12,at(1.20,2.84,-.92),'acier',GUN,seg=16,r2=.03)
    b.piece(); b.box((1.5,.04,.22),at(-.62,1.48,-1.0),'bois',WOOD); [b.beam((x,1.32,-1.08),(x,1.47,-.92),.014,'acier',GUN,seg=6) for x in(-1.2,-.05)]
    for k in range(5): h=R.uniform(.13,.2); b.cyl(.055,h,at(-1.2+k*.27,1.50+h/2,-1.0),'pierre',(TEAL,OCHRE,CREAM,RED,GREEN)[k],seg=12); b.cyl(.048,.025,at(-1.2+k*.27,1.51+h,-1.0),'bois',PALE,seg=10)
    for k in range(3): b.cyl(.09+.015*k,.03,at(-.98+k*.36,1.20,-1.06)@rx(math.pi/2),'acier',GUN,seg=16); b.box((.022,.16,.012),at(-.98+k*.36,1.36,-1.06),'acier',GUN,bevel=0)
    b.piece(); barrel(b,.28,.70,at(-1.12,.16,.62),TEAL); b.piece(); sack(b,at(-.45,.16,.80)@ry(.6),CREAM); b.ball((.12,.11,.12),at(-.12,.26,.72),'pierre',ORANGE,sub=2,wob=.1)
    return b
def medbay():
    b=Building(); floor(b,3.2,2.8,11); top=2.35
    def slope(s): return lambda u,v:(s*(.02+v*1.62),top-v*1.75-.10*math.sin(v*math.pi)*(1-abs(2*u-1)**6)+.012*math.sin(u*19+v*4),-1.36+u*2.36)
    for s in(-1,1): b.piece(); f=slope(s); b.sheet(f,24,14,'toile',LINEN,size=(2.36,2.1),thick=.02); g=lambda c0,c1,e0,e1:(lambda u,v:(lambda p:(p[0]+s*.022,p[1]+.022,p[2]))(f(c0+(c1-c0)*u,e0+(e1-e0)*v))); b.sheet(g(.36,.64,.41,.55),8,4,'toile',RED,size=(.6,.3),thick=.012); b.sheet(g(.44,.56,.31,.65),4,8,'toile',RED,size=(.3,.6),thick=.013)
    b.piece(); b.sheet(lambda u,v:((u-.5)*3.1*(1-v)+.0,.62+v*1.70,-1.35-.03*math.sin(u*20)*(1-v)),16,10,'toile',CREAM,size=(3,1.7),thick=.015); b.box((3.0,.5,.04),at(0,.40,-1.34),'toile',CREAM,bevel=.01)
    b.piece(); b.beam((0,top-.04,-1.5),(0,top-.02,1.12),.045,'bois',WOOD,cuts=4,wob=.02)
    for z in(-1.38,.98):
        for s in(-1,1): b.beam((s*1.52,.12,z),(-s*.12,top+.16,z),.045,'bois',WOOD,cuts=4,wob=.02)
    for s in(-1,1): b.tube([(s*.1,top+.05,1.0),(s*.8,1.2,1.35),(s*1.35,.18,1.36)],.010,'toile',PALE,seg=5)
    # lit de soin
    b.piece()
    for x in(-1,1): b.box((.04,.05,1.95),at(x*.42,.52,.0),'acier',STEEL); [b.cyl(.022,.40,at(x*.42,.34,z),'acier',STEEL,seg=8) for z in(-.92,.92)]; b.tube([(x*.42,.52,-.96),(x*.42,.95,-.99),(0,1.0,-1.0)],.02,'acier',STEEL,seg=6)
    b.box((.82,.14,1.88),at(0,.61,0),'toile',LINEN,bevel=.045,cut=.3,wob=.01); b.box((.56,.10,.32),at(0,.72,-.72),'toile',LINEN,bevel=.045,cut=.12,wob=.015); b.sheet(lambda u,v:((lambda q,e:(math.copysign(min(abs(q),.44),q),.70-e+.01*math.sin(v*13+q*5),-.25+v*1.15))((u-.5)*1.2,max(0,abs((u-.5)*1.2)-.42))),20,14,'toile',TEAL,size=(1.2,1.1),thick=.02)
    b.piece(); b.cyl(.016,1.4,at(.56,.87,-.75),'acier',STEEL,seg=8); [b.beam((.56,.19,-.75),(.56+math.cos(a)*.2,.17,-.75+math.sin(a)*.2),.014,'acier',STEEL,seg=6) for a in(0,2.1,4.2)]; b.box((.15,.22,.05),at(.56,1.42,-.72),'cristal',(1,1,1),bevel=.02); b.tube([(.56,1.30,-.72),(.54,1.0,-.6),(.45,.74,-.4)],.008,'toile',LINEN,seg=5)
    b.piece(); b.box((.62,.40,.40),at(-.95,.36,-.70),'tole',HULL,bevel=.03); b.box((.64,.05,.42),at(-.95,.55,-.70),'acier',STEEL); cross(b,at(-.95,.36,-.495),.38,'tole'); lantern(b,at(-1.05,.58,-.72)); [b.cyl(.03,.12,at(-.86+k*.08,.64,-.66),'pierre',(TEAL,RED,OCHRE)[k],seg=8) for k in range(3)]
    b.piece(); b.beam((1.45,.1,1.25),(1.45,1.75,1.25),.035,'bois',WOOD,seg=8,cuts=3); b.box((.56,.56,.04),at(1.45,1.62,1.28),'bois',CREAM); cross(b,at(1.45,1.62,1.305),.62,'tole')
    return b
def gear(b,r,m,tint): b.cyl(r,.07,m,'acier',tint,seg=20); [b.box((.09,.065,.09),m@ry(k*TAU/10)@at(r+.02,0,0),'acier',tint) for k in range(10)]; b.cyl(r*.35,.10,m,'acier',GUN,seg=12)
def workshop():
    b=Building(); floor(b,3.4,2.6,10)
    for i,(x,t,s) in enumerate(((-1.13,(.80,.80,.78),ORANGE),(0,(.74,.50,.34),None),(1.13,HULL,ORANGE))): b.piece(); hull(b,1.12,1.80+.06*i,at(x,.15,-1.22),t,False,s)
    for x in(-1.6,1.6): b.piece(); b.beam((x,.1,1.1),(x,2.25,1.1),.065,'bois',WOOD,cuts=4,wob=.02); b.beam((x,.1,-1.1),(x,2.42,-1.1),.065,'bois',WOOD,cuts=4,wob=.02); b.beam((x,2.42,-1.2),(x,2.20,1.2),.05,'bois',DARK)
    for x in(-.93,.93): b.piece(); b.sheet(lambda u,v:(x+(u-.5)*1.9,2.50-v*.17+.03*math.sin(u*9*TAU),-1.35+v*1.6),54,3,'tole',(.62,.64,.66) if x<0 else RUST,size=(1.9,1.6),thick=.012)
    # panneau d'outils
    b.piece(); b.box((1.25,.75,.03),at(-.55,1.42,-1.13),'bois',PALE); z=-1.10
    b.box((.03,.34,.02),at(-1.02,1.42,z),'bois',DARK); b.box((.16,.07,.05),at(-1.02,1.60,z),'acier',GUN); b.box((.035,.36,.02),at(-.78,1.42,z)@rz(.1),'acier',STEEL); ring(b,.05,.018,at(-.80,1.62,z)@rx(math.pi/2),'acier',STEEL,n=12,k=6)
    b.box((.40,.09,.012),at(-.40,1.55,z)@rz(-.12),'acier',STEEL,bevel=.002); b.box((.12,.13,.03),at(-.62,1.58,z),'bois',ORANGE); [b.box((.022,.20-.02*k,.018),at(-.30+k*.07,1.27,z),'acier',STEEL) for k in range(4)]; gear(b,.10,at(-.62,1.27,z)@rx(math.pi/2),GUN)
    b.piece(); m=at(-.40,.16,.05); b.box((2.1,.09,.80),m@at(0,.80,0),'bois',WOOD); b.box((2.0,.05,.62),m@at(0,.22,0),'bois',DARK); [b.box((.11,.78,.11),m@at(x*.95,.39,z*.31),'bois',DARK) for x in(-1,1) for z in(-1,1)]; crate(b,.42,.30,.40,m@at(-.55,.25,0)); b.box((.50,.24,.32),m@at(.30,.37,0),'tole',RED,bevel=.03); b.tube([m@V((.15,.50,0)),m@V((.2,.58,0)),m@V((.4,.58,0)),m@V((.45,.50,0))],.014,'acier',STEEL,seg=6)
    # etau et fusil en montage
    b.piece(); m=at(-1.15,1.005,.22); b.box((.16,.12,.24),m@at(0,.06,0),'acier',GUN,bevel=.02); b.box((.18,.12,.06),m@at(0,.17,.10),'acier',GUN); b.box((.18,.12,.06),m@at(0,.17,-.04),'acier',GUN); b.cyl(.016,.34,m@at(0,.10,.22)@rx(math.pi/2),'acier',STEEL,seg=8); b.cyl(.010,.22,m@at(0,.10,.38)@rz(math.pi/2),'acier',STEEL,seg=6)
    m=at(-.25,1.03,.05)@ry(.18); b.box((.44,.10,.08),m@at(0,.04,0),'tole',HULL,bevel=.02); b.cyl(.024,.40,m@at(.40,.05,0)@rz(math.pi/2),'acier',GUN,seg=10); b.box((.20,.07,.06),m@at(-.30,.02,0),'bois',DARK); b.cyl(.032,.16,m@at(.05,.11,0)@rz(math.pi/2),'cristal',(1,1,1),seg=10,bevel=0); gear(b,.07,at(.36,1.04,.22),STEEL)
    # meule
    b.piece(); m=at(1.18,.16,.25); [b.beam(m@V((x*.20,0,z*.25)),m@V((x*.15,.60,0)),.028,'bois',WOOD,seg=8) for x in(-1,1) for z in(-1,1)]; b.box((.42,.10,.24),m@at(0,.28,0),'bois',DARK)
    b.piece(move='meule',pivot=(1.18,.80,.25)); b.cyl(.30,.11,at(1.18,.80,.25)@rz(math.pi/2),'pierre',SAND,seg=26,bevel=.015); b.cyl(.025,.50,at(1.18,.80,.25)@rz(math.pi/2),'acier',STEEL,seg=8); b.box((.03,.18,.03),at(1.42,.72,.25),'acier',GUN); b.cyl(.02,.10,at(1.47,.64,.25)@rz(math.pi/2),'bois',PALE,seg=8)
    b.piece(); [b.box((R.uniform(.2,.4),.03,R.uniform(.15,.3)),at(1.20+R.uniform(-.2,.2),.18+k*.05,-.72+R.uniform(-.12,.12))@ry(R.random()*3)@rx(R.uniform(-.2,.2)),'tole' if k%2 else 'acier',(ORANGE,STEEL,RUST,HULL,TEAL)[k]) for k in range(5)]; gear(b,.20,at(1.15,.46,-.70)@rx(.25),RUST)
    b.piece(); b.tube([(.4,2.36,-.2),(.4,1.95,-.2)],.008,'acier',GUN,smooth=False,seg=5); b.cyl(.16,.12,at(.4,1.92,-.2),'tole',TEAL,seg=16,r2=.05); b.ball((.06,.06,.06),at(.4,1.85,-.2),'lueur',(1,1,1),sub=2)
    return b
def lab():
    b=Building(); floor(b,3.4,2.6,10)
    b.piece()
    for i in range(8): b.box((.42,1.78+R.uniform(-.05,.05),.05),at(-1.49+i*.426,1.05,-1.22),'bois',WOOD if i%3 else (.62,.74,.70),jit=.15)
    for y in(.45,1.6): b.box((3.35,.09,.05),at(0,y,-1.17),'bois',DARK)
    for x in(-1.6,1.6): b.piece(); b.beam((x,.1,1.1),(x,2.20,1.1),.06,'bois',WOOD,cuts=4,wob=.02); b.beam((x,.1,-1.14),(x,2.42,-1.14),.06,'bois',WOOD,cuts=4,wob=.02); b.beam((x,2.40,-1.2),(x,2.16,1.2),.045,'bois',DARK)
    b.piece(); b.beam((-1.7,2.42,-1.14),(1.7,2.42,-1.14),.045,'bois',DARK); b.beam((-1.65,2.23,.42),(1.65,2.23,.42),.035,'bois',DARK)
    awning(b,3.7,-1.32,.55,2.52,2.30,TEAL,CREAM)
    # carte et croquis epingles
    b.piece(); b.box((1.0,.68,.012),at(-.75,1.32,-1.135),'toile',CREAM,bevel=.002); b.sheet(lambda u,v:(-.75+math.cos(u*TAU)*(.10+.03*math.sin(u*TAU*3))*(.8+v*.2),1.34+math.sin(u*TAU)*.13*(.8+v*.2),-1.125),20,1,'toile',TEAL,thick=.003,wrap=True); b.tube([(-1.15,1.15,-1.125),(-.95,1.30,-1.125),(-.7,1.2,-1.125),(-.45,1.45,-1.125)],.007,'toile',RED,seg=4)
    for x,y,r in((.02,1.42,.08),(.24,1.30,-.1),(.05,1.14,.03)): b.box((.18,.23,.008),at(x,y,-1.135)@rz(r),'toile',LINEN,bevel=.001)
    b.piece(); m=at(-.35,.16,.10); b.box((2.2,.07,.90),m@at(0,.77,0),'bois',PALE); [b.box((.09,.76,.09),m@at(x*1.0,.38,z*.36),'bois',DARK) for x in(-1,1) for z in(-1,1)]; b.box((.55,.44,.72),m@at(.74,.52,0),'bois',WOOD); [b.box((.46,.11,.02),m@at(.74,.38+k*.14,.37),'bois',PALE) for k in range(3)]
    # microscope
    b.piece(); m=at(-1.0,.965,.15)@ry(.4); b.box((.26,.04,.32),m@at(0,.02,0),'acier',GUN,bevel=.012); b.tube([m@V((0,.04,-.11)),m@V((0,.22,-.15)),m@V((0,.36,-.10))],.03,'tole',HULL,seg=8); b.cyl(.075,.02,m@at(0,.15,.03),'acier',STEEL,seg=14); b.cyl(.038,.26,m@at(0,.36,-.02)@rx(-.35),'acier',STEEL,seg=12); b.cyl(.046,.05,m@at(0,.49,-.066)@rx(-.35),'acier',GUN,seg=12); b.cyl(.022,.08,m@at(0,.21,.034)@rx(-.35),'acier',GUN,seg=10)
    b.piece(); book(b,at(-.45,.965,.30)@ry(.3),RED); book(b,at(-.44,1.01,.30)@ry(-.1),TEAL); book(b,at(-.46,1.055,.29)@ry(.5),OCHRE); b.box((.30,.006,.22),at(-.55,.968,-.10)@ry(-.2),'toile',LINEN,bevel=0); b.cyl(.008,.17,at(-.50,.98,-.08)@ry(.7)@rz(math.pi/2),'tole',RED,seg=6,bevel=0)
    # specimen et fioles
    b.piece(); b.cyl(.17,.05,at(.30,.99,.10),'bois',DARK,seg=18); [b.ball((.045,.13,.045),at(.30+dx,1.10,.10+dz)@rz(dx*-3),'cristal',(1,1,1),sub=1,flat=True) for dx,dz in((0,0),(.07,.03),(-.06,.04))]; b.box((.34,.03,.10),at(.0,1.06,-.18),'bois',PALE); [b.cyl(.022,.17,at(-.12+k*.08,1.06,-.18),'cristal' if k%2 else 'lueur',(1,1,1),seg=8,bevel=0) for k in range(4)]; lantern(b,at(.62,.965,-.15))
    # etagere de plantes
    b.piece(); [b.box((.05,1.35,.42),at(1.28,.83,z),'bois',WOOD) if False else b.box((.50,.04,1.0),at(1.30,y,-.55),'bois',PALE) for z,y in((0,.45),(0,.88),(0,1.31))]; [b.box((.05,1.35,.05),at(1.30+dx,.83,-.55+dz),'bois',DARK) for dx in(-.22,.22) for dz in(-.47,.47)]
    b.piece(); 
    for y,z,k in((.47,-.8,0),(.47,-.35,1),(.90,-.75,2),(.90,-.32,3),(1.33,-.82,1),(1.33,-.32,0)): pot(b,at(1.30,y,z),(RUST,TEAL,SAND,BRICK)[k]); tuft(b,1.30,y+.18,z,(.22 if y<1.2 else .42),6,(LEAF,(.36,.62,.52),(.62,.70,.28),(.52,.40,.66))[k],.7,.035)
    b.piece(); b.cyl(.19,.07,at(-.40,.62,.92),'bois',PALE,seg=18,bevel=.015); [b.beam((-.40+math.cos(a)*.18,.16,.92+math.sin(a)*.18),(-.40+math.cos(a)*.10,.60,.92+math.sin(a)*.10),.02,'bois',DARK,seg=6) for a in(.5,2.6,4.7)]
    return b
def room():
    b=Building(); floor(b,3.0,3.0,11)
    for i,(x,t,p,s) in enumerate(((-.98,HULL,False,TEAL),(0,(.80,.80,.78),True,None),(.98,HULL,False,TEAL))): b.piece(); hull(b,.97,1.95+.05*(i%2),at(x,.15,-1.42),t,p,s)
    for z,t in((-.86,(.78,.78,.76)),(.18,(.74,.50,.34))): b.piece(); hull(b,1.03,1.88,at(-1.42,.15,z)@ry(math.pi/2),t)
    b.piece(); [b.box((.045,.20,2.75),at(1.43,.28+i*.215,-.03),'bois',WOOD,jit=.16) for i in range(4)]; [b.box((.05,.86,.09),at(1.385,.58,z),'bois',DARK) for z in(-.9,.0,.9)]
    for x in(-1.43,1.43): b.piece(); b.beam((x,.02,1.40),(x,2.15,1.40),.07,'bois',WOOD,cuts=4,wob=.02); b.beam((x,.02,-1.42),(x,2.40,-1.42),.07,'bois',WOOD,cuts=4,wob=.02); b.beam((x,2.38,-1.5),(x,2.12,1.5),.045,'bois',DARK)
    b.piece(); b.beam((-1.6,2.38,-1.42),(1.6,2.38,-1.42),.05,'bois',WOOD); b.beam((-1.5,2.20,-.12),(1.5,2.20,-.12),.035,'bois',DARK)
    awning(b,3.3,-1.6,.02,2.48,2.27,RED,CREAM)
    b.piece(); 
    n=len(b.pieces[-1]['tris']); bed(b,-.75,-.3,(.42,.62,.42)); b.pieces[-1]['tris']=[(mt,ti,[(p+V((0,.05,0)),*r) for p,*r in tr]) for mt,ti,tr in b.pieces[-1]['tris']]
    b.piece(); b.sheet(lambda u,v:(.50+math.cos(-u*TAU)*.82*v,.172+.004*math.sin(u*30),.55+math.sin(-u*TAU)*.82*v),36,5,'toile',RED,size=(3,.8),thick=.018,wrap=True)
    for r in(.36,.62): b.sheet(lambda u,v:(.50+math.cos(-u*TAU)*(r+.09*v),.186,.55+math.sin(-u*TAU)*(r+.09*v)),36,1,'toile',CREAM,size=(3,.1),thick=.006,wrap=True)
    b.piece(); crate(b,.48,.50,.46,at(.10,.16,-1.05)); lantern(b,at(.02,.69,-1.05)); book(b,at(.20,.69,-.98)@ry(.4),OCHRE)
    b.piece(); b.box((.95,.04,.20),at(.90,1.30,-1.27),'bois',PALE); [b.beam((x,1.14,-1.37),(x,1.28,-1.2),.012,'acier',GUN,seg=6) for x in(.55,1.25)]
    for k in range(5): h=R.uniform(.19,.27); b.box((.05,h,.15),at(.52+k*.062,1.32+h/2,-1.27),'toile',(RED,TEAL,OCHRE,GREEN,CREAM)[k],bevel=.004)
    pot(b,at(1.12,1.32,-1.27),SAND); tuft(b,1.12,1.50,-1.27,.26,7,LEAF,.8,.03)
    b.piece(); m=at(.98,.16,-.62); b.box((.62,.36,.42),m@at(0,.18,0),'tole',TEAL,bevel=.03); b.box((.65,.10,.45),m@at(0,.40,0),'tole',TEAL,bevel=.03); [b.box((.05,.46,.47),m@at(x,.23,0),'acier',GUN) for x in(-.2,.2)]
    return b
def parasol(b,y,r,h,n=8):
    for s in range(2):
        b.piece() if s==0 else None
        for k in range(s,n,2):
            def f(u,v): a=-(k+u)/n*TAU; sag=math.sin(u*math.pi)*v; q=r*v*(1-.06*sag); return (q*math.cos(a),y+h*(1-v**1.25)-.06*sag-(.10*max(0,(v-.9)/.1)),q*math.sin(a))
            b.sheet(f,8,10,'toile',RED if s==0 else CREAM,size=(1.0,r),thick=.014)
    for k in range(n): a=k/n*TAU; b.beam((0,y+h-.03,0),(math.cos(a)*r*.98,y-.02,math.sin(a)*r*.98),.013,'bois',DARK,seg=5)
def table():
    b=Building(); b.piece(core=True)
    for i in range(5): b.box((2.35+R.uniform(-.04,.04),.07,.215),at(0,.80,-.46+i*.23),'bois',WOOD,bevel=.014,jit=.16)
    for x in(-.85,.85): b.box((.10,.08,1.0),at(x,.725,0),'bois',DARK); [b.beam((x,-.45,s*.52),(x,.72,s*.22),.05,'bois',DARK,seg=10,cuts=2) for s in(-1,1)]; b.box((.07,.09,.80),at(x,.26,0),'bois',DARK)
    b.box((1.7,.08,.07),at(0,.26,0),'bois',DARK)
    for i,(x,z) in enumerate(((-.6,-.98),(.6,-.98),(-.6,.98),(.6,.98))): b.piece(); b.cyl(.25,.86,at(x,.03,z)@ry(i),'bois',WOOD,seg=18,wob=.03,cuts=3,r2=.23); b.ball((.25,.075,.25),at(x,.49,z),'toile',(RED,TEAL,OCHRE,CREAM)[i],wob=.08,flatten=-.04)
    b.piece()
    for i,(x,z) in enumerate(((-.6,-.32),(.6,-.32),(-.6,.32),(.6,.32))): lathe(b,((.0,.0),(.07,.0),(.13,.07),(.145,.10)),at(x,.84,z),'pierre',(SAND,TEAL)[i%2]); b.cyl(.115,.01,at(x,.90,z),'toile',(.80,.42,.16),seg=14,bevel=0); b.beam((x+.18,.845,z-.08),(x+.20,.845,z+.10),.010,'bois',PALE,seg=5)
    lathe(b,((.0,.0),(.09,.0),(.12,.10),(.08,.20),(.05,.25),(.07,.29)),at(.24,.84,.05),'pierre',TEAL); b.tube([(.30,1.08,.05),(.40,1.05,.05),(.38,.95,.05),(.34,.93,.05)],.014,'pierre',TEAL,seg=6)
    b.box((.40,.03,.24),at(-.18,.855,.08)@ry(.2),'bois',PALE); [b.ball((.11,.07,.07),at(-.26+k*.14,.91,.08)@ry(.6),'pierre',(.86,.60,.34),sub=2,wob=.1) for k in range(2)]
    b.piece(); b.beam((0,-.4,0),(0,3.02,0),.045,'bois',WOOD,cuts=5,wob=.015); b.ball((.06,.06,.06),at(0,3.06,0),'bois',DARK,sub=2); b.cyl(.09,.05,at(0,2.42,0),'bois',DARK,seg=12)
    parasol(b,2.45,1.45,.52)
    return b
def leisure():
    b=Building(); b.piece(core=True); b.cyl(1.80,.95,at(0,-.36,0),'pierre',SAND,seg=44,bevel=.03)
    for i in range(16): z=-1.68+i*.224; w=2*math.sqrt(max(.05,1.78**2-(abs(z)+.09)**2)); b.box((w,.05,.21),at(0,.135,z),'bois',WOOD,jit=.15,bevel=.01)
    b.piece(); b.sheet(lambda u,v:(math.cos(-u*TAU)*1.42*v,.172+.004*math.sin(u*40),math.sin(-u*TAU)*1.42*v),44,6,'toile',RED,size=(5,1.4),thick=.016,wrap=True)
    for r,t in((1.18,CREAM),(.80,TEAL)): b.sheet(lambda u,v:(math.cos(-u*TAU)*(r+.12*v),.186,math.sin(-u*TAU)*(r+.12*v)),44,1,'toile',t,size=(5,.12),thick=.006,wrap=True)
    b.piece(); b.box((.98,.07,.98),at(0,.50,0),'bois',WOOD,bevel=.015); [b.box((.09,.30,.09),at(x*.40,.33,z*.40),'bois',DARK) for x in(-1,1) for z in(-1,1)]
    for i in range(36): x,z=(i%6)*.13-.325,(i//6)*.13-.325; b.box((.128,.02,.128),at(x,.545,z),'pierre',BASALT if (i%6+i//6)%2 else SAND,bevel=.003,jit=.05)
    for x,z,t in((-.325,.065,0),(.065,-.325,0),(.195,.195,0),(-.065,.325,1),(.325,-.065,1),(-.195,-.195,1)): lathe(b,((.0,.0),(.045,.0),(.022,.05),(.022,.09),(.036,.11),(.0,.15)),at(x,.555,z),'cristal' if t else 'pierre',(1,1,1) if t else RUST,n=10,thick=.004)
    for i,t in enumerate((RED,OCHRE,TEAL,CREAM)): a=.35+i*TAU/4+.4; b.piece(); b.ball((.33,.12,.33),at(math.cos(a)*1.12,.29,math.sin(a)*1.12)@ry(R.random()*3),'toile',t,wob=.10,flatten=-.09); b.ball((.03,.02,.03),at(math.cos(a)*1.12,.405,math.sin(a)*1.12),'bois',DARK,sub=1)
    b.piece(); m=at(.75,.16,-1.22); lathe(b,((.20,.0),(.30,.18),(.32,.34),(.28,.52)),m,'bois',RUST,n=22,thick=.02); b.cyl(.285,.025,m@at(0,.53,0),'toile',LINEN,seg=22); ring(b,.29,.018,m@at(0,.50,0),'toile',PALE,n=22,k=6)
    for k in range(8): a=k/8*TAU; b.tube([m@V((math.cos(a)*.30,.49,math.sin(a)*.30)),m@V((math.cos(a+.39)*.33,.30,math.sin(a+.39)*.33)),m@V((math.cos(a+.1)*.30,.12,math.sin(a+.1)*.30))],.008,'toile',PALE,seg=4)
    pts=[(-1.55,2.25,-.75),(0,2.30,-1.70),(1.55,2.25,-.75)]
    b.piece(); [b.beam((x,-.5,z),(x,y+.05,z),.045,'bois',WOOD,cuts=4,wob=.02) for x,y,z in pts]
    b.piece()
    for (x0,y0,z0),(x1,y1,z1) in zip(pts,pts[1:]):
        g=lambda t:(x0+(x1-x0)*t,y0+(y1-y0)*t-.34*math.sin(t*math.pi),z0+(z1-z0)*t); b.tube([g(t/6) for t in range(7)],.008,'acier',GUN,seg=4)
        for k in range(1,6): p=g(k/6); b.cyl(.022,.04,at(p[0],p[1]-.02,p[2]),'acier',GUN,seg=6,bevel=0); b.ball((.042,.055,.042),at(p[0],p[1]-.085,p[2]),'lueur',(1,1,1),sub=1)
    return b
def ingot(b,m,tint=STEEL): b.skin(lambda u,v:(lambda a,s:(math.copysign(min(abs(math.cos(a))*1.5,1),math.cos(a))*.15*s,v*.07,math.copysign(min(abs(math.sin(a))*1.5,1),math.sin(a))*.06*s))(-u*TAU,1-.22*v),16,2,'acier',tint,m=m,size=(.4,.1))
def furnace():
    """Four a metal : coupole de briques, bouche en feu, cheminee, soufflet, ferraille et lingots."""
    b=Building(); b.piece(core=True); b.cyl(1.55,.50,at(0,-.12,0),'pierre',BASALT,seg=22,bevel=.05,wob=.05)
    for k in range(11): a=k*TAU/11; b.box((.62,.16,.34),at(math.cos(a)*1.38,.14,math.sin(a)*1.38)@ry(math.pi/2-a),'pierre',SAND,bevel=.03,wob=.02,jit=.14)
    # coupole : rangs de briques qui se resserrent, ouverte devant (+Z)
    for lo,hi in((0,3),(3,6),(6,8)):
        b.piece()
        for r in range(lo,hi):
            y=.22+r*.19; rad=.86*math.sqrt(max(.06,1-(r/8.4)**2)); n=max(5,round(rad*TAU/.27))
            for k in range(n):
                a=(k+(r%2)*.5)*TAU/n
                if r<4 and abs((a-math.pi/2+math.pi)%TAU-math.pi)<(.44-.03*r)/max(rad,.3): continue
                b.box((rad*TAU/n-.012,.18,.26),at(math.cos(a)*rad*.94-.0,y,math.sin(a)*rad*.94-.12)@ry(math.pi/2-a)@rx(-r*.085),'pierre',BRICK if (k*7+r)%5 else (.62,.36,.26),bevel=.02,jit=.13)
    b.piece(); b.ball((.70,1.25,.70),at(0,.25,-.12),'pierre',(.10,.08,.08),sub=3,flatten=0.)
    b.box((1.10,.17,.34),at(0,1.03,.68),'pierre',SAND,bevel=.03); [b.box((.18,.84,.32),at(x*.46,.58,.70),'pierre',SAND,bevel=.03) for x in(-1,1)]; b.box((.86,.05,.30),at(0,.21,.78),'acier',GUN)
    b.piece(); [b.ball((.10,.07,.09),at(-.27+k*.09,.28,.62+.05*(k%2)),'lueur' if k%2 else 'pierre',(.2,.15,.13),sub=1,wob=.3) for k in range(7)]
    for x,r,h in((-.18,.15,.42),(.16,.13,.36),(0,.18,.56)): b.sheet(lambda u,v:(x+math.cos(u*TAU)*r*math.sin(min(1,v+.15)*math.pi)*.7,.29+v*h,.60+math.sin(u*TAU)*r*.4*math.sin(min(1,v+.15)*math.pi)),10,8,'feu',(1,1,1),thick=.002,wrap=True)
    b.piece(); b.cyl(.21,1.15,at(0,2.22,-.18),'tole',RUST,seg=18,cuts=3); [ring(b,.215,.018,at(0,y,-.18),'acier',GUN,n=18,k=5) for y in(1.75,2.25,2.72)]; b.cyl(.32,.16,at(0,2.98,-.18),'tole',GUN,seg=18,r2=.05); [b.cyl(.012,.14,at(math.cos(a)*.17,2.85,-.18+math.sin(a)*.17),'acier',STEEL,seg=6) for a in(0,2.1,4.2)]
    # soufflet
    b.piece(); m=at(-1.12,.22,.10)@ry(-.35); [b.box((.62,.04,.40),m@at(0,.28+s*.13,0)@rz(s*.16),'bois',WOOD) for s in(-1,1)]; b.ball((.27,.12,.18),m@at(.0,.28,0),'toile',RED,sub=3,wob=.12); b.beam(m@V((.28,.28,0)),m@V((.56,.22,-.05)),.035,'acier',GUN,seg=8); b.beam(m@V((-.30,.46,0)),m@V((-.62,.60,0)),.022,'bois',PALE,seg=8); [b.beam(m@V((x,0,z)),m@V((x,.16,z)),.03,'bois',DARK,seg=6) for x in(-.2,.2) for z in(-.14,.14)]
    # lingots et ferraille
    b.piece(); [ingot(b,at(1.10+(k%2)*.02,.23+y*.075,.62-k*.14+y*.07)@ry(.12),STEEL if (k+y)%3 else (.72,.76,.82)) for y in range(3) for k in range(3-y)]; ingot(b,at(1.02,.23,.98)@ry(1.0))
    b.piece(); [b.box((R.uniform(.2,.4),.03,R.uniform(.15,.3)),at(1.12+R.uniform(-.16,.12),.25+k*.055,-.62+R.uniform(-.14,.14))@ry(R.random()*3)@rx(R.uniform(-.25,.25)),'tole' if k%2 else 'acier',(ORANGE,STEEL,RUST,HULL,TEAL,GUN)[k]) for k in range(6)]; gear(b,.17,at(1.06,.60,-.60)@rx(.3),RUST)
    return b
def chip(b,m,s=1.):
    b.box((.17*s,.03,.17*s),m@at(0,.02,0),'acier',GUN,bevel=.005); b.box((.09*s,.02,.09*s),m@at(0,.043,0),'cristal',(1,1,1),bevel=.004)
    for k in range(4):
        for x,z in((-.10,(k-1.5)*.038),(.10,(k-1.5)*.038),((k-1.5)*.038,-.10),((k-1.5)*.038,.10)): b.box((.035*s,.008,.012) if abs(x)==.10 else (.012,.008,.035*s),m@at(x*s,.012,z*s),'acier',STEEL,bevel=0)
def bench():
    """Etabli electronique : plan de travail, fer a souder, bras, loupe, ecran et tiroirs a composants."""
    b=Building(); floor(b,3.0,2.4,10)
    for x,t,s in((-.74,HULL,TEAL),(.74,(.80,.80,.78),TEAL)): b.piece(); hull(b,1.46,1.72,at(x,.15,-1.12),t,False,s)
    for x in(-1.42,1.42): b.piece(); b.beam((x,.1,1.0),(x,2.12,1.0),.055,'bois',WOOD,cuts=4,wob=.02); b.beam((x,.1,-1.05),(x,2.36,-1.05),.055,'bois',WOOD,cuts=4,wob=.02); b.beam((x,2.34,-1.15),(x,2.08,1.15),.045,'bois',DARK)
    b.piece(); b.beam((-1.5,2.36,-1.05),(1.5,2.36,-1.05),.045,'bois',DARK); b.beam((-1.45,2.18,.30),(1.45,2.18,.30),.035,'bois',DARK)
    awning(b,3.2,-1.2,.40,2.46,2.24,TEAL,CREAM)
    b.piece(); m=at(-.10,.16,-.30); b.box((2.3,.07,.86),m@at(0,.80,0),'acier',STEEL,bevel=.015); [b.box((.08,.78,.08),m@at(x*1.05,.39,z*.34),'acier',GUN) for x in(-1,1) for z in(-1,1)]; b.box((.62,.52,.74),m@at(.72,.50,0),'tole',ORANGE,bevel=.02); [(b.box((.54,.13,.02),m@at(.72,.33+k*.16,.38),'tole',CREAM),b.box((.14,.02,.03),m@at(.72,.35+k*.16,.40),'acier',GUN)) for k in range(3)]
    # tapis de travail, carte, processeur et fer a souder
    b.piece(); m=at(-.45,.998,-.18); b.box((.78,.012,.52),m@at(0,.004,0),'toile',(.20,.42,.44),bevel=0); b.box((.38,.014,.27),m@at(-.12,.02,0)@ry(.12),'tole',GREEN,bevel=.003); chip(b,m@at(-.12,.024,0)@ry(.12),.8); [b.cyl(.014,.045,m@at(-.27+k*.055,.045,.09),'tole',(ORANGE,TEAL,RED)[k],seg=8) for k in range(3)]; chip(b,m@at(.24,.008,-.10)@ry(.5),.8)
    b.piece(); m=at(.16,.996,.0); b.cyl(.07,.03,m@at(0,.015,0),'acier',GUN,seg=14); b.tube([m@V((.06*math.cos(k*1.2),.03+k*.012,.06*math.sin(k*1.2))) for k in range(12)],.006,'acier',STEEL,seg=5); b.beam(m@V((-.02,.06,0)),m@V((.10,.30,.04)),.018,'tole',ORANGE,seg=8); b.tube([m@V((.10,.30,.04)),m@V((.22,.34,.0)),m@V((.30,.12,-.2)),m@V((.34,.0,-.34))],.010,'toile',GUN,seg=5)
    # ecran
    b.piece(); m=at(-1.02,.995,-.52)@ry(.35); b.box((.52,.38,.07),m@at(0,.30,0),'tole',HULL,bevel=.02); b.box((.44,.29,.012),m@at(0,.31,.038),'cristal',(1,1,1),bevel=.003); b.box((.07,.12,.05),m@at(0,.07,-.01),'acier',GUN); b.box((.26,.02,.18),m@at(0,.01,0),'acier',GUN)
    # bras articule avec loupe et lampe
    b.piece(); b.cyl(.06,.05,at(.42,1.015,-.58),'acier',GUN,seg=12); b.beam((.42,1.02,-.58),(.18,1.50,-.52),.016,'acier',STEEL,seg=8); b.ball((.03,.03,.03),at(.18,1.50,-.52),'acier',GUN,sub=1); b.beam((.18,1.50,-.52),(-.22,1.42,-.20),.016,'acier',STEEL,seg=8); ring(b,.12,.018,at(-.32,1.37,-.14)@rx(.35),'acier',GUN,n=18,k=6); b.cyl(.108,.012,at(-.32,1.37,-.14)@rx(.35),'lueur',(1,1,1),seg=18,bevel=0)
    # casiers a composants au mur
    b.piece(); b.box((1.16,.62,.16),at(.72,1.48,-1.0),'tole',(.62,.64,.66),bevel=.01)
    for i in range(5):
        for j in range(3): b.box((.195,.165,.05),at(.72+(i-2)*.22,1.48+(j-1)*.19,-.905),'tole',(ORANGE,CREAM,TEAL,HULL)[(i*2+j)%4],jit=.1); b.box((.07,.018,.02),at(.72+(i-2)*.22,1.50+(j-1)*.19,-.875),'acier',GUN,bevel=0)
    # bobines de cable, caisse de cristaux, tabouret
    b.piece(); [(b.cyl(.20,.03,at(1.16,.18+dy,.55),'bois',PALE,seg=18),b.cyl(.13,.17,at(1.16,.27,.55),'tole',RED,seg=16)) for dy in(0,.19)]; b.cyl(.15,.02,at(1.18,.40,.56),'bois',PALE,seg=16); b.cyl(.09,.14,at(1.18,.48,.56),'tole',TEAL,seg=14); b.cyl(.15,.02,at(1.18,.56,.56),'bois',PALE,seg=16)
    b.piece(); crate(b,.44,.28,.40,at(-1.12,.16,.62)); [b.ball((.06,.16,.06),at(-1.12+dx,.52,.62+dz)@rz(dx*-3),'cristal',(1,1,1),sub=1,flat=True) for dx,dz in((0,0),(.12,.06),(-.11,-.05),(.04,-.11))]
    b.piece(); b.cyl(.19,.07,at(-.40,.62,.55),'bois',PALE,seg=18,bevel=.015); [b.beam((-.40+math.cos(a)*.18,.16,.55+math.sin(a)*.18),(-.40+math.cos(a)*.10,.60,.55+math.sin(a)*.10),.02,'acier',GUN,seg=6) for a in(.5,2.6,4.7)]
    return b
def fence():
    """Cloture de fortune : pieux de recuperation, planches de travers, tole et barbele."""
    b=Building(); b.piece(core=True)
    for k,x in enumerate((-1.55,-.52,.52,1.55)): b.beam((x,-.8,0),(x+R.uniform(-.04,.04),1.22+(k%2)*.16,R.uniform(-.04,.04)),.075,'bois',WOOD,r2=.06,wob=.03,cuts=5,seg=12); b.ball((.20,.12,.18),at(x,.02,.02),'pierre',BASALT,wob=.35,sub=2,angle=32)
    for y,t in((.34,PALE),(.68,WOOD),(1.0,DARK)):
        for s in(-1,1): b.piece(); b.box((1.72,.15,.045),at(s*.86,y+R.uniform(-.03,.03),.09)@rz(R.uniform(-.05,.05)),'bois',t,bevel=.01,cut=.3,wob=.012)
    b.piece(); m=at(-.98,.16,.14)@rz(-.06); b.box((.92,.78,.03),m@at(0,.40,0),'tole',HULL,bevel=.01); b.box((.80,.10,.01),m@at(0,.60,.02),'tole',ORANGE,bevel=0); b.rivets([m@V((x,y,.02)) for x in(-.40,.40) for y in(.08,.72)],.018,'acier',STEEL)
    b.piece(); m=at(1.02,.24,.14)@rz(.08); b.box((.70,.58,.03),m@at(0,.30,0),'tole',RUST,bevel=.01); b.rivets([m@V((x,y,.02)) for x in(-.30,.30) for y in(.06,.54)],.018,'acier',STEEL)
    b.piece(); n=40; b.tube([(-1.6+3.2*i/n,1.26+.09*math.sin(i*1.6),.02+.09*math.cos(i*1.6)) for i in range(n+1)],.010,'acier',STEEL,seg=5)
    for k in range(13): x=-1.5+k*.25; [b.beam((x-.05*c,1.26-.05,.02),(x+.05*c,1.26+.05,.02),.006,'acier',STEEL,seg=4) for c in(-1,1)]
    return b
def watchtower():
    """Tour de guet : quatre pieds, plateforme a 2,7 m, garde-corps, echelle et toit de toile."""
    H=2.66; b=Building(); b.piece(core=True)
    for x in(-1,1):
        for z in(-1,1): b.box((.50,.75,.50),at(x*1.02,-.22,z*1.02),'pierre',BASALT,bevel=.04)
    for x in(-1,1):
        for z in(-1,1): b.piece(); b.beam((x*1.04,.1,z*1.04),(x*.88,H-.06,z*.88),.10,'bois',WOOD,r2=.085,wob=.025,cuts=6,seg=12)
    for a in range(4):
        m=ry(a*TAU/4); b.piece()
        if a: [b.beam(m@V((-s*.98,.35,1.0)),m@V((s*.90,H-.30,.90)),.038,'bois',DARK,seg=8) for s in(-1,1)]
        b.beam(m@V((-.98,H-.16,.90)),m@V((.98,H-.16,.90)),.06,'bois',DARK,seg=8)
    b.piece(); planks(b,2.3,2.3,H,11,t=.07)
    for x in(-1,1):
        for z in(-1,1): b.piece(); b.beam((x*1.06,H,z*1.06),(x*1.04,H+(2.10 if z<0 else 1.88),z*1.04),.055,'bois',WOOD,cuts=4,wob=.02,seg=10)
    for a in range(4):
        m=ry(a*TAU/4)@at(0,H,1.06)
        for s in((-1,1) if a==0 else (0,)):
            b.piece(); w=.62 if a==0 else 2.1; c=s*.74
            b.beam(m@V((c-w/2,.92,0)),m@V((c+w/2,.92,0)),.04,'bois',PALE,seg=8,wob=.01); b.box((w,.50,.04),m@at(c,.36,.02),'tole',(HULL,(.74,.50,.34),HULL,RUST)[a],bevel=.012)
            if a: b.box((w*.9,.08,.01),m@at(c,.46,.045),'tole',ORANGE,bevel=0)
            b.rivets([m@V((c+x*w*.42,.16,.045)) for x in(-1,0,1)],.018,'acier',STEEL)
    # echelle a l'avant
    b.piece()
    for s in(-1,1): b.beam((s*.24,-.1,1.62),(s*.22,H+.75,1.12),.038,'bois',WOOD,seg=8,cuts=2)
    for k in range(9): b.cyl(.026,.50,at(0,.18+k*.29,1.58-k*.0435)@rz(math.pi/2),'bois',PALE,seg=8,bevel=0)
    b.piece(); [b.beam((-1.2,H+(2.12 if z<0 else 1.90),z*1.06),(1.2,H+(2.12 if z<0 else 1.90),z*1.06),.045,'bois',DARK,seg=8) for z in(-1,1)]
    awning(b,2.7,-1.25,1.30,H+2.20,H+1.94,OCHRE,CREAM)
    b.piece(); lantern(b,at(1.04,H+1.36,1.16))
    b.piece(); b.beam((-1.06,H+2.1,-1.06),(-1.06,H+3.0,-1.06),.025,'bois',PALE,seg=8); b.sheet(lambda u,v:(-1.05+u*.62,H+2.96-v*.32-.05*u,-1.06+.05*math.sin(u*7)),8,3,'toile',ORANGE,thick=.008)
    return b
def gate():
    """Portail : deux poteaux hauts, une traverse, et deux battants qui s'ouvrent."""
    b=Building(); b.piece(core=True)
    for s in(-1,1): b.beam((s*1.52,-.8,0),(s*1.50,2.35,0),.12,'bois',WOOD,r2=.10,wob=.025,cuts=6,seg=14); b.ball((.30,.18,.28),at(s*1.52,.03,.02),'pierre',BASALT,wob=.35,sub=2,angle=32); b.cyl(.125,.07,at(s*1.51,1.55,0),'acier',GUN,seg=16); b.cyl(.13,.07,at(s*1.52,.40,0),'acier',GUN,seg=16)
    b.piece(); b.beam((-1.80,2.24,0),(1.80,2.28,0),.095,'bois',DARK,wob=.02,cuts=6,seg=12); b.box((1.10,.40,.04),at(0,2.22,.11)@rz(.03),'tole',ORANGE,bevel=.012); b.box((.92,.07,.01),at(0,2.22,.135)@rz(.03),'tole',CREAM,bevel=0); b.rivets([at(0,2.22,.135)@rz(.03)@V((x,y,0)) for x in(-.48,.48) for y in(-.14,.14)],.018,'acier',STEEL)
    b.piece(); lantern(b,at(1.22,1.84,.02))
    for s in(-1,1):
        b.piece(move='battant',pivot=(s*1.38,.9,0))
        for k in range(4): b.box((.30,1.42+.06*((k*3)%2),.05),at(s*(1.20-k*.325),.86,0),'bois',(WOOD,PALE,WOOD,DARK)[k],bevel=.012,wob=.008)
        for y in(.42,1.26): b.box((1.30,.12,.04),at(s*.72,y,.045),'bois',DARK,bevel=.01)
        b.beam((s*1.26,.46,.075),(s*.18,1.22,.075),.035,'bois',DARK,seg=8)
        b.box((.62,.46,.025),at(s*.76,.80,.085)@rz(s*.05),'tole',HULL if s<0 else RUST,bevel=.008); b.rivets([at(s*.76,.80,.10)@rz(s*.05)@V((x,y,0)) for x in(-.26,.26) for y in(-.18,.18)],.016,'acier',STEEL)
        [b.cyl(.03,.14,at(s*1.38,y,.02),'acier',GUN,seg=10) for y in(.42,1.26)]
        ring(b,.07,.014,at(s*.20,.88,.08)@rx(math.pi/2),'acier',STEEL,n=14,k=5)
    return b
MODELES=dict(Depot=depot,Shelter=shelter,Solar=solar,Condenser=condenser,Campfire=campfire,
    Battery=battery,Pylon=pylon,Collector=collector,Wall=wall,Turret=turret,Absorber=absorber,Farm=farm,Field=field,Kitchen=kitchen,
    Medbay=medbay,Workshop=workshop,Lab=lab,Room=room,Table=table,Leisure=leisure,Furnace=furnace,Bench=bench,Fence=fence,Gate=gate,Watchtower=watchtower)
def fabrique(modeles):
    out=sys.argv[-1]; name=sys.argv[-2]; R.seed(name); info=modeles[name]().export(f'{out}/{name.lower()}.glb'); json.dump(info,open(f'{out}/{name}.json','w'))
if __name__=='__main__': fabrique(MODELES)
