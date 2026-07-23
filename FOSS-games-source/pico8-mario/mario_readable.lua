

function _init()el,nq,g={},{},{}memcpy(u"32768,8192,8960")for n=8192,12501do add(el,@n\16)add(el,@n%16)
end dh(37077,mget,mset)dh(37881,sget,sset)memcpy(u"12288,16896,256")e2=0s"1"a=g[1]tc,et,f8,n0,ni,nz,ei,c,d,v,nn,e0,e7,np=u".2,0,0,0,3,0,0,1,0,0,0,0,0"?"!5f5câ—" nl"1"e9,d4="mario","dhije"
end 

function _update60()tu()if d>0and d<=ng do
  ts()
else t_()
end ty()
end 

function tu()n7=y==28d8=np and.4or.25d5=d==0and not n7 and not n0 tp()tg()if m==0do n3+=1tx()
elseif a.hp<3do a.sprt=_("96,119:103,96,119:103,80:64,119:103,80:64",9,a.hp>1and 60-m or m)
end if d==0do if nd==1do ec()
end if e0%16==15do f"4"
end if t==100do nf"8"
end if t==93.75do if nd<=1do ec()
else nf"5"
end 
end 
end if ni==0and d==350do nf"7"
end da,tw=128,4if w==4do if k(h+116,60)==31do a.x=min(a.x,h+120)da,nx=ef-h,120end if n9 and d<750do if x==0do nx=120end nx-=tonum(nx>60)/3end 
else nx=nh and 73or 60end if a.y<120do h=max(h,mid(0,a.x-mid(48,a.x-h,nx),ef*8-da))a.x=mid(h+4,a.x,d6 or ef*8-tw)a.y=min(a.y,dr or 999)
end eu=(c+3)\4 .."-"..(c-1)%4+1if c==6and es do eu=" -1"
end poke(12543,tonum(c==2and a.hp<2))e7=max(e7,ei)
end 

function t_()cls(tb)dl((n0 or n7)and""or ceil(t))if w>=10do rectfill(u"0,24,127,124,2")
end d7(0)d9()tj()if y==2do map(4,3,1344-h,28,9,1)
end e_()tv()d7(1)if n0 do
  camera(h)c=mid(1,c+(tonum(btnp"1")-tonum(btnp"0"))*4,29)et=(et+tonum(btnp"3"or btnp"2"))%2ey=et+1map(u"40,4,20,21,11,6")?u"  fpico-8 2024\n\n7mario game\n\nluigi game\n\ntop-"..sub("00000"..tostr(e7,2),-6),47,64 ?"fcbg4.\0<<\0\0\0\0",39,et*10+74 if btnp"4"do
  d,ng,n0=u"150,150"e9,d4=split"mario,luigi"[ey],split"dhije,agije"[ey]
end camera()if n3\480*btn()>0or n3==1400do ep()
end 
end if c==32and x>=450and btnp"4"do np=1ep()
end memset(u"24576,0,256")memset(u"32512,0,256")
end 

function tv()if n9 do
  if x>210do?"7j8bthank you "..e9.."!" 
end if x>320do?c<32and"j3e  but our princess is in\nj  another castle!"or"j3e  your quest is over.\njwe present you a new quest." 
end if c==32do d=max(d,200)if x==450do nf"11"
end if x>=450do?"press lr buttons\nejto select a world",32,74 
end 
end 
elseif n4 and n4>0do?"7j4dwelcome to warp zone!\n\n\n\n "..split" 4  3  2,9 5, 8  7  6"[n4] 
end 
end 

function tx()eg=0if not(tm or n0)do
  if d+v+nn==0and not n7 do eg=0x.0a 
elseif nh and x>200do eg=1if t>0do p(1,f5)f"12,2"
end 
end t=max(t-eg)
end 
end 

function dl(n)d9()?e9.."  world  time\n"..sub("00000"..tostr(ei,2),-6).."  "..sub("0"..nz,-2).."  "..eu.."  "..n,12,8,7 spr(u"254,44,12")e_()
end 

function ts()cls()dl""if ni>0do pal(split(split("4,8,9,10:1,7,9,10",":")[ey]))spr(u"96,50,60")?"7jbbiworld "..eu.."jbfii  :  "..ni 
else?u"game over,46,64,7" 
end 
end 

function ex(e)for n in all(g)do
  if n.id~="1"and n.flags&e==0do del(g,n)
end 
end 
end 

function nl(n)e2,nx,ew=0,60,a.hp==0and c>1and y==1if n or ew do y=split(ew and"1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,3,8,19,20,21,4,22,6"or"1,28,3,4,5,28,7,8,9,10,11,12,13,28,15,16,17,18,3,8,19,20,21,4,22,28,7,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38")[c]if c==6and es do y=6end a.x=0end if n or eb do t=ord("",c)*100end tk=ord("(')'*')'**)'(')'**(()*'***')+++++'')''",y)ej={}dc(tk,8)dc(y,0)e_()ex"0"local n=ord("cccccccccccccccccccc",y)*128if ew or a.x>=n and v+nn==0do h=n a.x,a.y=h+24,88elseif du do h=split"10,10,0,8,10"[y\4]*128a.x,a.y=h+24,0else h,a.x=0,ord(" ",y)a.y=split"92,4,92,44,92,92,228,92,228,4,60,92"[w]
end a.hp=max(a.hp,1)a.y-=a.hp\2a.dx,a.dy,ev,em,nc,m,nd,eo,e3,nu,ng,nw,n3,x,en,ds,a.xflip,a.crouch,du,n4,d6,dr,eb,ek=u"0,0,0,0,0,0,0,0,0,0,0,0,0,0,0"ec()if w==9do f"14,3"
end 
end 

function ep()a.hp,ni,nz,ei,n0,c,d=u"1,3,0,0,1,1,0"nl"1"music(-1)
end 

function nf(n)if not n0 do
  ?"!3200"..d_[tonum(n*2-1)] ?"!3100"..d_[tonum(n*2)] if t<=93.75and tonum(n)<6do for n=12865,14973,68do poke(n,@n*.667)
end 
end music"0"
end 
end 

function f(n)if not n0 do
  local e,n=u(n)n=n or 0?"!"..split"41f0,4234,4278,42bc"[n+1]..tq[tonum(e)] sfx(60+n)
end 
end 

function u(n)
return unpack(split(n))
end 

function ec()nf(split"1,2,1,4,1,1,1,1,5,3,3,3"[w])
end 

function eh(n)local e,d=0,n0 and n3 or x for t=1,#n,2do local t,n=ord(n,t,2)n=n or 20000if d>=e and d<=e+n do tz=t 
end e+=n 
end 
return tz 
end 

function n(n)
return tonum(n>0)
end 

function p(n,e)n=n or i.points local d=split"50,100,200,400,500,800,1000,2000,4000,5000,8000,0"[n]if not e do
  s(43,i.x+3,i.y-i.ht)no.sprt=dy[n]
end if n==12do ni+=1f"10"
end ei+=d>>16end 

function ty()m-=n(m)nd-=n(nd)eo-=n(eo)v-=n(v)nn-=n(nn)e3-=n(e3)nu-=n(nu)d-=n(d)e0-=n(e0)x+=tonum(v+nn+d>0)
end 

function d9()local n=tostr(split"142?8<,12209<<0?6,148<,162036;7?7,142?3=8<;7,14388<;9,14388<;9,05163=97;7?7,00,4882,1302325>82;8?;,134;;89;"[w])for e=1,#n,2do pal(ord(n,e,2))
end pal(10,_("9,10,4,10,9",10))
end 

function e_()pal()?"!5f00\0  \nl" palt(0)palt(12,true)pal(split(w==2and"3,131,139,4,5,6,7,8,9,137,11,12,134,1"or"3,140,139,4,5,6,7,8,9,137,138,12,134"),1)
end 

function _(e,d,n)n=n or n3 local e=split(e)
return e[n\d%#e+1]
end 

function k(n,e)local n,e=nq[e\8],n\8return n and n[e]and n[e]or 0end 

function e1(n,e,d)if d do
  
return fget(k(n,e),d)
else 
return fget(k(n,e))
end 
end 

function n1(n,e,d)nq[e\8][n\8]=d 
end 

function dh(n,a,r)local 

function f(n,t)local e,d=n[1],1while e~=t do
  d+=1e,n[d]=n[d],e 
end n[1]=t 
end local 

function i(e)local d=$n>>n%1*8<<32-e>>>16-e n+=e>>3return d 
end local 

function n(e)local n=0repeat n+=1local d=i(n)e+=d 
until d<(1<<n)-1return e 
end local h,l,c,e,o,d,t=n"0",n"0",n"1",{},{},0for n=1,n"1"do
  add(e,i(c))
end for i=0,l do for h=0,h do
  d-=1if d<1do d,t=n"1",not t 
end local a=i>0and a(h,i-1)or 0local d=o[a]or{unpack(e)}o[a]=d local n=d[t and 1or n"2"]f(d,n)f(e,n)r(h,i,n)
end 
end 
end 

function dc(d,t)if t>0do for n=0,13do nq[n]={}
end 
end dp,i0,i1,fa=0,ord(dg,1,3)local e=dx[d]local 

function n(n)local d=0for t=1,n do
  d+=el[e]<<4*(n-t)e+=1end 
return d 
end w,tb,ef=n"1",n"1",n"2"*16+16while e<dx[d+1]-1do ne=n"2"if ne>=128do e4,ns=ne%16,n"1"ne=split"21,45,83,9,24,25,28,15"[ne\16-7]
else e4,ns=n"1",n"1"
end if ns>12do dp+=ns-12ns=n"1"
end e4+=dp*16local r,l,e,d=ord(dg,ne*4+4,4)local e,d,i=e\16+1,e%16+1,d\16local i,f,o={},i\13,split",,,,,,,,_,,,,_,,,"[i+1]for t=1,6do dw=ord(o,t)add(i,({0,1,256,i1,e,d,n(dw\7)})[dw])
end eq,ez,db,dj,dv,dm=unpack(i)local i,f,o=max(e+eq,eq*16*f)-1,max(d+ez,ez*i0*f)-1,0if ne>=65and ne<=74do o=(ne-64)/16end if ne>=75and ne<=122do ie()
end for n=0,t do local c=n*48for t=0,i do for n=0,f do
  local h,a=(t-e)%dv,(n-d)%dm local e=mget(r+(t>=e and db*e+h+dj*(t\i*(dv-h)+e)or t),l+(n>=d and db*d+a+dj*(n\f*(dm-a)+d)or n))if fget(e)<128and ns+n<14do nq[ns+n][e4+t+c]=e+o 
end 
end 
end 
end 
end 
end 

function tj()local d=h\8for n=0,13do for e=0,16do mset(111+e,n,nq[n][e+d])
end 
end map(111,0,-(h%8),12)
end 

function ie()local n=ne-74if np and n<4do n+=20end add(ej,{entnum=n,x=e4*8,y=ns*8,ents=0,xv=eq,yv=ez})
end 

function tp()dk=w==4and 384or 136for n=1,#ej do b=ej[n]if b.ents==0and(b.entnum==9and b.x>=h or b.x>=h+128)and b.x<h+dk do
  local d,n=unpack(split(split(id,":")[b.entnum]))i2,it,ii,io=b.x+4,b.y+4,b.xv,b.yv for e=1,#n,2do i3=e\2local n,e=ord(n,e,2)s(d,b.x+n,b.y+e)b.ents+=1end 
end 
end 
end 

function s(n,i,f,o,h)local t,e=dq[n*2-1],split(dq[n*2])local d=e[1]&.125if(e[1]&.5==0or c>=19or np)and not(t==j and c==7)and(d==0or d>e2)do
  add(g,{id=n,fn=t,x=i,y=f,grnd=0,t=0,hit_timer=0,cx=i2,cy=it,n=i3,xv=ii,yv=io})no=g[#g]e2+=d for n=1,15do no[split"flags,hp,points,sprt,col,dx,dy,w,ht,g,lyr,cdt,bdy,t2,t3"[n]]=e[n]
end no.dx=(o or no.dx)*(no.flags&32>0and d8 or 1)no.dy=h or no.dy if no.fn==j do
  r"l,chain,0"
end 
end 
end 

function tg()dz,d0=0,0for n=1,#g do ih=n o=g[n]if o and(l"1"or a.hp>0or ds)and(m==0or l"43")do
  dn,i4=0,0if l"28"do
  o.num=n 
end if o.g~=0and not l"1"do
  d1()
end if e8"128"do
  if o.t3 and o.t3>=0or not o.t3 do
  t0()
end 
end if e8"64"do
  tn()
end if o.fn do
  o.fn()
end if o.y<128do o.x+=o.dx+dn 
end o.y+=o.dy+i4 if o.cdt and o.cdt>0do o.cdt-=1if o.cdt==900do r"e,lyr,1,cdt,-1"if o.fn==n_ do
  r"e,flags,128,dx,.5,dy,0,g,1"if l"20"do
  r"e,g,.5,bdy,-1.5"
elseif l"19"do
  r"e,dx,0"
end 
end 
end 
end if e8"1"do
  o.xflip=o.dx>0end o.t+=1if o.t2 do
  o.t2+=1end if o.t3 do
  o.t3+=1end 
end 
end i8,t1=dz,d0 for n in all(g)do
  if n.cdt and n.cdt==0or c~=16and c~=28and c~=32and abs(n.x-(h+64))>dk+32or n.y>255and n.id~="1"do
  del(g,n)
end 
end if nh or n9 do
  ex".25"
end 
end 

function d7(n)a.col=({d4,"hoijd"})[a.hp\3+1]if a.hp==3and m>0or nd>0do local n=abs(nd-50)<50and 6or 3a.col=split"icgi,idgi,daii"[(m>0and m or nd)\n%3+1]
end for e=#g,1,-1do o=g[e]if o.lyr==n do
  local n,e=o.x-h,o.ht\15*8if l"28"do
  line(n,o.cy+12,n,o.ry+10,7)
end if l"40"and o.hp<1and c<32do r"e,col,e677,w,8"o.sprt=split"107,93,95,125,124:108,148:132,145:130"[c\4]
end for n=1,#o.col do
  pal(n,ord(o.col,n))
end i5(o.sprt,n-ceil(o.w/8)*4,o.y+e-ceil(o.ht/8)*4+12,o.xflip,o.yflip)pal(split"1,2,3,4,5")if o.fn==j and o.bdy do
  spr(o.wspr,n-4,o.y+4,1,1,o.xflip)
elseif(l"11"or l"40"and c>20)and o.t2<30do te=tonum(o.fn==td)*3spr(151,n-4-te,o.y+2-te,1,1,o.xflip)
end 
end 
end 
end 

function i5(n,d,t,i,f)local e,n,o,h=split(n,":"),ceil(o.w/8),1,-1if i do
  d+=n*8-8o=-1end if f do
  t-=(#e-1)\n*8h=1end for a=1,#e do local r=a-1spr(e[a],d+r%n*8*o,t+r\n*8*h,1,1,i,f)
end 
end 

function ia()if v+nn==0do nb=tonum(n2"1")-tonum(n2"0")r"e,lyr,1"if o.hp>=2do o.ht=o.crouch and 7or 15n8=split"80:64,81:65,82:66,83:67,84:68,85:69,87:71,73:70,74:66,89:70,90:70,105:66,106:66,121:66,122:66"
else r"e,ht,7,crouch"n8=split"96,97,98,99,100,101,96,102,118,112,113,114,115,116,116"
end if o.hp>0do if nb~=0and not(o.grnd and o.crouch)do t2=nb o.xflip=nb<0else nb=0end tt,o.g,de=u(w<10and".04,1"or".02,.125,1")if o.hp>1and o.grnd do
  if n2(â¬‡ï¸)and not o.crouch do
  o.y+=4r"e,ht,7,crouch,1"
elseif o.crouch and not n2(â¬‡ï¸)do
  o.y-=4o.ht,o.crouch=15end 
end if o.hp==3and ti"5"and i8<3and not e5 and not o.crouch do local n=o.xflip and-2or 2s(33,o.x+n*2,o.y-3,n,2)f"3"eo=8end if eo>0and(o.grnd or not de)and not nh do n8=split("86:70,72:70,86:70,88:70,104:70,120:70,87:71",",",nj)
end if o.grnd do dd=n2"5"and 0x1.5or.8end if n2"5"and e3*o.dy>0do o.y=o.y\4*4end if ti"4"do
  if de do
  r"e,dy,-.8"nc=6f"8,1"
elseif o.grnd do
  o.dy=-2-abs(o.dx)\1.2/3nc=6f"1,1"
end 
end if de do dd=o.grnd and.6or.75ea(1,50,70,44,o.x,o.y)o.dy=max(-1,o.dy)if o.y<9do r"e,g,1"
end if o.grnd do
  if btnp"4"and o.crouch do
  o.y-=4r"e,ht,15,crouch"
end 
end if not o.grnd do nv=10+nc\6%3*2+n3\6%2end 
else if o.dy<0and nc<25do if n2"4"do
  r"e,g,.2"
end if nc==7do nv=5end 
end 
end o.dx=mid(-dd,o.dx+nb*tt,dd)nc=min(nc+1,36)if o.grnd do
  if o.dx~=0and nu<20do nv=split"2,3,4"[ev+1]em+=1if em>3/max(.5,abs(o.dx))do
  ev+=1ev%=3em=0end 
else nv=1end if nb==0do o.dx*=.92t2=0end if t2*o.dx<0do nv=6o.dx*=.98end if abs(o.dx)<tt do
  r"e,dx,0"
end 
end for n=-.5,5do for e=0,1do if k(o.x+4-y\8,o.y-e*8)==190.5+n do
  dn,o.g=n*-.5,0x.5 
end 
end 
end if nt"0,0,207"do local n=tonum(split(i6[c\10])[o.x\128+1])*128o.x+=n h+=n 
end if o.x>ef*8-64and not n4 do n4=split("01000000000002000000000000000000000300",1)[y]if n4>0do ex"128"
end 
end if y==2and nt"2.5,0,255"and nu==0do nu=170end if nu>0do r"e,ht,7"
end if nu>20do r"e,ht,7,dx,.5,dy,0,y,20.5,crouch"
end o.grnd=nj d1()tn()t0()o.sprt=n8[nv]if d+t==0or o.y>150and w~=9do ds=1tf()
end if o.hit_timer%2>0do o.sprt=0end if nt"0,0,255"do nw=nj 
end 
else r"e,sprt,117"d1()
end if o.crouch do
  o.sprt=n8[7]
end if o.hit_timer>0do o.hit_timer-=1end 
end ir()il()i7()
end 

function i9()ny"04?9,>26=,@doi,efgg,@doi"o.xflip=_("0,1",8)*o.dx~=0end 

function j()if not l"4"and not l"5"do
  ny"ai,bd,ai,ai,ai,ai"
end d2,to,t3="91:75,92:76","93","77,93"if l"8"do
  d2,to,t3="78,94","95","79,95"
end if o.bdy do
  o.wspr=_("165,166",8)th(d2,8)local n=cos(o.t/400)/2if l"5"do
  o.dy=n 
elseif l"6"do
  o.dx=-n 
end 
else if o.dx~=0and abs(o.dx)<2do th(d2,8)if l"4"and o.grnd and not e1(o.x+o.dx,o.y+8,0)do
  o.dx*=-1end 
else o.sprt=to if o.dx==0do if o.t>=360do o.sprt=_(t3,4)
end if o.t==420do o.dx=n5(np and.4or.25)
end 
end 
end 
end 
end 

function ic()if not o.cdt do
  o.sprt=_(o.dx==0and"109,110"or"125,126",8)
end iu()d0+=1end 

function is()if c>1do local n=o.cy+16ny"ai,bd,ai,ad,ai,ai,ai"o.sprt=_("144:128,144:206",12)o.y=mid(o.cy,o.y,n)o.t=max(o.t-o.y\n*2)if o.t==0and abs(o.x-a.x)>13do r"e,dy,-.5"
elseif o.t==120do r"e,dy,.5"
end 
end 
end 

function na()r(l"29"and"e,sprt,173:173:173,w,24"or"e,sprt,189:189:189,w,24")if w==4or c>18or np do
  r(l"29"and"e,sprt,173:173,w,16"or"e,sprt,189:189,w,16")
end if l"23"do
  o.dx=-cos(o.t/300)/3.2elseif l"24"do
  o.dy=cos(o.t/400)/2elseif l"25"or l"26"do
  o.y=(o.y+8)%128-8elseif l"27"do
  o.dy=o.ld and 1or 0elseif l"28"do
  o.x=o.cx+o.n*o.xv*8i=g[o.num+1-2*o.n]if o.y>o.cy+68or i.y>o.cy+68do if o.g+i.g==0do p(7,0)s(43,a.x+3,a.y-a.ht)r"l,sprt,196:201"
end r"e,g,1"o.dy=abs(o.dy)
else if o.ld do
  i.dy=-o.dy i.y=(o.cy+36)*2-o.y 
elseif not i.ld do
  o.dy*=.9end o.ry=o.y 
end 
end o.y,o.ld=min(o.y,192)
end 

function i_()o.sprt=_("151,152,153,154",4)
end 

function nm()o.sprt=_("155,156,157,158",4)dz+=tonum(l"33")if not l"33"do local n=(o.yv*2-1)*o.t/240o.x=o.cx+o.n*cos(n)*4o.y=o.cy+o.n*sin(n)*4end 
end 

function iy()o.y=min(o.y,150)if n6(u"1,120,100")do
  r"e,dy,-4"
end o.yflip=o.dy>0end 

function ip()if abs(h+64-o.x)<68and abs(o.x-a.x)>12do ea(1,150,100,13,o.x,o.y+1,n5".8")
end 
end 

function ig()if nw do
  o.x=a.x ea(1,150,100,13,h+144,ceil(rnd(11))*8+12,-.8)
end 
end 

function ix()ny"@e,,@e,,@e,@e,,em"if o.t==1do f"13,3"
end 
end 

function dt()if not o.cdt do
  o.sprt=_("111,127",8)if not l"54"do
  o.dy=cos(o.t/240)/6*o.yv 
end 
end 
end 

function iw()if nw do
  o.x=a.x local n=rnd(100)ea(1,30,60,54,a.x-60+n+tonum(n>52)*32,100)
end 
end 

function t4()if not o.cdt do
  r"e,dx,0,dy,.4"o.sprt=o.t>24and o.t<48and"0:133"or"148:132"if o.y>a.y-(a.ht>7and 12or 8)and o.t>40do r"e,t,0"if abs(a.x-o.x)>24do o.v1=n5".6"
end 
end if o.t<=24do r"e,dy,-1"if o.x>=h-12do o.dx=o.v1 or-.6end 
end o.y=mid(16,o.y,108)
end 
end 

function ib()o.d=o.d or-1if nw do
  r"e,sprt,124:108"if o.t<30or t1==4do r"e,sprt,124"
end local n=o.x-a.x if n<-32do o.d=1elseif n>56do o.d=-1end if a.x-h>60and n<=32do o.dx=min(o.dx+0x.1,n>30and 1or 2)
else o.dx=mid(-.25,o.dx+o.d*.02,.25)
end n6(u"1,90,60")if o.t==30and t1<4do s(9,o.x,o.y-4)d0+=1end 
else if o.cdt<0do r"e,dx,-.5"
elseif o.cdt==1do e2,nw=0,1s(10,h+144,20)
end 
end o.y=min(o.y,192)
end 

function ij()if o.cdt<0do o.dx=sin(o.t/240)/6o.sprt=_("145:130,146:130",8)o.xflip=n5"1">0n6(u"2,45,90")if o.t2<30do o.sprt=_("129:131,147:131",8)
elseif o.t2==30do s(31,o.x,o.y-10,n5".6")
end if o.grnd and n6(u"3,200,80")do
  o.hb=ceil(rnd(3))*2if o.y==24.5do ee=split"0,0,-1,-30,-1,-44"
elseif o.y==56.5do ee=split"-3,-22,0,0,-1,-30"
elseif o.y>60do ee=split"-3,-22,-3,-22,0,0"
end o.dy=ee[o.hb-1]o.t3=ee[o.hb]
end 
end ee=o.t3 
end 

function iv()o.yflip=n3%8<4if abs(a.y-o.y)<1or abs(o.y-55)>14or o.t==60do r"e,dy,0"
end 
end 

function td()if o.hp>0and not n9 do
  o.sprt=_("176:177:160:161,176:178:160:161",8)o.flags=o.y>54and 214.25or 86.25o.xflip=o.x<a.x o.z=o.z or.05if o.x<a.x do
  r"e,dx,.25"
else local n=o.x-o.cx if n6(u"1,240,80")do
  o.z*=-1end if abs(n)>30do o.z=sgn(n)*.05end o.dx=mid(-.2,o.dx-o.z,.2)if o.grnd and n6(u"2,180,60")do
  r"e,dy,-2"
end if c>20and o.t2>15and o.t2<37and o.t3%5==0do s(31,o.x,o.y-4,-.75)
end n6(u"3,90,120")if o.t3<30do o.sprt=_("176:177:162:161,176:178:162:161",8)
elseif o.t3==30do s(39,o.x+n5"8",o.y-2,-.75,sgn(a.y-o.y)/2)f"17"
end 
end 
else if d==900do r"e,dx,0,dy,0,g,0"
elseif d==800do r"e,flags,.25,g,.3"f"9"
end 
end 
end 

function t8()ny"do
  ,b@,do
  ,f@,do
  ,do
  ,do
  ,do
  ,do
  ,do
  ,do
  "o.sprt=o.v1 if o.cdt==5do r"e,dy,1"
end if o.cdt==1do local n,e=o.x,o.y local t=k(n,e)%1if t>0do local d=t5[t*16]if d=="powerup"do d=18+a.hp\2end if t==.25do s(49,n,e)
end if d~=17do s(d,n,e)
end 
end n1(n,e,o.v2)
end 
end 

function ta()ny"d,b,d,f,d,d,d,f"di=o.y-(a.y+a.ht/2)if o.ld do
  a.dy=min(a.dy,.8)a.dx*=.5if di>=0do o.sprt=split"171,170:168,169:167,169:167,169:167"[1+di\2.5]if di<=1do a.dy=n2"4"and-6or-3.6end 
end 
else r"e,sprt,169:167"
end r"e,ld"
end 

function n_()if l"19"or l"20"do
  o.col=split"ica,ida,daa"[n3\3%3+1]
end 
end 

function t6()o.sprt=_("138,137,136",l"42"and 8or 2,o.t)
end 

function im()o.dy=-o.cdt/100end 

function ik()if o.y<14do r"e,cdt,0"
end 
end 

function iq()ny"d,b,d,f,d"
end 

function iz()o.sprt=_("192,193,194,195",3)if o.cdt==1do s(43,o.x+3,o.y-o.ht)
end 
end 

function f0()if k(o.x,o.y)==3do n1(o.x,o.y,0x6.b)
end 
end 

function fn()o.dy=nh or 0end 

function f1()if d>0and t==0do o.y=max(o.y-.5,52)
end 
end 

function fe()o.sprt=dy[tr]o.y=max(o.y-1,21)
end 

function fd()if o.t<192do if o.t==0do o.cy=o.y 
end if o.t%32==31do n1(o.x,mid(0,o.cy-o.t/4,104),175)o.sprt="159:"..o.sprt o.y+=8end 
else r"e,dy,0"
end 
end 

function nt(n)local n,e,d=u(n)
return k(o.x+n,o.y+o.ht*e)==d 
end 

function r(n)local n=split(n)local e=n[1]f2=e=="o"and i or e=="l"and no or o for e=2,#n,2do f2[n[e]]=n[e+1]
end 
end 

function n5(n)
return sgn(a.x-o.x)*n 
end 

function iu()if o.landed do
  o.dx=n5(abs(d8))
end 
end 

function ny(n)o.col=split(n)[w]or o.col 
end 

function ea(d,t,i,f,n,o,e,h)if n6(d,t,i)do
  if l"55"do e=sgn(a.x-n)*rnd()
end s(f,n,o,e,h)
end 
end 

function n6(n,e,d)if({o.t,o.t2,o.t3})[n]>e and rnd()<1/d do
  r(split("e,t,0:e,t2,0:e,t3,0",":")[n])
return 1end 
end 

function n2(n)
return n0 and eh'\0\0ã‹\0ã‹\0âŽâ–‘\0\0\0(1\0  \r\0\r"2DE\0â–’\0'&2^n>0or d5 and btn(n)
end 

function ti(n)
return n0 and eh"\0ã‹\0ã‹\0ã‹\0â–‘\0000\0;\0Q\0&\0A\0R\0ã‹\0"==16or d5 and btnp(n)
end 

function l(n)
return tostr(o.id)==n 
end 

function e(n)
return tostr(i.id)==n 
end 

function e8(n)
return o.flags&n>0end 

function nr(n)
return i.flags&n>0end 

function d1()o.dy=min(o.dy+tc*o.g,l"33"and 1.6or 2.25)
end 

function t0()local d,n=o.w/2,o.ht/2local e,t=d-.01,n-.01ft,o.landed=o.grnd if not l"1"do
  o.grnd=nj 
end for i=1,3do local i=split"0,-1,1"[i]q,z=o.x+e*i,o.y+sgn(o.dy)*t+o.dy if e1(q,z)&3>0do if l"1"do
  fi()
end if e1(q,z,0)or o.dy<0do local e=o.dy>0if l"1"and e do
  e3,df=4,0end o.grnd,o.y=e,(o.y+o.dy)\8*8+(e and 8-n or n)r"e,dy,0"if l"9"do
  if o.dx==0do o.dx=n5".25"
end 
end 
end if o.grnd do
  if ft do
  o.dy=o.bdy or 0else r"e,landed,1"
end 
end 
end if l"1"and k(q,z)==142do d3()n1(q,z)
end q,z=o.x+sgn(o.dx)*e+o.dx,o.y+t*i if l"1"and o.grnd and e1(o.x-3,o.y-1,0)do
  o.dx=0o.x+=.2elseif e1(q,z,0)do
  o.x=(o.x+e+o.dx)\8*8-sgn(o.dx)*d if l"1"do
  r"e,dx,0"
elseif l"33"do
  r"e,dx,0,cdt,0"s(41,o.x,o.y)f"7"
else o.dx=-o.dx if abs(o.dx)==2do f"7"
end 
end 
end if l"1"and k(q,z)==142do d3()n1(q,z)
end 
end 
end 

function tn()for n=1,#g do
  if n~=ih do i=g[n]if abs(o.x-i.x)*2<o.w+i.w and abs(o.y+o.dy-i.y-i.dy)*2<o.ht+i.ht do
  if o.fn==t8 do
  if i.fn==n_ do
  r"o,dy,-2"if sgn(o.x-i.x)==sgn(i.dx)do
  i.dx*=-1end 
elseif nr"64"do
  if e"9"do
  r"o,dy,-2"
elseif not e"31"do
  nk()p()
end 
end 
end if l"33"do
  if nr"64"do
  s(41,o.x,o.y)f"7"r"e,cdt,0"if nr"4"do
  if e"40"do
  i.hp-=1if i.hp==0do i.x+=4nk()p()ek=1f"9"
end 
else nk()p()f"5"
end 
end 
end 
end if l"1"do
  if i.fn==na and o.dy>=i.dy and o.y<=i.y-o.ht/2-2do o.dy=i.dy r"e,grnd,1"r"o,ld,1"if e"27"do
  r"e,dy,1"
elseif e"28"do
  o.dy+=.01i.dy+=.01elseif e"29"do
  r"o,dx,.5"
end o.y,dn=i.y-i.ht/2-o.ht/2,i.dx 
end if i.fn==ta do
  r"o,ld,1"
end if i.fn==n_ do
  if e"18"or e"19"do
  f"11,3"if o.hp==1do o.y-=4r"e,hp,2,ht,16"m=60elseif o.hp==2and e"19"do
  r"e,hp,3"m=60end 
elseif e"20"do nd=720nf"5"
end p()r"o,cdt,0"
end if nd>0and nr"2"do
  nk()p()f"5"
end if nr"16"do
  if nr"8"and o.y+o.ht/2<i.y-i.ht/2+2and o.dy>0do r"e,dy,-1.5"r"o,g,1"if e"2"do
  r"o,flags,128,cdt,48,dx,0,sprt,123"i.x\=1p(min(df+2,12))df+=1elseif i.fn==j do
  if i.bdy or abs(i.dx)>0and abs(i.dx)<1do p(min(df+2,12))
end if i.bdy do
  r"o,dy,0,g,1,bdy"i.dx=sgn(i.dx-.1)/4elseif abs(i.dx)>0and abs(i.dx)<1do r"o,dx,0,t,0"i.x\=1else p(5)i.dx=sgn(i.x-a.x)*2f"5"
end 
else nk()p()
end f"6"
elseif i.fn==j and i.dx==0and not i.bdy do
  p(4)i.dx=sgn(i.x-a.x)*2f"5"r"o,t,0"
else if o.hit_timer+nd==0and i.t>2do o.hp-=o.hp==3and 2or 1if o.hp<1do tf()
else o.y+=4*tonum(not o.crouch)r"e,ht,8,hit_timer,60"m,e0=60,48end 
end 
end 
end 
elseif o.fn==j and abs(o.dx)==2and nr"2"do
  p(min(o.chain+5,12))nk()o.chain+=1f"5"
elseif e8"32"and nr"32"and abs(o.x+o.dx-i.x-i.dx)<=abs(o.x-i.x)do
  o.dx*=-1end 
end 
end 
end 
end t5=split"17,17,powerup,17,powerup,20,21,22,17,21,17"

function fi()local e,d=q\8*8,z\8*8if o.dy<0do local t=k(q,z)f"7"if fget(t,1)do
  local n,i=t%1\0x.1,k(e,d-8)==142if i or t5[n]==17do d3()s(17,e+4,d-4)if i do
  n1(e,d-8)
end 
end s(16,e+4,d+4)if n>0do if n==4or n==11do r"l,v1,6,v2,3"
else r"l,v1,3,v2,3"if n>2and n~=9do f"15,1"
end 
end n1(q,z,t%1)
else n1(q,z)if o.hp>1do r"l,v1,0,v2,0"for n=0,3do s(45,e+n%2*4+4,d+n\2*4+2,split"-.5,.5,-.5,.5"[n+1],-2.4+n\2)
end p(1,0)f"7,1"f"18"
else r"l,v1,6,v2,6"f"7"
end 
end 
end 
end 
end 

function d3()nz+=1p(3,0)f"16,2"if nz==100do nz=0ni+=1f"10,1"
end 
end 

function tf()r"e,hp,0,dx,0,dy,-2,g,.6"ni-=1eb,d,ng=1,u(ni>0and"400,150"or"600,350")nf"6"
end 

function nk()r"o,dx,0,dy,-1,g,1,yflip,1,flags,0,bdy"if w>=10do r"o,dy,-.25,g,.2,cdt,500"
else i.cdt=e"12"and 0or 99end if i.fn==j do
  i.sprt=l"8"and"95"or"93"
end if e"10"do
  i.cdt,nw=899end 
end 

function th(n,e)o.sprt=_(n,e)
end 

function ir()tl=split(ff[c],":")for n=1,#tl do
  e6,er=split(tl[n])if y==e6[1]and a.grnd do
  if(a.x-6)\4==e6[2]*2and nt"-6,.5,19"and n2"3"do
  er,dr="e,dx,0,dy,.5,lyr,0",a.y+16elseif a.x\8==e6[2]and nt"4,0,61"and(n2"1"or n7)do
  er,d6="e,dx,.25,dy,0,lyr,0",a.x\8*8+12end if er do ed=e6 if c==2and(a.x-6)\4==356and not n4 do ed=split"2,178,106,1,0"es=1end if c==6and es do ed=split"6,188,6,1,0"
end r(er)v=n7 and 224or 180e0=48music(-1)
end 
end 
end if v>0do if v==80do r"e,dx,0,dy,0"n7,n4=nj local n=ed[3]if n>100do c=n%100d,ng=150,150else y=n nl()
end a.x=ed[4]*8+8h=a.x-32a.y=ed[5]*8+tonum(a.ht<9)*4if not nt"2,0,36"do
  nv,v,a.grnd=2,0end 
elseif v==32do a.dy,a.sprt=-.5,n8[1]
elseif v==1do a.dy,x=0,0if fo and fo>100do nl(1)
end 
end if a.dx~=0do a.sprt=n8[_("2,3,4",6)]
end 
end 
end 

function il()if k(a.x,max(a.y))==175do e5,t7=1,a.x\8*8+3.5end if e5 do
  local e,n=tonum(btnp"1")-tonum(btnp"0"),sgn(a.x-t7)a.sprt=n8[8+o.y\4%2]if nn==0do a.x,a.xflip,a.grnd=t7+n*4.5,n>0r"e,dx,0,dy,0"if e==n do e5=nj 
elseif e==-n do
  a.x-=n*10end if a.y<64and btnp(â¬†ï¸)do
  nn,f3=440,y r"e,g,0,dy,-.5,lyr,0"
end 
else if nn==320do y=34+split("0000000010000200000001",1)[c]nl()s(u"22,36,120")r"e,dy,-.5"
elseif nn==24do r"e,dy,0,x,40.5,xflip,1"
elseif nn==1do x,e5=0r"e,g,1,dx,.5,lyr,1,xflip"
end 
end 
end if t>0and o.y>500and w==9do du,y=1,f3 nl()
end 
end 

function i7()if n7 and not tm do
  r"e,dx,.375"
end if d==0do if nt"0,.4,25"do en=split"0,40,0,120,0,0,240,0,0,0"[ceil(t)%10+1]o.x=o.x\8*8t9=flr(a.y+a.ht/2)local e=split"16,28,38,56,65,81,88"for n=1,6do if t9>=e[n]and t9<=e[n+1]do tr=split"10,9,8,6,4,2"[n]
end 
end nh,d,ng=u"1,2000,150"r"e,dx,0"music(-1)f"2"s(48,a.x\8*8+12,86)p(tr,0)
elseif nt"2,.4,31"do d=ek and 750or 900n9,ng=u"1,150"n1(h+116,60,0)r"e,dx,0,dy,0,xflip"if not ek do
  n1(h+108,68,0)
end 
end 
else if nh do
  if x<110do o.dy=tonum(not o.grnd)o.sprt=n8[8+o.y\4%2]
end if x==110do nf"9"
end o.dx=eh"\0P\0"/2o.xflip=eh"\0P\0">0if nt"-4,0,187"do
  r"e,dx,0,sprt,0"
end if d<270+en and d>=270and d%40==0do fh,f4=ord('@0*`"`:H0*',(270+en-d)\40*2+1,2)s(42,h+fh,f4)f"13"p(5,0)
end 
elseif n9 do
  if d<=848and d>=800and d%4==0do n1(h+112-(848-d)*2,72,0)f"7"
end if d==749do nf"10"x=0elseif d<750do o.dx=nt"13,0,1"and 0or.5end 
end if d==150and(nh or n9)do
  c+=1end if d==1do if ni>0do nl(not eb)nh,n9=nj 
else ep()
end 
end if t\1<=1and x>=400and d>270+en do d=270+en 
end 
end 
end dg='Jl\0\0p\0â€¦\0â€¦A \0b\0  \0R\0\0002\0\0\0\0ã‚ª  \0P  \0p  \0ã‚ªã  3\0\0\0`P  D\0\re\0Ë‡P%P\n\0P1\0`\0ã¬\0p\0ã‚ªã‚ªPB\0\0004\0PP  \0  \0\0  \0\r\0pã‚ª\0\0\0\00ã‚ª\0`"\0004\0P\0P\0P\0`!\n!ã$\nAã)\naã!2\0$2\0â¬†ï¸\0\r\0p\r\0ã‚ª3\0003  \0005\0`5\0p5  \0p3\0&â€¦6\0`6\0p\0\0\0P \0\0!\0\0"\0\0#\0\0$\0\0%\0\0&\0\0\'\0\0(\0\0\0(\0\0(\0 \0+\0\0+\0\0+\0!\0\0\0ã  D\0ã(\0)P+\0\0.\0\0.\0\0.\0\0____ \0\0____(\0\0(\0( \0____/\0\0000\0\0 0\0 2\0\0/\0\0________*\0000 \0000 \0000 \0000 \0000 \0000\n\0â€¦0 \0____5\n\0\0006  0306  03030____+\0_____'dx=split"1,245,619,865,1089,1375,1825,2089,2365,2661,2829,3103,3357,3549,3949,4211,4579,4769,5055,5303,5615,5881,6109,6457,6843,7169,7419,7713,7735,7761,7793,7813,7845,7877,7923,8019,8127,8341,8449,8453,8505,8551,8595,8619"?"!5600" ?"!5700\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\n\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\n\0\0\0\0\0\0\0\0\0\n\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\n\n\0\0\0\0\n\0\0\0\0\0\0\0\0\n\n\0\0\0\0\0\0\0\0\0\0\0\0\n\0\0\0\0\n\n\n\0\0\0\0\0\0\0\0\0\0\0\0\n\n\n\0\0\0\0\0\0\0\0\n\n\0\0\0\0\n\n\n\0\0\0\0\n\n\0\0\0\0\n\0\0\0\0\n\0\0\0\0\n\n\0\0\0\0\0\0\0\0\0\0\0\0\n\n\n\0\0\0\0\n\n\n\0\0\0\0\n\n\0\0\0\0\n\n\n\0\0\0\0\n\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0" ?"!5f58â–’" dy=split"0,196:0,197:0,198:0,199:0,200:0,196:201,197:201,198:201,199:201,200:201,202:0"dq={ia,"0,1,0,0,a,0,0,6,7,1,1",i9,"254,1,2,107,a,-1,0,7,7,1,1",j,"255,2,2,0,ai,-1,0,6,7,1,1",j,"255,2,2,0,hi,-1,0,6,7,1,1",j,"255,2,2,0,hi,0,6,7,0,1,-1,-2",j,"255,2,2,0,ai,0,0,6,7,0,1,-1,-2",j,"255,2,2,0,ai,-1,0,6,7,.5,1,-1,-2",j,"251,2,2,0,ai,-1,0,6,7,1,1",ic,"247,1,3,0,a,0,-1.5,6,7,1,1",ib,"95.125,0,6,0,a,0,0,8,7,0,1,-1",ij,"222,1,7,0,a,0,0,6,15,.7,1,-1,0,999,999",is,"86,1,3,0,a,0,0,8,15,0,0",ix,"27,1,3,134,a,-.8,0,8,6,0,0,910",ip,"0,0,1,0,a,0,0,0,0,0,0",ig,".625,0,1,0,a,0,0,0,0,0,0",t8,"64,0,1,0,a,0,-1,8,8,0,1,9",iz,"0,0,3,192,a,0,-2.4,8,1,1,1,24",n_,"0,0,7,139,h,0,-.2,6,8,0,0,935",n_,"0,0,7,140,a,0,-.2,6,8,0,0,935",n_,"0,0,7,141,a,0,-.2,6,8,0,0,935",n_,"0,0,12,139,c,0,-.2,6,8,0,0,935",fd,"0,0,0,143,a,0,-.25,8,8,0,0",na,"0,0,0,0,a,0,0,24,8,0,1",na,"0,0,0,0,a,0,0,24,8,0,1",na,"0,0,0,0,a,0,-.5,24,8,0,1",na,"0,0,0,0,a,0,.5,24,8,0,1",na,"0,0,0,0,a,0,0,24,8,0,1",na,"0,0,0,0,a,0,0,24,8,0,1",na,"0,0,0,0,a,0,0,24,8,0,1",ta,"64,0,0,0,h,0,0,8,16,0,1",i_,"17,0,0,0,a,0,-1,6,6,.2,1,256",iy,"16,1,0,135,a,0,0,8,8,.35,1",nm,"192,0,0,136,a,0,1,4,4,1,1,256,-1.15",nm,"16,0,0,0,a,0,0,3,3,0,1",nm,"16,0,0,0,a,0,0,3,3,0,1",nm,"16.5,0,0,0,a,0,0,3,3,0,1",nm,"16.5,0,0,0,a,0,0,3,3,0,1",nm,"16.5,0,0,0,a,0,0,3,3,0,1",iv,"81,0,0,149:150,a,-.75,0,12,4,0,1",td,"214.25,5,10,0,a,0,0,14,15,.5,1,-1,0,999,999",t6,"0,0,0,0,a,0,0,8,8,0,1,5",t6,".25,0,5,0,a,0,0,8,8,0,1,20",im,"0,0,0,197,a,0,0,16,8,1,1,48",ik,"0,0,0,203,a,0,-.3,8,8,0,1",iq,"0,0,0,204,a,0,0,4,4,1,1",fn,"128.25,0,0,172,a,0,0,9,17,0,1",f1,".25,0,0,188,a,0,0,8,8,0,0",fe,".25,0,0,0,a,0,0,10,8,0,0",f0,"0,0,0,0,a,0,0,0,0,0,0,240",t4,"84,0,3,0,a,0,0,8,7,0,1",t4,"68.5,0,3,0,a,0,0,6,6,0,1",dt,"87,0,3,0,vi,-.2,0,6,6,0,1",dt,"87,0,3,0,hi,-.4,0,6,6,0,1",dt,"95,0,3,0,hi,0,-3.2,4,4,.25,1",iw,".125,0,0,0,a,0,0,0,0,0,0"}id="2,:2,:2,:3,:3,:3,:46,:47,:12,(:30,:10,:4,:5,:6,:7,: :14,:14,:15,: :8,:8,:8,: :50,:52,:53,:55,:51,: : :11,:23,:24,:25,:26,:27,:28,4:29,: :32,â–ˆ:34,0000000000:35,0000000000:36,0000000000:37,0000000000:38,0000000000000000000000: :40,"ff=split("1,57,29,1,0:29,12,1,163,11-28,9,2,2,0:2,103,30,1,0:30,12,2,115,11:2,165,1,179,11:2,178,113,3,11:2,182,109,3,11:2,186,105,2,11---5,103,29,1,0:29,12,5,115,11-28,9,6,2,0:6,188,1,179,11---9,38,31,1,0:31,12,9,67,11----13,132,32,1,0:32,12,13,163,11-28,9,14,2,2:14,84,33,1,2:33,12,14,131,11:14,186,1,179,11:14,214,117,2,11:36,50,129,2,11:36,54,125,2,11:36,58,121,2,11---17,156,33,1,2:33,12,17,163,11-18,55,37,2,2:37,60,18,115,11----20,19,33,1,2:33,12,20,35,11:20,56,37,2,2:37,60,20,115,11:20,153,32,1,2:32,12,20,179,11---22,93,29,1,2:29,12,22,115,11-28,9,6,2,2:6,188,1,179,11---24,104,30,1,2:30,12,24,115,11-25,156,33,1,2:33,12,25,163,11--27,51,27,19,11:27,81,27,115,11:27,132,27,19,11:27,152,27,195,11:27,212,27,19,11:27,228,38,3,11:38,67,27,259,11:27,266,27,19,11","-")i6={",,,,9,,,,8,,,,,,-13,,,-12",",,,,,10,,,,9,,,,,,,-14,,,-13",",,,,,16,,,,,-4,,,,,9,,,,,,,-20,,,-14"}d_={"ãƒ˜ãƒ˜Tãƒ˜ãƒ˜\0\0\0\0ãƒ˜ãƒ˜\0\0\0\0ãƒŽãƒŽãƒ˜ãƒ˜\0\0\0\0ãƒŸãƒŸ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H  \0\0ãƒ†ãƒ†Tãƒ†ãƒ†\0\0\0\0ãƒ†ãƒ†\0\0\0\0ãƒ†ãƒ†Tãƒ†ãƒ†\0\0\0\0ãƒãƒ\0\0\0\0\0\0\0\0\0\0\0\0ãƒˆãƒˆ\0\0\0\0\0\0\0\0\0\0\0\0H  \0\0X\0\0\0\0\0\0\0\0X\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0\0  \0\0ã™Sâ–ˆQâ–ˆQâ–ˆQã‚Uâ–ˆQã™Sâ–ˆQâ–ˆQâ–ˆQã‚Uâ–ˆQã™Sâ–ˆQâ–ˆQâ–ˆQã™Sâ–ˆQâ–ˆQâ–ˆQâ–ˆQâ™¥Qã™Sâ–ˆQâ–ˆQâ–ˆQã‚Uâ–ˆQã‚Uã®Qã‚Uâ–ˆQ  \0\0ãƒŽ\0\0\0\0ãƒˆ\0\0\0\0ãƒ\0\0\0\0ãƒ‹\0\0ãƒ\0\0ãƒŒãƒ‹\0\0ãƒˆãƒ˜\0\0ãƒŸãƒ¡\0\0ãƒ›ãƒŸ\0\0ãƒ˜\0\0ãƒŽãƒ’ãƒ\0\0\0\0H\0\0ãƒ\0\0\0\0ã‚¹\0\0\0\0ã‚¯\0\0\0\0ã‚¹\0\0ã‚½\0\0ã‚»ã‚¹\0\0ã‚¹ãƒˆ\0\0ãƒãƒŽ\0\0ãƒ‹ãƒ\0\0ãƒ‹\0\0ãƒãƒ„ã‚½\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0â™¥U\0P\0Pã‚U\0Pã‚Uã›S\0P\0Pã‚Uã‚Qã‚U\0PXã‚ªã‚Qâ–¤ã‚ª\0PXã‚ªã‚Qã‚ª\0PXã‚ªã‚Qâ–¤ã‚ª\0PXã‚ªã‚Qã‚ª\0PXã‚ªã‚Qâ–¤ã‚ª\0\0\0\0\0ãƒŸãƒžãƒ›ãƒ•\0\0ãƒ˜\0\0ãƒŠãƒ‹ãƒŽ\0\0ãƒ‹ãƒŽãƒ’\0\0\0\0ãƒŸãƒžãƒ›ãƒ•\0\0ãƒ˜\0\0ãƒ¦\0\0ãƒ¦Tãƒ¦\0\0\0\0\0\0H\0\0\0\0\0\0ãƒ˜ãƒ•ãƒ’ãƒ\0\0ãƒŽ\0\0ãƒãƒ„ãƒˆ\0\0ã‚¹ãƒãƒ„\0\0\0\0ãƒ˜ãƒ•ãƒ’ãƒ\0\0ãƒŽ\0\0ãƒ›\0\0ãƒ›Tãƒ›\0\0\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0\0\0+\0\0+X+\0\0\0\0\0\0\0\0\0\0\0ãƒŸãƒžãƒ›ãƒ•\0\0ãƒ˜\0\0ãƒŠãƒ‹ãƒŽ\0\0ãƒ‹ãƒŽãƒ’\0\0\0\0ãƒ•\0\0\0\0ãƒ’\0\0\0\0ãƒŽ\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0\0\0\0\0ãƒ˜ãƒ•ãƒ’ãƒ\0\0ãƒŽ\0\0ãƒãƒ„ãƒˆ\0\0ã‚¹ãƒãƒ„\0\0\0\0ãƒŠ\0\0\0\0ãƒ„\0\0\0\0ãƒ\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0X\0\0\0\0\0\0\0ãƒŽTãƒŽ\0\0ãƒŽ\0\0ãƒŽãƒ’\0\0ãƒ˜ãƒŽ\0\0ãƒ‹ãƒˆ\0\0\0\0\0\0ãƒŽTãƒŽ\0\0ãƒŽ\0\0ãƒŽãƒ’ãƒ˜\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0ãƒŠTãƒŠ\0\0ãƒŠ\0\0ãƒŠãƒŒ\0\0ãƒˆãƒ\0\0ãƒã‚¹\0\0\0\0\0\0ãƒŠTãƒŠ\0\0ãƒŠ\0\0ãƒŠãƒŒãƒˆ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ã—S\0Pã‚Uã™S\0Pã‚Uã™Sã‚ªã™S\0P\0Pã™S\0Pã‚Uã‚Uã‚U\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0ãƒŽTãƒŽ\0\0ãƒŽ\0\0ãƒŽãƒ’\0\0ãƒ˜ãƒŽ\0\0ãƒ‹ãƒˆ\0\0\0\0\0\0ãƒ˜Tãƒ˜\0\0ãƒ˜\0\0ãƒŽãƒ˜\0\0ãƒŸ\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0ãƒŠTãƒŠ\0\0ãƒŠ\0\0ãƒŠãƒŒ\0\0ãƒˆãƒ\0\0ãƒã‚¹\0\0\0\0\0\0ãƒ†Tãƒ†\0\0ãƒ†\0\0ãƒ†Tãƒ†\0\0ãƒ\0\0\0\0\0\0ãƒˆ\0\0\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0X\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒ˜ãƒŽ\0\0ãƒˆ\0\0\0\0ãƒŠ\0\0ãƒ‹ãƒ›\0\0ãƒ›ãƒ‹\0\0\0\0\0\0ãƒãƒ¡\0\0ãƒ¡Tãƒ¡ãƒŸ\0\0ãƒ›ãƒ˜ãƒŽ\0\0ãƒ‹ãƒˆ\0\0\0\0\0\0H\0\0ãƒŽãƒ‹\0\0ãƒ\0\0\0\0ãƒ\0\0ãƒ„ãƒŽ\0\0ãƒŽãƒ„\0\0\0\0\0\0ãƒˆãƒ›\0\0ãƒ›Tãƒ›ãƒ˜\0\0ãƒ’ãƒŽãƒ‹\0\0ãƒ„ãƒ\0\0\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0\0\0X\0\0\0\0\0ãƒ˜ãƒŽ\0\0ãƒˆ\0\0\0\0ãƒŠ\0\0ãƒ‹ãƒ›\0\0ãƒ›ãƒ‹\0\0\0\0\0\0ãƒãƒ›\0\0ãƒ›Tãƒ›ãƒ˜\0\0ãƒ’ãƒŽ\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0ãƒŽãƒ‹\0\0ãƒ\0\0\0\0ãƒ\0\0ãƒ„ãƒŽ\0\0ãƒŽãƒ„\0\0\0\0\0\0ãƒˆãƒ’\0\0ãƒ’Tãƒ’ãƒŽ\0\0ãƒãƒˆãƒ\0\0ãƒã‚¹\0\0\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0X\0\0\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0","\0â–‘  \n\r  \n\râ–¥","ã‚¹ã‚¹ãƒŽãƒŽã‚³ã‚³ãƒ‹ãƒ‹ã‚µã‚µãƒŒãƒŒ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ã‚¹ã‚¹ãƒŽãƒŽã‚³ã‚³ãƒ‹ãƒ‹H\n\0\0    \n\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0    \0\n\0\0ã‚µã‚µãƒŒãƒŒ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ã‚«ã‚«ãƒ„ãƒ„ã‚¦ã‚¦ã‚½ã‚½ã‚¨ã‚¨ã‚¿ã‚¿\0\0\0\0\0\0\0\0H\n\0\0\n\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ã‚«ã‚«ãƒ„ãƒ„ã‚¦ã‚¦ã‚½ã‚½ã‚¨ã‚¨ã‚¿ã‚¿\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ã‚¿ã‚½ã‚»ã‚»H\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\r\r\0\n\0\0ã‚¹ã‚¹ã‚¹\0ã‚¹\0ã‚¿ã‚¿ã‚¿\0ã‚¿\0ã‚½ã‚½ã‚½\0ã‚½\0ã‚±ã‚±ã‚±\0ã‚±\0ã‚¯ã‚¯ã‚¯\0ã‚¯\0ã‚»ã‚»ã‚»\0ã‚»\0ã‚¹ãƒ†ãƒ„ãƒ„ãƒãƒŒãƒ‹ãƒ‹H\n\0\0ã‚¹\0ã‚¹\0ã‚¿\0ã‚¿\0ã‚½\0ã‚½\0ã‚±\0ã‚±\0ã‚¯\0ã‚¯\0\r\rã‚»\0ã‚»\0\0\n\0\0ãƒŠãƒŠãƒŠã‚¿ã‚¿ã‚¿ã‚·ã‚·ã‚µã‚µã‚µã‚³ã‚³ã‚³ã‚±ã‚±ã‚±\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\n\0\0\n\n\n      \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\n\0\0","â–ˆ________ã‚‰  _","ã‚½ã‚½ãƒãƒãƒ†ãƒ†ãƒˆãƒˆãƒ‹ãƒ‹ãƒŒãƒŒãƒTãƒTãƒãƒTãƒãƒTãƒãƒãƒãƒTãƒˆãƒˆãƒ˜ãƒ˜ãƒ˜ãƒ˜ãƒ˜\0ãƒ˜\0ãƒ•ãƒ•H\0\0ã‚½ã‚½ã‚»ã‚»ã‚¹ã‚¹ã‚·ã‚·ã‚¹ã‚¹ã‚»ã‚»ã‚½Tã‚½Tã‚½ã‚½TãƒãƒTãƒ„ãƒ„ãƒ„ãƒ„T\0\0\0\0ãƒˆãƒˆãƒˆãƒˆãƒˆ\0ãƒˆ\0ãƒ†ãƒ†H\0\0\0\0\0\0ã‚\0\000ã®\0\0\0\0\0\0ã‚ã‚ã®\0\0\0\0\0\0\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ã‚W\0\0ãU\0\0\0\0\0\0ã‚Wã‚WãU\0\0\0\0\0\0ã‚W\0\0ãU\0\0\0\0\0\0ã‚Wã‚WãU\0\0\0\0\0\0ã‚W\0\0ãU\0\0\0\0\0\0\0\0\0ãƒ•ãƒ•\0\0\0\0ãƒ˜ãƒ˜ãƒ˜ãƒ˜\0\0\0\0\0\0ãƒˆãƒ‹ãƒãƒŽãƒ’ãƒ˜ãƒ˜ãƒ˜ãƒ˜\0\0\0\0ãƒ•ãƒ•ãƒ•ãƒ•ãƒ›ãƒ›ãƒ˜ãƒ˜ãƒ˜ãƒ˜H\0\0ãƒ†ãƒ†\0\0\0\0ãƒˆãƒˆãƒˆãƒˆ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒˆãƒˆãƒˆãƒˆ\0\0\0\0ãƒ†ãƒ†ãƒ†ãƒ†ãƒ‹ãƒ‹ãƒˆãƒˆãƒˆãƒˆH\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ã‚Wã‚WãU\0\0\0\0\0\0ã‚W\0\0ãU\0\0\0\0\0\0ã‚Wã‚WãU\0\0\0\0\0\0ã‚W\0\0ãU\0\0\0\0\0\0ã‚Wã‚WãU\0\0\0\0\0\0ã‚W\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒˆ\0ãƒˆãƒ’ãƒ’ãƒ’ãƒ’\0\0\0\0ãƒãƒãƒãƒ\0\0\0\0ãƒ’ãƒ’ãƒ’ãƒ’\0\0\0\0\0\0ãƒˆãƒ‹ãƒãƒŽãƒH\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒ„ãƒ„ãƒ„ãƒ„\0\0\0\0ãƒãƒãƒãƒ\0\0\0\0ãƒ„ãƒ„ãƒ„ãƒ„\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\r\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãU\0\0\0\0\0\0ã‚Wã‚WãU\0\0\0\0\0\0ã‚W\0\0ãU\0\0\0\0\0\0ã‚Wã‚WãU\0\0\0\0\0\0ã‚W\0\0ãU\0\0\0\0\0\0ã‚Wã‚WãU\0\0\0\0\0ãƒ’ãƒ’ãƒ’ãƒ’\0\0\0\0ãƒˆãƒˆãƒˆãƒˆãƒ›ãƒ›ãƒ˜ãƒ˜ãƒ˜ãƒ˜\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒˆãƒŸãƒŸãƒŸãƒŸ\0\0\0\0ãƒŸãƒŸH\0\0ãƒ„ãƒ„ãƒ„ãƒ„\0\0\0\0ã‚·ã‚·ã‚·ã‚·ãƒ‹ãƒ‹ãƒˆãƒˆãƒˆãƒˆ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒ˜ãƒ˜ãƒ˜ãƒ˜\0\0\0\0ãƒ’ãƒ’H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒŸãƒŸ\0\0\0\0ãƒŸãƒŸãƒŸãƒŸ\0\0\0\0ãƒŸãƒŸãƒ¡ãƒ¡\0\0\0ãƒŸãƒ›ãƒ›ãƒ›ãƒ›\0\0\0\0ãƒ›ãƒ›ãƒ›ãƒ›\0\0\0\0ãƒ›ãƒ›ãƒ›ãƒ›H\0\0ãƒ’ãƒ’\0\0\0\0ãƒãƒãƒãƒ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒ’ãƒ’ãƒ’ãƒ’\0\0\0\0ãƒãƒãƒãƒ\0\0\0\0ãƒŽãƒŽãƒŽãƒŽH\0\0\0\0\0\0\n\0\0\0\0\0\0\r\0\0\0\0\0\0\0\0\0\0\0\0\r\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒ›ãƒ›ãƒŸ\0\0\0\0ãƒ›ãƒ˜ãƒ˜ãƒ˜ãƒ˜\0\0\0\0ãƒ‹ãƒ‹ãƒãƒãƒ›ãƒ›ãƒ˜Tãƒ˜Tãƒ˜ãƒ˜ãƒ˜TãƒãƒŽãƒŽãƒŽãƒŽ\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ã‚¹ã‚¹ã‚¹ã‚¹\0\0\0\0ãƒãƒãƒ„ãƒ„ãƒãƒTãƒTãƒTãƒãƒãƒTãƒ„ãƒãƒãƒãƒ\0\0\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0XXX\0\0\0","â–ˆ  \n\râ§—","ãƒˆãƒŒãƒˆãƒ‹ãƒˆãƒŠãƒˆãƒ‹ãƒˆãƒŒãƒˆãƒãƒˆãƒŒãƒˆãƒ‹ãƒˆãƒŒãƒˆãƒ‹ãƒˆãƒŠãƒˆãƒ‹ãƒˆãƒŒãƒˆãƒãƒˆãƒŒãƒˆãƒ‹H\n\0\0\0\0ãƒ’\0\0ãƒ\0\0ãƒŽ\0\0ãƒ\0\0ãƒ’\0\0ãƒ•\0\0ãƒ’\0\0ãƒ\0\0ãƒ’\0\0ãƒ\0\0ãƒŽ\0\0ãƒ\0\0ãƒ’\0\0ãƒ•\0\0ãƒ’\0\0ãƒH\n\0\0\0\n\0\0ãƒ†ãƒ‹ãƒ†ãƒŠãƒ†ãƒ‹ãƒ†ãƒŒãƒ†ãƒ‹ãƒ†ãƒŒãƒ†ãƒ‹ãƒ†ãƒŠãƒ†ãƒ‹ãƒ†ãƒŠãƒ†ãƒ‹ãƒ†ãƒŒãƒ†ãƒ‹ãƒ†ãƒŒãƒ†ãƒ‹ãƒ†ãƒŠH\n\0\0\0\0ãƒ\0\0ãƒŽ\0\0ãƒ\0\0ãƒ’\0\0ãƒ\0\0ãƒ’\0\0ãƒ\0\0ãƒŽ\0\0ãƒ\0\0ãƒŽ\0\0ãƒ\0\0ãƒ’\0\0ãƒ\0\0ãƒ’\0\0ãƒ\0\0ãƒŽI\n\0\0\0\n\0\0ãƒŒãƒ’ãƒŒãƒ•ãƒŒãƒ’ãƒŒãƒãƒŒãƒ’ãƒŒãƒãƒŒãƒŽãƒŒãƒãƒŒãƒ’ãƒŒãƒ•ãƒŒãƒ’ãƒŒãƒãƒŒãƒ’ãƒŒãƒãƒŒãƒŽãƒŒãƒH\n\0\0\0\0ãƒ›\0\0ãƒž\0\0ãƒ›\0\0ãƒ˜\0\0ãƒ›\0\0ãƒ˜\0\0ãƒ•\0\0ãƒ˜\0\0ãƒ›\0\0ãƒž\0\0ãƒ›\0\0ãƒ˜\0\0ãƒ›\0\0ãƒ˜\0\0ãƒ•\0\0ãƒ˜I\n\0\0\0\n\0\0","â–ˆ_@â™¥@","ãƒŽ\0\0ãƒŽ\0\0ãƒŽ\0\0\0\0ãƒŽ\0\0ãƒŽ\0\0ã‚‰\0ãƒŽ\0\0ãƒŽ\0\0ãƒ\0\0ãƒ\0\0ãƒ\0\0\0\0ãƒ\0\0ãƒ\0\0\0\0ãƒ\0\0ãƒ\0\0H\0\0ãƒ„\0\0ãƒ„\0\0ãƒ„\0\0ã‚½ãƒ„\0\0ãƒ„\0\0ã‚½ãƒ„ã‚½ãƒ„\0\0ãƒ\0\0ãƒ\0\0ãƒ\0\0ã‚¹ãƒ\0\0ãƒ\0\0ã‚¹ãƒã‚¹ãƒ\0\0H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0â™¥Uâ™¥ã‚Uã‚Uã™S\0\0ã‚Uã‚Uâ™¥Uâ™¥ã‚Uã‚Uã™S\0\0ã‚Uã‚Uâ™¥Uâ™¥ã‚Uã‚Uã™S\0\0ã‚Uã‚Uâ™¥Uâ™¥ã‚Uã‚Uã™S\0\0ã‚Sã‚S\0\0\0","â–ˆâ–’","ãƒ‹ãƒ‹ãƒˆãƒŒãƒŒãƒŠãƒãƒãƒãƒãƒãƒ‹ãƒ‹V\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0ãƒãƒ›\0\0ãƒ›Tãƒ›ãƒ˜\0\0ãƒ’ãƒŽ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0ãƒˆ2ãƒ’2\0\0ãƒ’2ãƒ’2ãƒŽ2\0\0ãƒ2ãƒˆ2ãƒ2\0\0ãƒ2ã‚¹2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0\0\0\0\0X\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0","\0___â¬‡ï¸n","ãƒŽ\0\0\0\0ãƒˆ\0\0\0\0ãƒ\0\0ãƒ‹ãƒ‹ãƒãƒãƒ‹ãƒ‹TãƒŠãƒŠãƒŒãƒŒãƒŠãƒŠTãƒˆãƒˆãƒˆãƒˆãƒˆãƒˆãƒˆãƒˆT\0\0\0\0\0\0\0\0H\0\0ãƒ\0\0\0\0ã‚¹\0\0\0\0ã‚¯\0\0ãƒ„ãƒ„ãƒ„ãƒ„ãƒ„ãƒ„Tãƒ„ãƒ„ãƒ„ãƒ„ãƒ„ãƒ„Tãƒã‚½ãƒãƒãƒãƒãƒãƒT\0\0\0\0\0\0\0\0I\0\0&â–’\0\0ãƒ•â–ˆ\0\0'â–’X\r\r\r\r\r\rXX\0\0\0\0\0\0\0\0\0\0","\0ðŸ±_","ãƒãƒ’\0\0ãƒ’Tãƒ’\0\0ãƒ„ãƒ•\0\0ãƒ•Tãƒ•\0\0ãƒ†ãƒ˜\0\0ãƒ˜Tãƒ˜\0\0ãƒ›\0\0ãƒ›ãƒ›ãƒ›ãƒ›ãƒ›ãƒ›ãƒ›\0\0\0\0\0\0\0\0\0\0H\r\0\0ã‚ªãƒŠ\0\0ãƒŠTãƒŠ\0\0ã‚«ãƒ‹\0\0ãƒ‹Tãƒ‹\0\0ã‚­ãƒŒ\0\0ãƒŒTãƒŒ\0\0ãƒ\0\0ãƒãƒãƒãƒãƒãƒãƒ\0\0\0\0\0\0\0\0\0\0H\r\0\0##\0#X#\0\0$\0\0$X$\0\0%\0\0%X%\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\r\0\0","\0ðŸ±_","ãƒŒ\0ã‚ªã‚¯ã‚¹ãƒãƒˆãƒŽãƒŽãƒŽãƒˆãƒˆãƒˆãƒŒ\0ã‚¨ã‚±ã‚¹ã‚¿ãƒŠãƒŽãƒŽãƒŽãƒŠãƒŠãƒŠãƒŒ\0ã‚«ã‚µã‚½ãƒ„ãƒŒãƒ’ãƒ’I\0\0ã‚¯ã‚¹ãƒãƒˆãƒŽãƒ˜ãƒŸãƒŸãƒŸãƒ˜ãƒ˜ãƒ˜ã‚±ã‚¹ã‚¿ãƒŠãƒŽãƒ•ãƒ ãƒ ãƒ ãƒ•ãƒ•ãƒ•ã‚µã‚½ãƒ„ãƒŒãƒ’ãƒ›ãƒ¢ãƒ¢H\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ãƒ’Tãƒ’ãƒ’ãƒ’Tãƒ¦ãƒ¦ãƒ¦ãƒ¦ãƒ¦ãƒ¦ãƒ¦ãƒ¦ãƒ¦ãƒ¦TãƒŒ\0ãƒŠ\0ãƒŠ\0ãƒˆ\0ãƒˆ\0ãƒˆ\0ãƒˆ\0ãƒˆ\0ãƒˆ\0ãƒˆ\0ãƒˆ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0ãƒ¢Tãƒ¢Tãƒ¢Tãƒ¢Tãƒ˜ãƒ˜ãƒ˜ãƒ˜ãƒ˜ãƒ˜ãƒ˜ãƒ˜ãƒ˜ãƒ˜Tãƒ„\0ãƒ„\0ãƒ„\0ãƒ„\0ãƒ„\0ãƒ„\0ãƒ\0ã‚½\0ãƒ\0ãƒ\0ãƒ\0ãƒ\0ãƒ\0ãƒ\0\0\0\0\0\0\0\0\0I\0\0XXXXX\r\0\r\0\r\0\r\0\r\0\r\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0","\0_âœ½_","ãƒŽãƒˆãƒãƒŽãƒˆãƒãƒŽãƒŽãƒŽãƒŽãƒŽãƒŽTãƒãƒŠãƒ„ãƒãƒŠãƒ„ãƒãƒãƒãƒãƒãƒTãƒ•ãƒŒãƒˆãƒ•ãƒŒãƒˆãƒ•ãƒ•H\0\0ãƒã‚¹ã‚¯ãƒã‚¹ã‚¯ãƒTãƒTãƒTãƒTãƒTãƒTãƒ„ã‚»ã‚±ãƒ„ã‚»ã‚±ãƒ„Tãƒ„Tãƒ„Tãƒ„Tãƒ„Tãƒ„Tãƒˆã‚¿ã‚µãƒˆã‚¿ã‚µãƒˆTãƒˆTH\0\0XXXXXX\r\r\r\r\r\r\rX\rX\rX\rX\rX\rXXX\0\0\0ãƒ•Tãƒ›ãƒ›Tãƒ›ãƒ›Tãƒ›ãƒ›TãƒŸãƒŸãƒŸãƒŸãƒŸãƒŸãƒŸãƒŸãƒŸTãƒ’\0ãƒŒ\0ãƒ\0ãƒ‹\0ãƒŽ\0ãƒŠ\0ãƒ\0ãƒ‹\0ãƒ’\0ãƒŒ\0ãƒ•\0ãƒ\0ãƒ’\0ãƒŒ\0ãƒ\0ãƒ‹\0H\0\0ãƒˆTãƒ‹ãƒ‹Tãƒ‹ãƒ‹Tãƒ‹ãƒ‹TãƒãƒãƒãƒãƒãƒãƒãƒãƒT\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0XXXXX\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0","\0|âœ½_","\0\0\0\0\0\0ã‚¯ã‚¯ã‚¯ã‚¯ã‚¯T\0\0ã‚³ã‚³ã‚³ã‚µã‚µã‚µã‚·ã‚·ã‚·ã‚·ã‚·T\0\0ãƒãƒãƒãƒˆãƒˆãƒˆãƒ„ãƒ„ãƒ„ãƒˆãƒˆH\0\0ãƒˆãƒ†ãƒˆãƒãƒãƒãƒãƒT\0\0ãƒ„ãƒ„ãƒ„ãƒ†ãƒ†ãƒ†ãƒˆãƒˆãƒˆãƒˆãƒˆT\0\0ãƒŽãƒŽãƒŽãƒ˜ãƒ˜Tãƒ˜ãƒ’ãƒ’ãƒ’ãƒ˜ãƒ˜H\0\0XXXXXXXXX\0\0\0ãƒˆãƒˆãƒ‹ãƒ‹ãƒ‹ãƒ‹ãƒ‹ãƒ‹ã‚½ã‚½ã‚½ã‚½ã‚½ã‚½ãƒ„ãƒ„ãƒ„ãƒ„ãƒ„ãƒ„ãƒ„ãƒ„T\0\0\0\0\0\0\0\0ãƒãƒãƒãƒãƒãƒTH\0\0ãƒ˜ãƒ˜ãƒ›ãƒ›ãƒ›ãƒ›ãƒ›ãƒ›ãƒãƒãƒãƒãƒãƒãƒ’ãƒ’ãƒ’ãƒ’ãƒ’ãƒ’ãƒ’ãƒ’T\0\0\0\0\0\0\0\0ãƒŽãƒŽãƒŽãƒŽãƒŽãƒŽTH\0\0XXXXXX\0\0\0","â–ˆ_â–‘_"}tq={"ã‚½ã‚½ã‚½ã‚¿ãƒ„ãƒ†ãƒˆãƒŠãƒ‹ãƒŒãƒŽãƒã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0H\0\0","ã‚³ã‚¹ã‚¿ãƒ†ãƒŒãƒ’ãƒžãƒ¢ãƒªãƒ¯ãƒ¥ãƒ¥\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0","ã‚¯ãƒˆãƒŸãƒ¯\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0","ãƒ«ãƒ«ãƒ¡ãƒ¡ãƒ’ãƒ’ãƒˆãƒˆãƒ«ãƒ«ãƒ¡ãƒ¡ãƒ’ãƒ’ãƒˆãƒˆã‚¹ã‚¹ã‚«ã‚«ã‚…ã‚…\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I\0\0","ãƒŒ\0\0\0\0\0\0ãƒ›\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I\0\0","ãƒ‹ãƒŒãƒãƒŽãƒ\0\0\0\0\0\0ãƒ›ãƒžãƒŸãƒ ãƒ¡\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0","ã‚­ã‚«ã‚¨ã‚¤ã‚¢ã‚¤ã‚¦ã‚¨ã‚ª\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I\0\0","ãƒŠãƒŠãƒŠãƒŠãƒŠãƒŠãƒ‹ãƒŒãƒãƒŽãƒãƒ•ãƒ›ãƒŸã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0ã‚‰\0H\0\0","ã‚½ã‚±ã‚¦ã£ã‚Œã‚ŒV\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0","h  hYk  kYt  tYp  pYr  rYw  wY@@@@@@@@YXPP@@@@@@@@\0\0","ãƒŽãƒˆãƒŽãƒ˜ãƒŸãƒ¦ãƒŸãƒŠãƒŽãƒ•ãƒ ãƒ•ãƒ ãƒ¦ãƒªãƒ²ãƒªãƒŒãƒ’ãƒ›ãƒ¢ãƒ›ãƒ¢ãƒ©ãƒ¬ãƒƒãƒ¬\0\0\0\0\0\0\0\0\0\0I\0\0","ãƒ¤ãƒ¤\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0","ã‚¦ã‚¤ã‚¢ã‚‡ã‚…ã‚ƒã£ã‚“ã‚½ã‚¹ã‚µã‚±ã‚­ã‚ªã‚¦ã‚¢ã‚…ã£ã‚’ã‚ã‚‹ã‚‰\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I\0\0","ã‚¹ã‚¹ãƒˆãƒŠã‚»ã‚»ãƒŠãƒ‹ã‚½ã‚½ãƒ‹ãƒŒã‚¿ã‚¿ãƒŒãƒãƒãƒãƒãƒŽãƒ„ãƒ„ãƒŽãƒãƒ†ãƒ†ãƒãƒ’ãƒˆãƒˆãƒ’ãƒ•H\0\0","ã‚¹ã‚¹ãƒˆãƒŠã‚»ã‚»ãƒŠãƒ‹ã‚½ã‚½ãƒ‹ãƒŒã‚¿ã‚¿ãƒŒãƒ\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I\0\0","/4444444r\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\n\0\0","â™¥  ðŸ…¾ï¸  â§—  ã‚  ãŠ  ã‘  ã‘  ã‘  ã‘  ã‘  ã‘  ãŠ  ã‚  â§—  ðŸ…¾ï¸  â™¥Y\0\0ã‚†ã‚†ã‚†ã‚†ã®ã¤ã™ã‘ãŠã‚â§—ðŸ…¾ï¸â™¥â™¥â™¥H\0\0","â™¥  ã™  â™¥  ãŠ  â™¥  ã®  ã‚  â§—  â™¥  â™¥  ã™  ðŸ…¾ï¸  â™¥  â™¥  â™¥  ã‚†ã‚†â™¥â™¥â™¥ðŸ…¾ï¸ã™â™¥â™¥â§—ã‚ã‚†â™¥ãŠâ™¥ã™â™¥H\0\0"}