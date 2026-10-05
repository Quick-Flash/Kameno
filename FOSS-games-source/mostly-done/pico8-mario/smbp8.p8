pico-8 cartridge // http://www.pico-8.com
version 43
__lua__
--super mario bros.pico-8 v1.04
--by jadelombax

--to-do
--fix 4-2 vine glitch
--fix blooper collision (v.offset)
--tweak bbill spawning rate
--tweak lakitu
--fix spiny collision
--tweak hammer bros?
--score chaining?

function _init()
 map_tbl,array,entities={},{},{}
 memcpy(vals"32768,8192,8960")
 for i=8192,12501 do
  add(map_tbl,@i\16)
  add(map_tbl,@i%16)
 end
 px9(-28459,mget,mset)
 px9(-27655,sget,sset)
 memcpy(vals"12288,16896,256")
 frobs=0
 spawn"1"
 p=entities[1] --player
 gval,
 plyr,
 mode,
 title,
 lives,
 coins,
 score,
 lvlnum,
 trtimer,
 pipetimer,
 vinetimer,
 sfxtimer,
 topscore,
 questb=
 vals".2,0,0,0,3,0,0,1,0,0,0,0,0"
 ?"⁶!5f5c◝" --turn off btnp repeat
 init_level"1"
 name,pcolors="mario","dhije"
end

function _update60()
 update_game()
 if trtimer>0 and trtimer<=infscrt then
  draw_infoscreen()
 else
  draw_game()
 end
 run_timers()
end

function update_game()
 m28=mapnum==28
 --walking enemy speed
 wedx=questb and .4 or .25
 --enable plyr btn control
 control=(trtimer==0 and not m28 and not title)
 spawn_entities()
 update_entities()
 if puptimer==0 then
  tic+=1
  lvltime()
 --grow/shrink anim.
 elseif p.hp<3 then
  p.sprt=cycle("96,119:103,96,119:103,80:64,119:103,80:64",9,p.hp>1 and 60-puptimer or puptimer)
 end
 if trtimer==0 then
  if startimer==1 then
   playlvlmusic()
  end
  if sfxtimer%16==15 then
   playsfx"4"
  end
  if t==100 then
   playtrack"8"
  end
  --speed up music
  if t==93.75 then
   if startimer<=1 then
    playlvlmusic()
   else
    playtrack'5'
   end
  end
 end
 if lives==0 and trtimer==350 then
  playtrack"7"
 end
 --limit x-pos
 sxlimit,
 pxlimit=128,4
 if lvltype==4 then
  if aget(camx+116,60)==31 then
   p.x=min(p.x,camx+120)
   sxlimit,
   xscroll=lvlwidth-camx,120
  end
  if hitaxe and trtimer<750 then
   if trt==0 then
    xscroll=120
   end
   xscroll-=tonum(xscroll>60)/3
  end
 else
  xscroll=hitpole and 73 or 60
 end
 if p.y<120 then
  camx=max(camx,mid(0,p.x-mid(48,p.x-camx,xscroll),lvlwidth*8-sxlimit))
  p.x=mid(camx+4,p.x,pxlim or lvlwidth*8-pxlimit)
  p.y=min(p.y,pylim or 999)
 end
 worldnum=((lvlnum+3)\4)..'-'..(lvlnum-1)%4+1
 --minus wrld hud
 if(lvlnum==6 and minus) worldnum=" -1"
 --minus wrld access if small
 poke(12543,tonum(lvlnum==2 and p.hp<2))
 --
 topscore=max(topscore,score)
end

function draw_game()
 cls(bgc)
 draw_hud((title or m28) and "" or ceil(t))
 if lvltype>=10 then
  rectfill(vals"0,24,127,124,2")
 end
 draw_entities(0)
 recol()
 map_array()
 if(mapnum==2) map(4,3,1344-camx,28,9,1)
 resetpal()
 draw_messages()
 draw_entities(1)
 if title then
  camera(camx)
  lvlnum=mid(1,lvlnum+(tonum(btnp"1")-tonum(btnp"0"))*4,29)
  plyr=(plyr+tonum(btnp"3" or btnp"2"))%2
  pl=plyr+1
  map(vals"40,4,20,21,11,6")
  --title text
  ?vals"    ᶜfpico-8 2024\n\nᶜ7mario game\n\nluigi game\n\ntop-"..sub('00000'..tostr(topscore,2),-6),47,64
  ?"ᶜfc⁵bgᶜ4\^.\0「<<\0\0\0\0",39,plyr*10+74
  --start game
  if btnp"4" then
   trtimer,
   infscrt,
   title=
   vals"150,150"
   name,
   pcolors=
   split"mario,luigi"[pl],split"dhije,agije"[pl]
  end
  camera()
  if tic\480*btn()>0 or tic==1400 then
   restart()
  end
 end
 if lvlnum==32
 and trt>=450
 and btnp"4" then
  questb=1
  restart()
 end
 memset(vals"24576,0,256")
 memset(vals"32512,0,256")
end

function draw_messages()
 if hitaxe then
  if trt>210 then
  ?'ᶜ7\^j8bthank you '..name..'!'
  end
  if trt>320 then
   ?lvlnum<32 and "\^j3e  but our princess is in\n⁴j  another castle!" or "\^j3e    your quest is over.\n⁴jwe present you a new quest."
  end
  if lvlnum==32 then
   trtimer=max(trtimer,200)
   if trt==450 then
    playtrack"11"
   end
   if trt>=450 then
    ?"press lr buttons\n⁵ejto select a world",32,74
   end
  end
 elseif warpzone and warpzone>0 then
  ?'ᶜ7\^j4dwelcome to warp zone!\n\n\n\n '..split' 4       3       2,¹9 5, 8       7       6'[warpzone]
 end
end

function lvltime()
 dt=0
 if not (lvlselect or title) then
  if trtimer+pipetimer+vinetimer==0 and not m28 then
   dt=.0390625
  elseif hitpole and trt>200 then
   dt=1
   if t>0 then
    addscore(1,x)
    playsfx"12,2"
   end
  end
  t=max(t-dt)
 end
end

function draw_hud(t)
 recol()
 ?name..'          world  time\n'..sub('00000'..tostr(score,2),-6)..'    '..sub("0"..coins,-2)..'    '..worldnum.."    "..t,12,8,7
 spr(vals"254,44,12")
 resetpal()
end

function draw_infoscreen()
 cls()
 draw_hud""
 if lives>0 then
  pal(split(split("4,8,9,10:1,7,9,10",":")[pl]))
  spr(vals"96,50,60")
  ?"ᶜ7\^jbb³iworld "..worldnum.."\^jbf⁵ii    :  "..lives
 else
  ?vals"game over,46,64,7"
 end
end

function clear_entities(except)
 for q in all(entities) do
  if q.id!="1"
  and q.flags&except==0 then
   del(entities,q)
  end
 end
end

function init_level(newlvl)
 frobs,xscroll,dedatexit=0,60,p.hp==0 and lvlnum>1 and mapnum==1
 -- 38 maps+5 backgrounds
 -- 0:blank,1:hills,2:clouds,3:fences,4:coin room
 if newlvl or dedatexit then 
  mapnum=split(dedatexit and "1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,3,8,19,20,21,4,22,6" or "1,28,3,4,5,28,7,8,9,10,11,12,13,28,15,16,17,18,3,8,19,20,21,4,22,28,7,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38")[lvlnum]
  if(lvlnum==6 and minus) mapnum=6
  p.x=0
 end
 if newlvl or dead then
  t=ord("⁴³³⁴⁴³³⁴³³³⁴⁴³⁴³⁴³³⁴⁴³³⁴⁴³⁴³⁴³⁴⁴",lvlnum)*100
 end
 bgnum=ord("(')'*')'**)'(')'**(()*'***')+++++'')''",mapnum)
 spawnpoints={}
 build_level(bgnum,8)
 build_level(mapnum,0)
 resetpal()
 clear_entities"0"
 
 --level start position
 local checkpoint=ord("⁵⁶⁴c⁶⁵⁷c⁶⁶⁴c⁶⁶⁴c⁶⁶⁶⁶⁶⁶cccccccccccccccc",mapnum)*128
 if dedatexit or p.x>=checkpoint and pipetimer+vinetimer==0 then
  camx=checkpoint
  p.x,p.y=camx+24,88
 elseif skyfall then
  camx=split"10,10,0,8,10"[mapnum\4]*128
  p.x,p.y=camx+24,0
 else
  --camx=questb and 0 or 2200 --970
  camx,p.x=0,ord("「「「「「「「「「「「「「「「「「「「「「「「「「「「「▮▮▮▮▮゜゜゜「 ",mapnum)
  p.y=split"92,4,92,44,92,92,228,92,228,4,60,92"[lvltype]
 end
--initial values
 p.hp=max(p.hp,1)
 p.y-=p.hp\2
 p.dx,
 p.dy,
 wframe,
 wtimer,
 jumptimer,
 puptimer,
 startimer,
 firetimer,
 falltimer,
 walltimer,
 infscrt,
 frenzy,
 tic,
 trt,
 fwt,
 pit,
 p.xflip,
 p.crouch,
 skyfall,
 warpzone,
 pxlim,
 pylim,
 dead,
 boss_dead=
 vals"0,0,0,0,0,0,0,0,0,0,0,0,0,0,0"
 playlvlmusic()
 if lvltype==9 then
  playsfx"14,3"
 end
end
-->8
--general functions

function restart()
 p.hp,
 lives,
 coins,
 score,
 title,
 lvlnum,
 trtimer=
 vals"1,3,0,0,1,1,0"
 init_level"1"
 music(-1)
end

function playtrack(n)
 if not title then
  ?"⁶!3200"..tracks[tonum(n*2-1)]
  ?"⁶!3100"..tracks[tonum(n*2)]
  --speed up
  if t<=93.75 and tonum(n)<6 then
   for i=12865,14973,68 do
    poke(i,@i*.667)
   end
  end
  music"0"
 end
end

function playsfx(s)
 if not title then
  local n,c=vals(s)
  c=c or 0
  ?"⁶!"..split"41f0,4234,4278,42bc"[c+1]..soundfx[tonum(n)]
  sfx(60+c)
 end
end

function vals(str)
 return unpack(split(str))
end

function playlvlmusic()
 playtrack(split"1,2,1,4,1,1,1,1,5,3,3,3"[lvltype])
end

--assign list of vals to times
function tval(s)
 local t0,t=0,title and tic or trt
 for i=1,#s,2 do
  local sv,tl=ord(s,i,2)
  tl=tl or 20000
  if(t>=t0 and t<=t0+tl) v=sv
  t0+=tl
 end
 return v
end

--decrement
function dec(v)
 return tonum(v>0)
end

function addscore(n,c)
 n=n or o.points
 local v=split"50,100,200,400,500,800,1000,2000,4000,5000,8000,0"[n]
 if not c then
  spawn(43,o.x+3,o.y-o.ht)
  l.sprt=numsprites[n]
 end
 if n==12 then
  lives+=1
  playsfx"10"
 end
 score+=v>>16
end

function run_timers()
 puptimer-=dec(puptimer)
 startimer-=dec(startimer)
 firetimer-=dec(firetimer)
 pipetimer-=dec(pipetimer)
 vinetimer-=dec(vinetimer)
 falltimer-=dec(falltimer)
 walltimer-=dec(walltimer)
 trtimer-=dec(trtimer)
 sfxtimer-=dec(sfxtimer)
 trt+=tonum(pipetimer+vinetimer+trtimer>0)
end

function recol()
 local colstr=tostr(split"142?8<,12209<<0?6,148<,162036;7?7,142?3=8<;7,14388<;9,14388<;9,05163=97;7?7,00,4882,1302325>82;8?;,134;;89;"[lvltype])
 for i=1,#colstr,2 do
  pal(ord(colstr,i,2))
 end
 pal(10,cycle("9,10,4,10,9",10))
end

function resetpal()
 pal()
 --transparency
 ?"⁶!5f00\0¹²³⁴⁵⁶⁷⁸	\nᵇl"
 palt(0)
 palt(12,true)
 pal(split(lvltype==2 and "3,131,139,4,5,6,7,8,9,137,11,12,134,1" or "3,140,139,4,5,6,7,8,9,137,138,12,134"),1)
end

function cycle(str,frames,timer)
 timer=timer or tic
 local tbl=split(str)
 return tbl[timer\frames%#tbl+1]
end

--get tile id of map array pos.
function aget(x,y)
 local ay,ax=array[y\8],x\8
 return ay and ay[ax] and ay[ax] or 0
end

--get flag data from tile id
function afget(x,y,f)
 if f then
  return fget(aget(x,y),f)
 else
  return fget(aget(x,y))
 end
end

--set array entry
function aset(x,y,v)
 array[y\8][x\8]=v
end

function px9(src,get,set)
 local function vl(l,val)
  local v,i=l[1],1
  while v!=val do
   i+=1
   v,l[i]=l[i],v
  end
  l[1]=val
 end
 local function gv(m)
  local res=$src>>src%1*8<<32-m>>>16-m
   src+=m>>3
   return res
  end
 local function gnp(n)
  local bits=0
  repeat
  bits+=1
  local vv=gv(bits)
  n+=vv
  until vv<(1<<bits)-1
  return n
 end
  local
  w_1,h_1,eb,el,pr,sl,prd=
  gnp"0",gnp"0",gnp"1",{},{},0
  for i=1,gnp"1" do
   add(el,gv(eb))
  end
  for y=0,h_1 do
   for x=0,w_1 do
    sl-=1
    if sl<1 then
     sl,prd=gnp"1",not prd
    end
    local a=y>0 and get(x,y-1) or 0
    local l=pr[a] or {unpack(el)}
     pr[a]=l
    local v=l[prd and 1 or gnp"2"]
    vl(l,v)
    vl(el,v)
    set(x,y,v)
   end
  end
end
-->8
--picomap functions
--encoder:
--level headers trimmed to 2
--bytes, screen delta commands
--encoded in high y values
--decoder:
--v.screen position constant,
--added lookup table for
--commonly-used object types,
--id'd w/nybble instead of byte.
--backgrounds layered in &
--repeated before foregrounds

function build_level(lvnum,rpt)
 if rpt>0 then
  for row=0,13 do
   array[row]={}
  end
 end
 screen_num,screen_ht,bops,map_obs=0,ord(def_str,1,3)
 --lvl data loc.
 local l=loc_tbl[lvnum]
 --reads table values
 local function t(n)
  local v=0
  for i=1,n do
   v+=map_tbl[l]<<4*(n-i)
   l+=1
  end
  return v
 end
 --lvl header
 lvltype,bgc,lvlwidth=t'1',t'1',t'2'*16+16
 while l<loc_tbl[lvnum+1]-1 do
  --obj number & position
  obnum=t'2'
  --most-used object lookup
  if obnum>=128 then
   xpos,ypos=obnum%16,t'1'
   obnum=split"21,45,83,9,24,25,28,15"[obnum\16-7]
  else
   xpos,ypos=t'1',t'1'
  end
  --advance screen number
  if ypos>12 then
   screen_num+=ypos-12
   ypos=t'1'
  end
  xpos+=screen_num*16
  --obj def data
  local scx,scy,ds,vi=ord(def_str,obnum*4+4,4)
  local dw,dh,typ=ds\16+1,ds%16+1,vi\16
  --obj type traits
  local tbl,mso,k={},typ\13,split"¹¹²¹³³,⁷¹²¹³³,¹⁷²¹³³,⁷⁷²¹³³,⁷⁷¹¹²²,⁷¹¹¹⁵⁶,¹⁷¹¹⁵⁶,⁷⁷¹¹⁵⁶,_,⁷¹¹²⁴⁴,¹⁷¹²⁴⁴,⁷⁷¹²⁴⁴,_,⁷¹¹¹⁵⁶,¹⁷¹¹⁵⁶,⁷⁷¹¹⁵⁶"[typ+1]
  for n=1,6 do
   z=ord(k,n)
   add(tbl,({0,1,256,bops,dw,dh,t(z\7)})[z])
  end
  xv,yv,sb,eb,psx,psy=unpack(tbl)
  --total obj w&h
  local tw,th=max(dw+xv,xv*16*mso)-1,max(dh+yv,yv*screen_ht*mso)-1
  --block type
  local fractbits=0
  if obnum>=65 and obnum<=74 then
   fractbits=(obnum-64)/16
  end
  --entities
  if obnum>=75 and obnum<=122  then
   create_spawnpoint()
  end
  --repeat bg objects
  for r=0,rpt do
   local rx=r*48
   for x=0,tw do
    for y=0,th do
     local px,py=(x-dw)%psx,(y-dh)%psy
     local tile=mget(scx+(x>=dw and sb*dw+px+eb*(x\tw*(psx-px)+dw) or x),scy+(y>=dh and sb*dh+py+eb*(y\th*(psy-py)+dh) or y))
     if fget(tile)<128 
     and ypos+y<14 then
      array[ypos+y][xpos+x+rx]=tile+fractbits
     end
    end
   end
  end
 end
end

function map_array()
 local cx=camx\8
 for row=0,13 do
  for col=0,16 do
   mset(111+col,row,array[row][col+cx])
  end
 end
 map(111,0,-(camx%8),12)
end

-->8
--entity system functions

function create_spawnpoint()
 --enemy number
 local en=obnum-74
 --2nd quest enemy types
 if questb and en<4 then
  en+=20
 end
 --create
 add(spawnpoints,{entnum=en,x=xpos*8,y=ypos*8,ents=0,xv=xv,yv=yv})
end

function spawn_entities()
 spawnrange=lvltype==4 and 384 or 136
 for i=1,#spawnpoints do
  sp=spawnpoints[i]
  if sp.ents==0
  and (sp.entnum==9 and sp.x>=camx or sp.x>=camx+128)
   and sp.x<camx+spawnrange then
   local id,s=unpack(split(split(entity_obs,":")[sp.entnum]))
   _cx,
   _cy,
   _xv,
   _yv=
   sp.x+4,sp.y+4,sp.xv,sp.yv
   for i=1,#s,2 do
    inum=i\2
    local xo,yo=ord(s,i,2)
    spawn(id,sp.x+xo,sp.y+yo)
	   sp.ents+=1
   end
  end
 end
end

function spawn(_id,_x,_y,_dx,_dy)
	local _fn=entity_list[_id*2-1]
	local evals=split(entity_list[_id*2])
	local fo=evals[1]&.125
	if (evals[1]&.5==0 or lvlnum>=19 or questb)
	and not (_fn==shell and lvlnum==7)
	and (fo==0 or fo>frobs) 
	then
	 add(entities,
	 {
	 id=_id,
	 fn=_fn,
	 x=_x,
	 y=_y,
	 grnd=0,
	 t=0,
	 hit_timer=0,
	 cx=_cx,
	 cy=_cy,
	 n=inum,
	 xv=_xv,
	 yv=_yv
 --	spawnpoints[e.spnt].ents-=1
	 })
	 l=entities[#entities]
	 frobs+=fo
		for i=1,15 do
	  l[split"flags,hp,points,sprt,col,dx,dy,w,ht,g,lyr,cdt,bdy,t2,t3"[i]]=evals[i]
	 end
	 l.dx=(_dx or l.dx)*(l.flags&32>0 and wedx or 1)
	 l.dy=_dy or l.dy
	 if(l.fn==shell)_set"l,chain,0"
	end
end

function update_entities()
 fireballs,
 spinies=0,0
	for i=1,#entities do
		enum=i
		e=entities[i] --current entity
		if e and (e_id"1" or p.hp>0 or pit) and (puptimer==0 or e_id"43") then
			edx,edy=0,0
			if e_id"28" then
				e.num=i
			end
			if e.g!=0 and not e_id"1" then
				_gravity()
			end
			if e_flag"128" then
			 if (e.t3 and e.t3>=0) or not e.t3 then
				 _mapcol()
			 end
			end
			if e_flag"64" then
				_entcol()
			end
			if e.fn then
				e.fn()
			end
			if e.y<128 then
			 e.x+=e.dx+edx
			end
			e.y+=e.dy+edy
			--countdown timer
			if e.cdt and e.cdt>0 then
				e.cdt-=1
				--emerging from tile
				if e.cdt==900 then
					_set"e,lyr,1,cdt,-1"
					if e.fn==powerup then
						_set"e,flags,128,dx,.5,dy,0,g,1"
						if e_id"20" then
							_set"e,g,.5,bdy,-1.5"
						elseif e_id"19" then
							_set"e,dx,0"
						end
					end
				end
			end
			if e_flag"1" then
				e.xflip=e.dx>0
			end
			e.t+=1
			if (e.t2) e.t2+=1
			if (e.t3) e.t3+=1
		end
	end
	fbc,spc=fireballs,spinies
	for e in all(entities) do
		if e.cdt and e.cdt==0
		 or (lvlnum!=16 and lvlnum!=28 and lvlnum!=32 and abs(e.x-(camx+64))>spawnrange+32)
		 or (e.y>255 and e.id!="1") then
		 del(entities,e)
		end
	end
	if hitpole or hitaxe then
	 clear_entities".25"
	end
end

function draw_entities(n)
 p.col=({pcolors,"hoijd"})[p.hp\3+1]
 if p.hp==3 and puptimer>0
 or startimer>0 then
  local ti=abs(startimer-50)<50 and 6 or 3
  p.col=split"icgi,idgi,daii"[(puptimer>0 and puptimer or startimer)\ti%3+1]
 end
 
 for i=#entities,1,-1 do
  e=entities[i]
  if e.lyr==n then
   local ecx,yos=e.x-camx,e.ht\15*8
   --if(e_id"50" and not e.cdt)yos=8
   
   --scales
   if e_id"28" then
    line(ecx,e.cy+12,ecx,e.ry+10,7)
   end
   --bowser
   if e_id"40" and e.hp<1 and lvlnum<32 then
    _set"e,col,e677,w,8"
    e.sprt=split"107,93,95,125,124:108,148:132,145:130"[lvlnum\4]
   end
   --recolor
   for i=1,#e.col do
    pal(i,ord(e.col,i))
   end
   mspr(e.sprt,ecx-ceil(e.w/8)*4,e.y+yos-ceil(e.ht/8)*4+12,e.xflip,e.yflip)
   pal(split"1,2,3,4,5")
   --wings
   if e.fn==shell and e.bdy then
    spr(e.wspr,ecx-4,e.y+4,1,1,e.xflip)
   --held hammer
   elseif (e_id"11" or (e_id"40" and lvlnum>20)) and e.t2<30 then
    hz=tonum(e.fn==bowser)*3
    spr(151,ecx-4-hz,e.y+2-hz,1,1,e.xflip)
   end
  end
 end
end

--multi-sprite: draws grid of
--sprites l-r, bottom-top

function mspr(s,x,y,fx,fy)
 local tbl,w,xi,yi=split(s,":"),ceil(e.w/8),1,-1
 if fx then
  x+=w*8-8
  xi=-1
 end
 if fy then
  y-=(#tbl-1)\w*8
  yi=1
 end
 for i=1,#tbl do
  local k=i-1
  spr(tbl[i],x+k%w*8*xi,y+k\w*8*yi,1,1,fx,fy)
 end
end

-->8
--entity functions

--1 player
function player()
 if pipetimer+vinetimer==0 then
  lr=tonum(_btn"1")-tonum(_btn"0")
  _set"e,lyr,1"
  if e.hp>=2 then
   e.ht=e.crouch and 7 or 15
   atbl=split"80:64,81:65,82:66,83:67,84:68,85:69,87:71,73:70,74:66,89:70,90:70,105:66,106:66,121:66,122:66"
  else
   _set"e,ht,7,crouch"
   atbl=split"96,97,98,99,100,101,96,102,118,112,113,114,115,116,116"
  end
  if e.hp>0 then
   if lr!=0 and
   not (e.grnd and e.crouch) then
    xdir=lr
    e.xflip=lr<0
   else lr=0
   end
   --land or water
   accel,
   e.g,
   inwater=
   vals(lvltype<10 and ".04,1" or ".02,.125,1")
   --crouching
   if e.hp>1 and e.grnd then
    if _btn(⬇️) and not e.crouch then
     e.y+=4
     _set"e,ht,7,crouch,1"
    elseif e.crouch and not _btn(⬇️) then
     e.y-=4
     e.ht,
     e.crouch=15
    end
   end
   if e.hp==3 and _btnp"5"
   and fbc<3
   and not onvine
   and not e.crouch then
    local xo=e.xflip and -2 or 2
    spawn(33,e.x+xo*2,e.y-3,xo,2)
    playsfx"3"
    --spawn("hammer",e.x,e.y-3,xo/2)
    firetimer=8
   end
   if firetimer>0 and (e.grnd or not inwater) and not hitpole then
    atbl=split("86:70,72:70,86:70,88:70,104:70,120:70,87:71",",",_)
   end
   --running & max velocity
   if (e.grnd) max_xvel=_btn"5" and 1.3125 or .8
   --running over gaps
   if _btn"5"
   and falltimer*e.dy>0 then
    e.y=e.y\4*4
   end
   --jumping/swimming
   if _btnp"4" then
    if inwater then
     _set"e,dy,-.8"
     jumptimer=6
     playsfx"8,1"
    elseif e.grnd then
     e.dy=-2-abs(e.dx)\1.2/3
     jumptimer=6
     playsfx"1,1"
    end
   end
   
   if inwater then
    max_xvel=e.grnd and .6 or .75
	   _rndspawn(1,50,70,44,e.x,e.y)
    e.dy=max(-1,e.dy)
    if e.y<9 then
     _set"e,g,1"
    end
    if e.grnd then
     if btnp"4" and e.crouch then
      e.y-=4
      _set"e,ht,15,crouch"
     end
    end
    if not e.grnd then
     aframe=10+jumptimer\6%3*2+tic\6%2
    end
   else
    if e.dy<0 and jumptimer<25 then
     if _btn"4" then
      _set"e,g,.2"
     end
     if jumptimer==7 then
      aframe=5
     end
	   end
	  end
	  --lr control & acceleration
   e.dx=mid(-max_xvel,e.dx+lr*accel,max_xvel)
	  jumptimer=min(jumptimer+1,36) 
   if e.grnd then
    --walking animation
    if e.dx!=0
    and walltimer<20 then --minus
     aframe=split"2,3,4"[wframe+1]
     wtimer+=1
     if wtimer>3/max(.5,abs(e.dx)) then
      wframe+=1
      wframe%=3
      wtimer=0
     end
     --standing
    else aframe=1
    end
    --friction
    if lr==0 then
     e.dx*=.92
     xdir=0
    end
    --skidding
    if xdir*e.dx<0 then
     aframe=6
					e.dx*=.98
    end
    if abs(e.dx)<accel then
     _set"e,dx,0"
    end
   end
   --whirlpools
	for i=-.5,5 do
	 for j=0,1 do
	  if aget(e.x+4-mapnum\8,e.y-j*8)==190.5+i then
	   edx,
	   e.g=i*-.5,.3125
	  end
	 end
	end
   --castle mazes
   if _aget"0,0,207" then
    local v=tonum(split(mazetable[lvlnum\10])[e.x\128+1])*128
    e.x+=v
    camx+=v
   end
	--warp zones
	  if e.x>lvlwidth*8-64
	  and not warpzone then
	  	warpzone=split("01000000000002000000000000000000000300",1)[mapnum]
	   if warpzone>0 then
	    clear_entities"128"
	   end
	  end
	  --minus
	  if mapnum==2
	  and _aget"2.5,0,255"
	  and walltimer==0 then
	   walltimer=170
	  end
	  if walltimer>0 then
	   _set"e,ht,7"
	  end
	  if walltimer>20 then
	   _set"e,ht,7,dx,.5,dy,0,y,20.5,crouch"
	  end
	  
	  e.grnd=_
	  _gravity()
	  _entcol()
	  _mapcol()
	  e.sprt=atbl[aframe]
   
   if trtimer+t==0
   or e.y>150 and lvltype!=9 then
    pit=1
    _kill_player()
   end
   if e.hit_timer%2>0 then
    e.sprt=0
   end
   if _aget"0,0,255" then
    frenzy=_
   end
   
  else --if killed
   _set"e,sprt,117"
   _gravity()
  end
  
  if e.crouch then
   e.sprt=atbl[7]
  end
  if e.hit_timer>0 then
   e.hit_timer-=1
  end
 end
 _usepipes()
 _usevines()
 _transitions()
end

--2
function goomba()
 _lvlcol"04?9,>26=,@doi,efgg,@doi"
 e.xflip=cycle("0,1",8)*e.dx!=0
end

--3
function shell()
 if not e_id"4"
 and not e_id"5" then
  _lvlcol"ai,bd,ai,ai,ai,ai"
 end
 a1,a2,a3="91:75,92:76","93","77,93"
 if e_id"8" then
  a1,a2,a3="78,94","95","79,95"
 end
 if e.bdy then
  e.wspr=cycle("165,166",8)
  _walk_anim(a1,8)
  local zv=cos(e.t/400)/2
  if e_id"5" then
   e.dy=zv
  elseif e_id"6" then
   e.dx=-zv
  end
 else
  if e.dx!=0 and abs(e.dx)<2 then
   _walk_anim(a1,8)
   if e_id"4" and e.grnd
   and not afget(e.x+e.dx,e.y+8,0) then
    e.dx*=-1
   end
  else
   e.sprt=a2
   if e.dx==0 then
    if e.t>=360 then
     e.sprt=cycle(a3,4)
    end
    if e.t==420 then
     e.dx=_pseek(questb and .4 or .25)
    end
   end
  end
 end
end

--4
function spiny()
 if not e.cdt then
  e.sprt=cycle(e.dx==0 and "109,110" or "125,126",8)
 end
 _turn()
 spinies+=1
end

--5
function piranha()
 if lvlnum>1 then
  local ecs=e.cy+16
  _lvlcol"ai,bd,ai,ad,ai,ai,ai"
  e.sprt=cycle("144:128,144:206",12)
  e.y=mid(e.cy,e.y,ecs)
  e.t=max(e.t-e.y\ecs*2)
  if e.t==0 and abs(e.x-p.x)>13 then
   _set"e,dy,-.5"
  elseif e.t==120 then
   _set"e,dy,.5"
  end
 end
end

--6
function platform()
 _set(e_id"29" and "e,sprt,173:173:173,w,24" or "e,sprt,189:189:189,w,24")
 if lvltype==4 or lvlnum>18 or questb then
  _set(e_id"29" and "e,sprt,173:173,w,16" or "e,sprt,189:189,w,16")
 end
 if e_id"23" then
  e.dx=-cos(e.t/300)/3.2
 elseif e_id"24" then
  e.dy=cos(e.t/400)/2
 elseif (e_id"25" or e_id"26") then
  e.y=(e.y+8)%128-8
 elseif e_id"27" then
  e.dy=e.ld and 1 or 0
 elseif e_id"28" then
  e.x=e.cx+e.n*e.xv*8
  o=entities[e.num+1-2*e.n]
  if e.y>e.cy+68 or o.y>e.cy+68 then
   if e.g+o.g==0 then
    addscore(7,0)
    spawn(43,p.x+3,p.y-p.ht)
			 _set"l,sprt,196:201"
			end
   _set"e,g,1"
   e.dy=abs(e.dy)
  else
   if e.ld then
    o.dy=-e.dy
    o.y=(e.cy+36)*2-e.y
   elseif not o.ld then
    e.dy*=.9
   end
   e.ry=e.y
  end
 end
 e.y,e.ld=min(e.y,192)
end

--7
function hammer()
 e.sprt=cycle("151,152,153,154",4)
end

--8
function fireball()
 e.sprt=cycle("155,156,157,158",4)
 fireballs+=tonum(e_id"33")
 if not e_id"33" then
  local cyc=(e.yv*2-1)*e.t/240
  e.x=e.cx+e.n*cos(cyc)*4
  e.y=e.cy+e.n*sin(cyc)*4
 end
end

--9
function podoboo()
 e.y=min(e.y,150)
 if _rndtimer(vals"1,120,100") then
  _set"e,dy,-4"
 end
 e.yflip=e.dy>0
end

--10
function cannon()
 if abs(camx+64-e.x)<68
 and abs(e.x-p.x)>12 then
  _rndspawn(1,150,100,13,e.x,e.y+1,_pseek".8")
 end
end

--11
function cannonfrenzy()
 if frenzy then
  e.x=p.x
  _rndspawn(1,150,100,13,camx+144,ceil(rnd(11))*8+12,-.8)
 end
end

--12
function bulletbill()
 _lvlcol"@e,,@e,,@e,@e,,em"
 if e.t==1 then
  playsfx"13,3"
 end
end

--13
function cheep()
 if not e.cdt then
  e.sprt=cycle("111,127",8)
  if not e_id"54" then
   e.dy=cos(e.t/240)/6*e.yv
  end
 end
end

--14
function cheepfrenzy()
 if frenzy then
  e.x=p.x
  local xp=rnd(100)
  _rndspawn(1,30,60,54,p.x-60+xp+tonum(xp>52)*32,100)
 end
end

--15
function blooper()
 if not e.cdt then
  _set"e,dx,0,dy,.4"
  e.sprt=(e.t>24 and e.t<48)
  and "0:133" or "148:132"
  if e.y>p.y-(p.ht>7 and 12 or 8) and e.t>40 then
   _set"e,t,0"
   if abs(p.x-e.x)>24 then
    e.v1=_pseek".6"
   end
  end
  if e.t<=24 then
   _set"e,dy,-1"
   if e.x>=camx-12 then
    e.dx=e.v1 or -.6
   end
  end
  e.y=mid(16,e.y,108)
 end
end

--16
function lakitu()
 e.d=e.d or -1
 if frenzy then
  _set"e,sprt,124:108"
  if(e.t<30 or spc==4) _set"e,sprt,124"
  local lvp=e.x-p.x
  if lvp<-32 then
   e.d=1
  elseif lvp>56 then
   e.d=-1
  end
  if p.x-camx>60 and lvp<=32 then
   e.dx=min(e.dx+.0625,lvp>30 and 1 or 2)
  else
   e.dx=mid(-.25,e.dx+e.d*.02,.25)
  end
  _rndtimer(vals"1,90,60")
  if e.t==30 and spc<4 then
   spawn(9,e.x,e.y-4)
   spinies+=1
  end
 else
  if e.cdt<0 then
   _set"e,dx,-.5"
  elseif e.cdt==1 then
   frobs,frenzy=0,1
   spawn(10,camx+144,20)
  end
 end
 e.y=min(e.y,192)
end

--17
function hammerbro()
 if e.cdt<0 then
  e.dx=sin(e.t/240)/6
  e.sprt=cycle("145:130,146:130",8)
  e.xflip=_pseek"1">0
  _rndtimer(vals"2,45,90")
  if e.t2<30 then
   e.sprt=cycle("129:131,147:131",8)
  elseif e.t2==30 then
   spawn(31,e.x,e.y-10,_pseek".6")
  end
  if e.grnd and _rndtimer(vals"3,200,80") then
   e.hb=ceil(rnd(3))*2
   if e.y==24.5 then
    hbt=split"0,0,-1,-30,-1,-44"
   elseif e.y==56.5 then
    hbt=split"-3,-22,0,0,-1,-30"
   elseif e.y>60 then
    hbt=split"-3,-22,-3,-22,0,0"
   end
   e.dy=hbt[e.hb-1]
   e.t3=hbt[e.hb]
  end
 end
 hbt=e.t3
end

--18
function firebreath()
 e.yflip=tic%8<4
 if abs(p.y-e.y)<1
 or abs(e.y-55)>14
 or e.t==60 then
  _set"e,dy,0"
 end
end

--19
function bowser()
 if e.hp>0 and not hitaxe then
  e.sprt=cycle("176:177:160:161,176:178:160:161",8)
  e.flags=e.y>54 and 214.25 or 86.25
  e.xflip=e.x<p.x
  --horiz.movement
  e.z=e.z or .05
  if e.x<p.x then
   _set"e,dx,.25"
  else
   local q=e.x-e.cx
   if _rndtimer(vals"1,240,80") then
    e.z*=-1
   end
   if abs(q)>30 then
    e.z=sgn(q)*.05
   end
   e.dx=mid(-.2,e.dx-e.z,.2)
   --jumping
   if e.grnd and _rndtimer(vals"2,180,60") then
    _set"e,dy,-2"
   end
   --hammers
   if lvlnum>20 and e.t2>15 and e.t2<37 and e.t3%5==0 then
    spawn(31,e.x,e.y-4,-.75)
   end
   --breathing fire
   _rndtimer(vals"3,90,120")
   if e.t3<30 then
    e.sprt=cycle("176:177:162:161,176:178:162:161",8)
   elseif e.t3==30 then
    spawn(39,e.x+_pseek"8",e.y-2,-.75,sgn(p.y-e.y)/2)
    playsfx"17"
   end
  end
 else
  --falling into lava
  if trtimer==900 then
   _set"e,dx,0,dy,0,g,0"
  elseif trtimer==800 then
   _set"e,flags,.25,g,.3"
   playsfx"9"
  end
 end
end

--20
function block()
 _lvlcol"do,b@,do,f@,do,do,do,do,do,do,do"
 e.sprt=e.v1
 if e.cdt==5 then
  _set"e,dy,1"
 end
 if e.cdt==1 then
  local ex,ey=e.x,e.y
  local v=aget(ex,ey)%1
  if v>0 then
   local puptype=puptable[v*16]
   if puptype=="powerup" then
    puptype=18+p.hp\2
   end
   if v==.25 then
    spawn(49,ex,ey)
   end
   if puptype!=17 then
    spawn(puptype,ex,ey)
   end
  end
  aset(ex,ey,e.v2)
 end
end

--21
function spring()
 _lvlcol"d,b,d,f,d,d,d,f"
 mvs=e.y-(p.y+p.ht/2)
 if e.ld then
  p.dy=min(p.dy,.8)
  p.dx*=.5
 --mario's feet vs.comp.spring height
  if mvs>=0 then --8,6,4,2,0
   e.sprt=split"171,170:168,169:167,169:167,169:167"[1+mvs\2.5]
   if mvs<=1 then --"170,169,168:167,168:167,168:167"
    p.dy=_btn"4" and -6 or -3.6
   end
  end
 else
  _set"e,sprt,169:167"
 end 
 _set"e,ld"
end

--22
function powerup()
 if e_id"19"
 or e_id"20" then
  e.col=split"ica,ida,daa"[tic\3%3+1]
 end
end

--23
function explosion()
 e.sprt=cycle("138,137,136",e_id"42" and 8 or 2,e.t)
end

--24
function floatynum()
 e.dy=-e.cdt/100
-- e.x+=p.dx
end

--25
function bubble()
 if e.y<14 then
  _set"e,cdt,0"
 end
end

--26
function debris()
 _lvlcol"d,b,d,f,d"
end

--27
function coin()
 e.sprt=cycle("192,193,194,195",3)
 if e.cdt==1 then
  spawn(43,e.x+3,e.y-e.ht)
 end
end

--28
function cointimer()
 if aget(e.x,e.y)==3 then
  aset(e.x,e.y,6.6875)
 end
end

--29
function poleflag()
 e.dy=hitpole or 0
end

--30
function castleflag()
 if trtimer>0 and t==0 then
  e.y=max(e.y-.5,52)
 end
end

--31
function flagscore()
 e.sprt=numsprites[fscore]
 e.y=max(e.y-1,21)
end

--32
function vine()
 if e.t<192 then
  if e.t==0 then
   e.cy=e.y
  end
  if e.t%32==31 then
   aset(e.x,mid(0,e.cy-e.t/4,104),175)
   e.sprt="159:"..e.sprt
   e.y+=8
  end
 else
  _set"e,dy,0"
 end
end

-->8
--entity sub-functions

--aget for entity pos.
function _aget(s)
 local a,b,c=vals(s)
 return aget(e.x+a,e.y+e.ht*b)==c
end

--set entity properties
function _set(s)
 local tbl=split(s)
 local t1=tbl[1]
 _t=t1=="o" and o or t1=="l" and l or e
 for i=2,#tbl,2 do
  _t[tbl[i]]=tbl[i+1]
 end
end

--direction to player
function _pseek(spd)
 return sgn(p.x-e.x)*spd
end

--spiny turn to plyr on landing
function _turn()
 if e.landed then
  e.dx=_pseek(abs(wedx))
 end
end

--assign spr color per lvl type
function _lvlcol(s)
 e.col=split(s)[lvltype] or e.col
end

function _rndspawn(tnum,delay,avgframes,id,x,y,dx,dy)
 if _rndtimer(tnum,delay,avgframes) then
  if e_id"55" then
   dx=sgn(p.x-x)*rnd()
  end
  spawn(id,x,y,dx,dy)
 end
end

function _rndtimer(tnum,delay,avgframes)
 if ({e.t,e.t2,e.t3})[tnum]>delay and rnd()<1/avgframes then
  _set(split("e,t,0:e,t2,0:e,t3,0",":")[tnum])
  return 1
 end
end

function _btn(n)
 return title and tval"\0⁸\0か\0か\0❎²░□⁷²⁵\0「¹⁶\0⁷▮⁵□⁵²²\0(²⁸□ᵇ²1\0	¹\r■◀¹■■⁶¹¹\0¥²\r\"⁘2ᶠ²D□■²E\0▒\0"&2^n>0
 or control and btn(n)
end

function _btnp(n)
 return title and tval"\0か\0か\0か\0░▮¹\0000▮¹\0;▮¹\0Q▮¹\0&▮¹\0A▮¹\0R▮¹\0か\0"==16
 or control and btnp(n)
end

--current entity id
function e_id(s)
 return tostr(e.id)==s
end

--other entity id
function o_id(s)
 return tostr(o.id)==s
end

function e_flag(n)
 return e.flags&n>0
end

function o_flag(n)
 return o.flags&n>0
end

function _gravity()
 e.dy=min(e.dy+gval*e.g,e_id"33" and 1.6 or 2.25)
end

--entity map collision
function _mapcol()
 local ewd,eht=e.w/2,e.ht/2
 local ew,eh=ewd-.01,eht-.01
 prevgrnd,e.landed=e.grnd
 if (not e_id"1") e.grnd=_
 for h=1,3 do
  local i=split"0,-1,1"[h]
  --y-axis
  xget,yget=e.x+ew*i,e.y+sgn(e.dy)*eh+e.dy
  if afget(xget,yget)&3>0 then
   --'soft-edge tile collision'
   --if e.x%8<z or e.x%8>z then
   --e.dx=....
   --else  
   if e_id"1" then--if e is plyr
    _hitblock()
   end
   if afget(xget,yget,0)
   or e.dy<0 then --invisible blocks
    local down=e.dy>0
    if e_id"1" and down then
     falltimer,
     stompchain=4,0
    end
    e.grnd,
    e.y=down,(e.y+e.dy)\8*8+(down and 8-eht or eht)
    _set"e,dy,0"
    if e_id"9" then
     if e.dx==0 then
      e.dx=_pseek".25"
     end
    end
   end
   if e.grnd then
    if prevgrnd then
     e.dy=e.bdy or 0
    else
     _set"e,landed,1"
    end
   end
  end
  if e_id"1" and aget(xget,yget)==142 then
   _getcoin()
   aset(xget,yget)
  end
  --x-axis
  xget,yget=e.x+sgn(e.dx)*ew+e.dx,e.y+eh*i
  if e_id"1" and e.grnd and afget(e.x-3,e.y-1,0) then
   e.dx=0
   e.x+=.2
  elseif afget(xget,yget,0) then
   e.x=(e.x+ew+e.dx)\8*8-sgn(e.dx)*ewd
   if e_id"1" then
    _set"e,dx,0"
   elseif e_id"33" then
    _set"e,dx,0,cdt,0"
    spawn(41,e.x,e.y)
    playsfx"7"
   else
    e.dx=-e.dx
    if abs(e.dx)==2 then
     playsfx"7"
    end
   end
  end
  if e_id"1" and aget(xget,yget)==142 then
   _getcoin()
   aset(xget,yget)
  end
 end
end

--entity collision
function _entcol()
 for i=1,#entities do
  if i!=enum then
   o=entities[i]
   if abs(e.x-o.x)*2<e.w+o.w
   and abs(e.y+e.dy-o.y-o.dy)*2<e.ht+o.ht then
    --block hitting entity
    if e.fn==block then
     if o.fn==powerup then
      _set"o,dy,-2"
      if sgn(e.x-o.x)==sgn(o.dx) then
       o.dx*=-1
      end
     elseif o_flag"64" then
      if o_id"9" then
       _set"o,dy,-2"
      elseif not o_id"31" then
       _defeat_enemy()
       addscore()
      end
     end
    end
    --fireball hitting enemy
    if e_id"33" then
     if o_flag"64" then
      spawn(41,e.x,e.y)
      playsfx"7"
      _set"e,cdt,0"
      if o_flag"4" then
       if o_id"40" then
        o.hp-=1
      
        if o.hp==0 then
         o.x+=4
         _defeat_enemy()
         addscore()
         boss_dead=1
         playsfx"9"
        end
       else
        _defeat_enemy()
        addscore()
        playsfx"5"
       end
      end
     end
    end
    if e_id"1" then
     --moving platforms
     if o.fn==platform
     and e.dy>=o.dy
     and e.y<=o.y-e.ht/2-2 then
      e.dy=o.dy
      _set"e,grnd,1"
      _set"o,ld,1"
      if o_id"27" then
       _set"e,dy,1"
      elseif o_id"28" then
       e.dy+=.01
       o.dy+=.01
      elseif o_id"29" then
       _set"o,dx,.5"
      end
      e.y,edx=o.y-o.ht/2-e.ht/2,o.dx
     end
     if o.fn==spring then
      _set"o,ld,1"
     end
     --powering up
     if o.fn==powerup then
      if o_id"18"
      or o_id"19" then
       playsfx"11,3"
       if e.hp==1 then
        e.y-=4
        _set"e,hp,2,ht,16"
        puptimer=60
       elseif e.hp==2
       and o_id"19" then
        _set"e,hp,3"
        puptimer=60
       end
      elseif o_id"20" then
       startimer=720
       playtrack"5"
      end
      addscore()
      _set"o,cdt,0"
     end
     --hitting enemies w/star
     if startimer>0 and o_flag"2" then
      _defeat_enemy()
      addscore()
      playsfx"5"
     end
     --colliding w/enemy
     if o_flag"16" then
      --if stompable
      if o_flag"8"
      and e.y+e.ht/2<o.y-o.ht/2+2
      and e.dy>0 then
       _set"e,dy,-1.5"
       _set"o,g,1"
       if o_id"2" then
        _set"o,flags,128,cdt,48,dx,0,sprt,123"
        o.x\=1
        addscore(min(stompchain+2,12))
        stompchain+=1
        --if shelled enemy
       elseif o.fn==shell then
        --if not in shell
        if o.bdy or (abs(o.dx)>0 and abs(o.dx)<1) then
         addscore(min(stompchain+2,12))
        end
        if o.bdy then
         _set"o,dy,0,g,1,bdy"
         o.dx=sgn(o.dx-.1)/4    
        elseif (abs(o.dx)>0 and abs(o.dx)<1) then
         _set"o,dx,0,t,0"
         o.x\=1
        --stomp on shell
        else
         addscore(5)
         o.dx=sgn(o.x-p.x)*2
         playsfx"5"
        end
       else --stomp on gen.enemy
        _defeat_enemy()
        addscore()
       end
       playsfx"6"
      -- kicking shell
      elseif o.fn==shell
      and o.dx==0
      and not o.bdy then
       addscore(4)
       o.dx=sgn(o.x-p.x)*2
       playsfx"5"
       _set"o,t,0"
      else
       --if hurt by enemy
       if e.hit_timer+startimer==0
       and o.t>2 then
        e.hp-=e.hp==3 and 2 or 1
        if e.hp<1 then
         _kill_player()
        else
         e.y+=4*tonum(not e.crouch)
         _set"e,ht,8,hit_timer,60"
         puptimer,
         sfxtimer=60,48
        end
       end
      end
     end
    --shell hitting enemies
    elseif e.fn==shell
    and abs(e.dx)==2 
    and o_flag"2" then
     addscore(min(e.chain+5,12))
     _defeat_enemy()
     e.chain+=1
     playsfx"5"
    --avoiding other enemies
    elseif e_flag"32"
    and o_flag"32" 
    and abs(e.x+e.dx-o.x-o.dx)<=abs(e.x-o.x) then
     e.dx*=-1
    end
   end
  end
 end
end

--powerup tbl
puptable=split"17,17,powerup,17,powerup,20,21,22,17,21,17"

function _hitblock()
	local bx,by=xget\8*8,yget\8*8
	if e.dy<0 then
		local v=aget(xget,yget)
		playsfx"7"
		--if potential item block
		if fget(v,1) then
			local fv=v%1\.0625
			--if coin above or in block
			local ca=aget(bx,by-8)==142
			if ca or puptable[fv]==17 then
				_getcoin()
				spawn(17,bx+4,by-4)
				if ca then
					aset(bx,by-8)
				end
			end
			spawn(16,bx+4,by+4)
			if fv>0 then
				--if contains item
				if fv==4 or fv==11 then
					_set"l,v1,6,v2,3"
				else
					_set"l,v1,3,v2,3"
					if fv>2 and fv!=9 then
						playsfx"15,1"
					end
				end
				aset(xget,yget,v%1)
			else
				--if just bricks
				aset(xget,yget)
				--if powered up
				if e.hp>1 then
					_set"l,v1,0,v2,0"
					for i=0,3 do
						spawn(45,bx+i%2*4+4,by+i\2*4+2,split"-.5,.5,-.5,.5"[i+1],-2.4+i\2)
					end
					addscore(1,0)
					playsfx"7,1"
					playsfx"18"
				else
					--if small
					_set"l,v1,6,v2,6"
					playsfx"7"
				end
			end
		end
	end
end

function _getcoin()
 coins+=1
 addscore(3,0)
 playsfx"16,2"
 if coins==100 then
  coins=0
  lives+=1
  playsfx"10,1"
 end
end

function _kill_player()
 _set"e,hp,0,dx,0,dy,-2,g,.6"
 lives-=1
 dead,
 trtimer,
 infscrt=1,vals(lives>0 and "400,150" or "600,350")
 playtrack"6"
end

function _defeat_enemy()
 _set"o,dx,0,dy,-1,g,1,yflip,1,flags,0,bdy"
 if lvltype>=10 then
  _set"o,dy,-.25,g,.2,cdt,500"
 else
  o.cdt=o_id"12" and 0 or 99
 end
 if o.fn==shell then
  o.sprt=e_id"8" and "95" or "93"
 end
 if o_id"10" then
  o.cdt,frenzy=899
 end
end

function _walk_anim(str,frames)
 --if e.dx!=0 and e.grnd then
  e.sprt=cycle(str,frames)
 --end
end

function _usepipes()
 entry=split(pipetable[lvlnum],":")
 for i=1,#entry do
  ent,
  pxi=split(entry[i])
  --enter vert.pipe
  if mapnum==ent[1] and p.grnd then
   if (p.x-6)\4==ent[2]*2
   and _aget"-6,.5,19"
   and _btn"3" then
    pxi,
    pylim="e,dx,0,dy,.5,lyr,0",p.y+16
    --enter horiz.pipe
   elseif p.x\8==ent[2]
   and _aget"4,0,61"
   and (_btn"1" or m28) then
    pxi,
    pxlim=
    "e,dx,.25,dy,0,lyr,0",p.x\8*8+12
   end
   if pxi then
    pd=ent
    --minus world pipe
    if lvlnum==2 and (p.x-6)\4==356 and not warpzone then
     pd=split"2,178,106,1,0"
     minus=1
    end
    if lvlnum==6 and minus then
     pd=split"6,188,6,1,0"
    end
    --
    _set(pxi)
    pipetimer=m28 and 224 or 180
    sfxtimer=48
    music(-1)
   end
  end
 end
 if pipetimer>0 then
  if pipetimer==80 then
   _set"e,dx,0,dy,0"
   m28,warpzone=_
   local dest=pd[3]
   if dest>100 then
    lvlnum=dest%100
    trtimer,
    infscrt=150,150
   else
    mapnum=dest
    init_level()
   end
   p.x=pd[4]*8+8
   camx=p.x-32
   p.y=pd[5]*8+tonum(p.ht<9)*4
   if not _aget"2,0,36" then
    aframe,pipetimer,p.grnd=2,0
   end
  elseif pipetimer==32 then
   p.dy,
   p.sprt=-.5,atbl[1]
  elseif pipetimer==1 then
   p.dy,
   trt=0,0
   if dest and dest>100 then
    init_level(1)
   end
  end
  if p.dx!=0 then
   p.sprt=atbl[cycle("2,3,4",6)]
  end
 end
end

function _usevines()
 if aget(p.x,max(p.y))==175 then
  onvine,
  vinex=1,p.x\8*8+3.5
 end
 if onvine then
  local lrp=tonum(btnp"1")-tonum(btnp"0")
  local sv=sgn(p.x-vinex)
  p.sprt=atbl[8+e.y\4%2]
  if vinetimer==0 then
   p.x,
   p.xflip,
   p.grnd=vinex+sv*4.5,sv>0
   _set"e,dx,0,dy,0"
   if lrp==sv then
    onvine=_
   elseif lrp==-sv then
    p.x-=sv*10
   end
   if p.y<64 and btnp(⬆️) then
    vinetimer,
    returnmap=440,mapnum
    _set"e,g,0,dy,-.5,lyr,0"
   end
  else
   if vinetimer==320 then
    mapnum=34+split("0000000010000200000001",1)[lvlnum]
    init_level()
    spawn(vals"22,36,120")
    _set"e,dy,-.5"
   elseif vinetimer==24 then
    _set"e,dy,0,x,40.5,xflip,1"
   elseif vinetimer==1 then
    trt,
    onvine=0
    _set"e,g,1,dx,.5,lyr,1,xflip"
   end
  end
 end
 if t>0 and e.y>500 and lvltype==9 then
  skyfall,
  mapnum=1,returnmap
  init_level()
 end
end
  
function _transitions()
 if m28 and not lvlselect then
  _set"e,dx,.375"
 end
 if trtimer==0 then
  --reach flagpole
  if _aget"0,.4,25" then
   --# of fireworks
   fwt=split"0,40,0,120,0,0,240,0,0,0"[ceil(t)%10+1]
   --find flag ht score
   e.x=e.x\8*8
   hfy=flr(p.y+p.ht/2)
   local sy=split"16,28,38,56,65,81,88"
   for i=1,6 do
    if hfy>=sy[i] and hfy<=sy[i+1] then
     fscore=split"10,9,8,6,4,2"[i]
    end
   end
   hitpole,
   trtimer,
   infscrt=
   vals"1,2000,150"
   _set"e,dx,0"
   music(-1)
   playsfx"2"
   spawn(48,p.x\8*8+12,86)
   addscore(fscore,0)
  --reach axe
  elseif _aget"2,.4,31" then
   trtimer=boss_dead and 750 or 900
   hitaxe,
   infscrt=
   vals"1,150"
   aset(camx+116,60,0)
   _set"e,dx,0,dy,0,xflip"
   if not boss_dead then
    aset(camx+108,68,0)
   end
  end
 else
  if hitpole then
   if trt<110 then
    e.dy=tonum(not e.grnd)
    e.sprt=atbl[8+e.y\4%2]
   end
   if trt==110 then
    playtrack"9"
   end
   e.dx=tval'\0P▮¹\0。¹'/2
   e.xflip=tval'\0P¹゛\0'>0
   if _aget"-4,0,187" then
    _set"e,dx,0,sprt,0"
   end
   --fireworks
   if trtimer<270+fwt
   and trtimer>=270
   and trtimer%40==0 then
    v1,v2=ord('@□0*`"`:H¥0*',(270+fwt-trtimer)\40*2+1,2)
    spawn(42,camx+v1,v2)
    playsfx"13"
    addscore(5,0)
   end
  elseif hitaxe then
   --destroy drawbridge
   if trtimer<=848 and trtimer>=800 and trtimer%4==0 then
    aset(camx+112-(848-trtimer)*2,72,0)
    playsfx"7"
   end
   if trtimer==749 then
    playtrack"10"
    trt=0
   elseif trtimer<750 then
    e.dx=_aget"13,0,1" and 0 or .5
   end
  end
  if trtimer==150 and (hitpole or hitaxe) then
   lvlnum+=1
  end
  if trtimer==1 then
   if lives>0 then
    init_level(not dead)
    hitpole,hitaxe=_
   else
    restart()
   end
  end
  if t\1<=1 and trt>=400 and trtimer>270+fwt then
   trtimer=270+fwt
  end
 end
end

-->8
--data

--metatile obj definitions
def_str="ᵉ¹Jl\0\0p¹\0¹…¹²\0…ᵉ⁵A ⁴\0b\0	\0R\0ᵉ\0002\0³\0¹\0¥\0¹オ¥	\0P¥	\0p¥	\0オ▶³■き	⁴3\0\0⁶▶▮⁷⁴\0`⁷⁴▮P‖	D\0\r⁸e\0ᵇ⁸ˇP□⁸%P¥\n\0P‖⁷1\0▶⁴▮`•⁶\0ぬ、¹\0p、¹\0オ、¹²オ、¹²P。²B\0•\0004\0¥²⁵P」²⁵P⁸	⁙\0		⁙\0⁸⁸‖\0	⁸‖\0、\r\0p゛ᵇ¹オ⁘\0◀\0‖\0◀\0」⁵0オ⁙⁷\0`、ᵇ\"\0004\0¹P□\0⁴P□\0⁘P゜ᵇ□\0⁷⁴■`!\n!き$\nAき)\naき!²2\0$²2\0゛⁵⬆️\0¥\r\0p¥\r\0オ3⁷■\0003	■\0005⁷\0`5⁸\0p5	\0p3\0&…6⁷\0`6⁸\0p゜\0¹\0゜\0¹P \0¹\0!\0¹\0\"\0¹\0#\0¹\0$\0¹\0%\0¹\0&\0¹\0'\0¹\0(\0\0\0(\0▮\0(\0 \0+\0¹\0+\0■\0+\0!\0\0³\0き‖	D\0▶²□き(²¹\0)²¹P+\0¹\0.\0¹\0.\0¹\0.\0¹\0____¹³¹ ²³²\0³³²\0____(¹\0\0(¹▮\0(¹ \0____/\0¹\0000\0\0 0\0▮ 2\0²\0/\0¹\0________*²¹\0000ᵇ \0000ᵇ \0000ᵇ \0000ᵇ \0000ᵇ \0000\n\0…0ᶜ \0____5\n\0\0006	¹03ᵇ¹06	¹03ᵇ¹03ᵇ¹0____+²■\0_____"
--locations of level data in tbl
loc_tbl=split"1,245,619,865,1089,1375,1825,2089,2365,2661,2829,3103,3357,3549,3949,4211,4579,4769,5055,5303,5615,5881,6109,6457,6843,7169,7419,7713,7735,7761,7793,7813,7845,7877,7923,8019,8127,8341,8449,8453,8505,8551,8595,8619"

--custom font
?"⁶!5600⁴⁴⁵"
?"⁶!5700\0\0\0\0\0\0\0\0\0⁴⁴\0⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ᵉ\0\0\0\0\0\0\0\0⁴\0\0\0\0\0\0\0\0\0\0\0\0ᶜ\n\n⁶\0\0\0\0⁶⁴⁴ᵉ\0\0\0\0⁶⁸⁴ᵉ\0\0\0\0ᵉ⁴⁸⁶\0\0\0\0⁸ᶜᵉ⁸\0\0\0\0ᵉ⁶⁸ᵉ\0\0\0\0ᶜ²ᵉᵉ\0\0\0\0ᵉ⁸⁴⁴\0\0\0\0ᵉ\nᵉᵉ\0\0\0\0ᵉᵉ⁸⁴\0\0\0\0\0\n⁴\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ᵉᶜ\0⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0⁴\nᵉ\n\0\0\0\0⁶⁶\nᵉ\0\0\0\0ᶜ²²ᶜ\0\0\0\0⁶\n\n⁶\0\0\0\0ᵉ⁶²ᵉ\0\0\0\0ᵉ⁶²²\0\0\0\0ᶜ²\nᵉ\0\0\0\0\nᵉ\n\n\0\0\0\0ᵉ⁴⁴ᵉ\0\0\0\0ᵉ⁴⁴⁶\0\0\0\0\n\n⁶\n\0\0\0\0²²²ᵉ\0\0\0\0ᵉᵉ\n\n\0\0\0\0⁶\n\n\n\0\0\0\0ᶜ\n\n⁶\0\0\0\0ᵉ\n⁶²\0\0\0\0⁴\n⁶ᶜ\0\0\0\0ᵉ\n⁶\n\0\0\0\0ᶜ²⁸ᵉ\0\0\0\0ᵉ⁴⁴⁴\0\0\0\0\n\n\nᶜ\0\0\0\0\n\n\n⁴\0\0\0\0\n\nᵉᵉ\0\0\0\0\n\n⁴\n\0\0\0\0\n\n⁴⁴\0\0\0\0ᵉ⁸⁴ᵉ\0\0\0\0\0\0\0\0\0\0\0\0\0⁴\0⁴\0\0\0"
?"⁶!5f58▒"

--score number sprite data
numsprites=split"0,196:0,197:0,198:0,199:0,200:0,196:201,197:201,198:201,199:201,200:201,202:0"

entity_list=
--fn   flags,hp,points,spr,col,dx,dy,w,h,g,lyr,[cdt],[bdy],[t1],[t2]
{
player,"0,1,0,0,a,0,0,6,7,1,1",
goomba,"254,1,2,107,a,-1,0,7,7,1,1",
shell,"255,2,2,0,ai,-1,0,6,7,1,1",
shell,"255,2,2,0,hi,-1,0,6,7,1,1",
shell,"255,2,2,0,hi,0,6,7,0,1,-1,-2",
shell,"255,2,2,0,ai,0,0,6,7,0,1,-1,-2",
shell,"255,2,2,0,ai,-1,0,6,7,.5,1,-1,-2",
shell,"251,2,2,0,ai,-1,0,6,7,1,1",
spiny,"247,1,3,0,a,0,-1.5,6,7,1,1",
lakitu,"95.125,0,6,0,a,0,0,8,7,0,1,-1",
hammerbro,"222,1,7,0,a,0,0,6,15,.7,1,-1,0,999,999",
piranha,"86,1,3,0,a,0,0,8,15,0,0",
bulletbill,"27,1,3,134,a,-.8,0,8,6,0,0,910",
cannon,"0,0,1,0,a,0,0,0,0,0,0",
cannonfrenzy,".625,0,1,0,a,0,0,0,0,0,0",
block,"64,0,1,0,a,0,-1,8,8,0,1,9",
coin,"0,0,3,192,a,0,-2.4,8,1,1,1,24",
powerup,"0,0,7,139,h,0,-.2,6,8,0,0,935",
powerup,"0,0,7,140,a,0,-.2,6,8,0,0,935",
powerup,"0,0,7,141,a,0,-.2,6,8,0,0,935",
powerup,"0,0,12,139,c,0,-.2,6,8,0,0,935",
vine,"0,0,0,143,a,0,-.25,8,8,0,0",
platform,"0,0,0,0,a,0,0,24,8,0,1",
platform,"0,0,0,0,a,0,0,24,8,0,1",
platform,"0,0,0,0,a,0,-.5,24,8,0,1",
platform,"0,0,0,0,a,0,.5,24,8,0,1",
platform,"0,0,0,0,a,0,0,24,8,0,1",
platform,"0,0,0,0,a,0,0,24,8,0,1",
platform,"0,0,0,0,a,0,0,24,8,0,1",
spring,"64,0,0,0,h,0,0,8,16,0,1",
hammer,"17,0,0,0,a,0,-1,6,6,.2,1,256",
podoboo,"16,1,0,135,a,0,0,8,8,.35,1",
fireball,"192,0,0,136,a,0,1,4,4,1,1,256,-1.15",
fireball,"16,0,0,0,a,0,0,3,3,0,1",
fireball,"16,0,0,0,a,0,0,3,3,0,1",
fireball,"16.5,0,0,0,a,0,0,3,3,0,1",
fireball,"16.5,0,0,0,a,0,0,3,3,0,1",
fireball,"16.5,0,0,0,a,0,0,3,3,0,1",
firebreath,"81,0,0,149:150,a,-.75,0,12,4,0,1",
bowser,"214.25,5,10,0,a,0,0,14,15,.5,1,-1,0,999,999",
explosion,"0,0,0,0,a,0,0,8,8,0,1,5",
explosion,".25,0,5,0,a,0,0,8,8,0,1,20",
floatynum,"0,0,0,197,a,0,0,16,8,1,1,48",
bubble,"0,0,0,203,a,0,-.3,8,8,0,1",
debris,"0,0,0,204,a,0,0,4,4,1,1",
poleflag,"128.25,0,0,172,a,0,0,9,17,0,1",
castleflag,".25,0,0,188,a,0,0,8,8,0,0",
flagscore,".25,0,0,0,a,0,0,10,8,0,0",
cointimer,"0,0,0,0,a,0,0,0,0,0,0,240",
blooper,"84,0,3,0,a,0,0,8,7,0,1",
blooper,"68.5,0,3,0,a,0,0,6,6,0,1",
cheep,"87,0,3,0,vi,-.2,0,6,6,0,1",
cheep,"87,0,3,0,hi,-.4,0,6,6,0,1",
cheep,"95,0,3,0,hi,0,-3.2,4,4,.25,1",
cheepfrenzy,".125,0,0,0,a,0,0,0,0,0,0"
}

--interaction flags
-------------------
--128 map collision
--064 interact w/entities
--032 avoid other enemies
--016 hurt player
--008 stompable
--004 fire-able
--002 shell/star-able
--001 turns lr
--0.5	later lvl enemy
--.25	persists at level end
--.125 frenzy obj

--enemy spawn type & pos.offset
entity_obs="2,⁴⁴:2,⁴⁴▮⁴:2,⁴⁴▮⁴、⁴:3,⁴ᶜ:3,⁴ᶜ▮ᶜ:3,⁴ᶜ▮ᶜ、ᶜ:46,³ᶜ:47,⁘ᶜ:12,⁸(:30,⁴⁸:10,⁴ᶜ:4,⁴ᶜ:5,⁴ᶜ:6,⁴ᶜ:7,⁴ᶜ: :14,⁴⁴:14,⁴⁴⁴⁘:15,⁴⁴: :8,⁴⁴:8,⁴⁴▮⁴:8,⁴⁴▮⁴、⁴: :50,⁴ᶜ:52,⁴⁴:53,⁴⁴:55,⁴⁴:51,⁴ᶜ: : :11,⁴ᶜ:23,ᶜ⁴:24,ᶜ⁴:25,ᶜ⁴:26,ᶜ⁴:27,ᶜ⁴:28,⁴、⁴4:29,ᶜ⁴: :32,⁸█:34,⁴⁴0000000000:35,⁴⁴0000000000:36,⁴⁴0000000000:37,⁴⁴0000000000:38,⁴⁴0000000000000000000000: :40,ᶜ⁸"
--pipe in/out lvl & pos data
pipetable=split("1,57,29,1,0:29,12,1,163,11-28,9,2,2,0:2,103,30,1,0:30,12,2,115,11:2,165,1,179,11:2,178,113,3,11:2,182,109,3,11:2,186,105,2,11---5,103,29,1,0:29,12,5,115,11-28,9,6,2,0:6,188,1,179,11---9,38,31,1,0:31,12,9,67,11----13,132,32,1,0:32,12,13,163,11-28,9,14,2,2:14,84,33,1,2:33,12,14,131,11:14,186,1,179,11:14,214,117,2,11:36,50,129,2,11:36,54,125,2,11:36,58,121,2,11---17,156,33,1,2:33,12,17,163,11-18,55,37,2,2:37,60,18,115,11----20,19,33,1,2:33,12,20,35,11:20,56,37,2,2:37,60,20,115,11:20,153,32,1,2:32,12,20,179,11---22,93,29,1,2:29,12,22,115,11-28,9,6,2,2:6,188,1,179,11---24,104,30,1,2:30,12,24,115,11-25,156,33,1,2:33,12,25,163,11--27,51,27,19,11:27,81,27,115,11:27,132,27,19,11:27,152,27,195,11:27,212,27,19,11:27,228,38,3,11:38,67,27,259,11:27,266,27,19,11","-")
--repeating maze warp positions
mazetable={",,,,9,,,,8,,,,,,-13,,,-12",",,,,,10,,,,9,,,,,,,-14,,,-13",",,,,,16,,,,,-4,,,,,9,,,,,,,-20,,,-14"}

--music format:
--abcd 0-63 for each is track #
--if 64 bit on, no sound
--if 128 bit on, 
--1:start loop
--2:end loop
--3:stop at end

tracks={
--1.ground
"ヘ⁴ヘTヘ⁴ヘ⁴\0\0\0\0ヘ⁴ヘ⁴\0\0\0\0ノ⁴ノ⁴ヘ⁴ヘ⁴\0\0\0\0ミ⁴ミ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H	\0\0テ⁴テTテ⁴テ⁴\0\0\0\0テ⁴テ⁴\0\0\0\0テ⁴テTテ⁴テ⁴\0\0\0\0ネ⁴ネ⁴\0\0\0\0\0\0\0\0\0\0\0\0ト⁴ト⁴\0\0\0\0\0\0\0\0\0\0\0\0H	\0\0ᵉ⁸ᵉXᵉ⁸ᵉ⁸\0\0\0\0ᵉ⁸ᵉ⁸\0\0\0\0ᵉ⁸ᵉXᵉ⁸ᵉ⁸\0\0\0\0゜⁸゜X\0\0\0\0\0\0\0\0\0\0\0\0⁙⁸⁙X\0\0\0\0\0\0\0\0\0\0\0\0\0	\0\0すS█Q█Q█QあU█QすS█Q█Q█QあU█QすS█Q█Q█QすS█Q█Q█Q█Q♥QすS█Q█Q█QあU█QあUのQあU█Q¹	\0\0ノ⁴\0\0\0\0ト⁴\0\0\0\0チ⁴\0\0\0\0ニ⁴\0\0ネ⁴\0\0ヌ⁴ニ⁴\0\0ト⁴ヘ⁴\0\0ミ⁴メ⁴\0\0ホ⁴ミ⁴\0\0ヘ⁴\0\0ノ⁴ヒ⁴ネ⁴\0\0\0\0H□\0\0チ⁴\0\0\0\0ス⁴\0\0\0\0ク⁴\0\0\0\0ス⁴\0\0ソ⁴\0\0セ⁴ス⁴\0\0ス⁴ト⁴\0\0ネ⁴ノ⁴\0\0ニ⁴ネ⁴\0\0ニ⁴\0\0チ⁴ツ⁴ソ⁴\0\0\0\0H□\0\0⁙⁸\0\0\0\0▮⁸\0\0\0\0ᶜ⁸\0\0\0\0■⁸\0\0⁙⁸\0\0□⁸■⁸\0\0▮⁸「⁸\0\0、⁸。⁸\0\0¥⁸、⁸\0\0「⁸\0\0‖⁸▶⁸⁙⁸\0\0\0\0\0□\0\0♥U\0P\0PあU\0PあUせS\0P\0PあUあQあU\0PXオあQ▤オ\0PXオあQ「オ\0PXオあQ▤オ\0PXオあQ「オ\0PXオあQ▤オ¹ᶜ\0ᶜ\0\0\0\0ミ⁴マ⁴ホ⁴フ⁴\0\0ヘ⁴\0\0ナ⁴ニ⁴ノ⁴\0\0ニ⁴ノ⁴ヒ⁴\0\0\0\0ミ⁴マ⁴ホ⁴フ⁴\0\0ヘ⁴\0\0ユ⁴\0\0ユTユ⁴\0\0\0\0\0\0H□\0\0\0\0\0\0ヘ⁴フ⁴ヒ⁴ネ⁴\0\0ノ⁴\0\0チ⁴ツ⁴ト⁴\0\0ス⁴チ⁴ツ⁴\0\0\0\0ヘ⁴フ⁴ヒ⁴ネ⁴\0\0ノ⁴\0\0ホ⁴\0\0ホTホ⁴\0\0\0\0\0\0H□\0\0ᶜ⁸\0\0\0\0⁙⁸\0\0\0\0「⁸\0\0■⁸\0\0\0\0「X「⁸\0\0■⁸\0\0ᶜ⁸\0\0\0\0▮⁸\0\0\0\0⁙⁸「⁸\0\0+⁸\0\0+X+⁸\0\0⁙⁸\0\0\0□\0\0\0\0\0\0ミ⁴マ⁴ホ⁴フ⁴\0\0ヘ⁴\0\0ナ⁴ニ⁴ノ⁴\0\0ニ⁴ノ⁴ヒ⁴\0\0\0\0フ⁴\0\0\0\0ヒ⁴\0\0\0\0ノ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0H□\0\0\0\0\0\0ヘ⁴フ⁴ヒ⁴ネ⁴\0\0ノ⁴\0\0チ⁴ツ⁴ト⁴\0\0ス⁴チ⁴ツ⁴\0\0\0\0ナ⁴\0\0\0\0ツ⁴\0\0\0\0チ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0H□\0\0ᶜ⁸\0\0\0\0⁙⁸\0\0\0\0「⁸\0\0■⁸\0\0\0\0「X「⁸\0\0■⁸\0\0ᶜ⁸\0\0⁘⁸\0\0\0\0◀⁸\0\0\0\0「⁸\0\0\0\0⁙X⁙⁸\0\0ᶜ⁸\0\0\0□\0\0ノTノ⁴\0\0ノ⁴\0\0ノ⁴ヒ⁴\0\0ヘ⁴ノ⁴\0\0ニ⁴ト⁴\0\0\0\0\0\0ノTノ⁴\0\0ノ⁴\0\0ノ⁴ヒ⁴ヘ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H□\0\0ナTナ⁴\0\0ナ⁴\0\0ナ⁴ヌ⁴\0\0ト⁴チ⁴\0\0チ⁴ス⁴\0\0\0\0\0\0ナTナ⁴\0\0ナ⁴\0\0ナ⁴ヌ⁴ト⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H□\0\0⁸⁸\0\0\0\0ᶠ⁸\0\0\0\0⁘⁸\0\0⁙⁸\0\0\0\0ᶜ⁸\0\0\0\0⁷⁸\0\0⁸⁸\0\0\0\0ᶠ⁸\0\0\0\0⁘⁸\0\0⁙⁸\0\0\0\0ᶜ⁸\0\0\0\0⁷⁸\0\0\0□\0\0しS\0PあUすS\0PあUすSᶜオすS\0P\0PすS\0PあUあUあU\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P\0P¹□\0▮ノTノ⁴\0\0ノ⁴\0\0ノ⁴ヒ⁴\0\0ヘ⁴ノ⁴\0\0ニ⁴ト⁴\0\0\0\0\0\0ヘTヘ⁴\0\0ヘ⁴\0\0ノ⁴ヘ⁴\0\0ミ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0H□\0\0ナTナ⁴\0\0ナ⁴\0\0ナ⁴ヌ⁴\0\0ト⁴チ⁴\0\0チ⁴ス⁴\0\0\0\0\0\0テTテ⁴\0\0テ⁴\0\0テTテ⁴\0\0ネ⁴\0\0\0\0\0\0ト⁴\0\0\0\0\0\0H□\0\0⁸⁸\0\0\0\0ᶠ⁸\0\0\0\0⁘⁸\0\0⁙⁸\0\0\0\0ᶜ⁸\0\0\0\0⁷⁸\0\0ᵉXᵉ⁸\0\0ᵉ⁸\0\0ᵉXᵉ⁸\0\0゜⁸\0\0\0\0\0\0⁙⁸\0\0\0\0\0\0\0□\0\0ヘ⁴ノ⁴\0\0ト⁴\0\0\0\0ナ⁴\0\0ニ⁴ホ⁴\0\0ホ⁴ニ⁴\0\0\0\0\0\0ネ⁴メ⁴\0\0メTメ⁴ミ⁴\0\0ホ⁴ヘ⁴ノ⁴\0\0ニ⁴ト⁴\0\0\0\0\0\0H□\0\0ノ⁴ニ⁴\0\0チ⁴\0\0\0\0チ⁴\0\0ツ⁴ノ⁴\0\0ノ⁴ツ⁴\0\0\0\0\0\0ト⁴ホ⁴\0\0ホTホ⁴ヘ⁴\0\0ヒ⁴ノ⁴ニ⁴\0\0ツ⁴チ⁴\0\0\0\0\0\0H□\0\0ᶜ⁸\0\0\0\0□⁸⁙⁸\0\0「⁸\0\0■⁸\0\0■⁸\0\0「X「⁸■⁸\0\0ᵉ⁸\0\0\0\0■⁸⁙⁸\0\0▶⁸\0\0⁙⁸\0\0⁙⁸\0\0「X「⁸⁙⁸\0\0\0□\0\0ヘ⁴ノ⁴\0\0ト⁴\0\0\0\0ナ⁴\0\0ニ⁴ホ⁴\0\0ホ⁴ニ⁴\0\0\0\0\0\0ネ⁴ホ⁴\0\0ホTホ⁴ヘ⁴\0\0ヒ⁴ノ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0H□\0\0ノ⁴ニ⁴\0\0チ⁴\0\0\0\0チ⁴\0\0ツ⁴ノ⁴\0\0ノ⁴ツ⁴\0\0\0\0\0\0ト⁴ヒ⁴\0\0ヒTヒ⁴ノ⁴\0\0ネ⁴ト⁴チ⁴\0\0チ⁴ス⁴\0\0\0\0\0\0H□\0\0ᶜ⁸\0\0\0\0□⁸⁙⁸\0\0「⁸\0\0■⁸\0\0■⁸\0\0「X「⁸■⁸\0\0⁙⁸\0\0\0\0⁙X⁙⁸‖⁸\0\0▶⁸「⁸\0\0⁙⁸\0\0ᶜ⁸\0\0\0\0\0\0\0□\0\0",
"\0¹²³░⁵⁶⁷⁴⁵⁶⁷⁸	\n⁷ᵇᶜ\r⁷⁸	\n⁷ᵇᶜ\r⁷ᵉᶠ▮■□⁙⁘■⁴⁵⁶⁷⁴⁵⁶⁷‖◀▶⁷「」¥⁷‖◀▶⁷「」¥⁷ᵉᶠ▮■□⁙⁘■‖◀▶⁷「▥¥⁷",
--2.underground
"ス⁴ス⁴ノ⁴ノ⁴コ⁴コ⁴ニ⁴ニ⁴サ⁴サ⁴ヌ⁴ヌ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ス⁴ス⁴ノ⁴ノ⁴コ⁴コ⁴ニ⁴ニ⁴H\n\0\0ᶜ⁸ᶜ⁸「⁸「⁸	⁸	⁸‖⁸‖⁸\n⁸\n⁸◀⁸◀⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ᶜ⁸ᶜ⁸「⁸「⁸	⁸	⁸‖⁸‖⁸\0\n\0\0サ⁴サ⁴ヌ⁴ヌ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0カ⁴カ⁴ツ⁴ツ⁴ウ⁴ウ⁴ソ⁴ソ⁴エ⁴エ⁴タ⁴タ⁴\0\0\0\0\0\0\0\0H\n\0\0\n⁸\n⁸◀⁸◀⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0⁵⁸⁵⁸■⁸■⁸²⁸²⁸ᵉ⁸ᵉ⁸³⁸³⁸ᶠ⁸ᶠ⁸\0\0\0\0\0\0\0\0\0\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0カ⁴カ⁴ツ⁴ツ⁴ウ⁴ウ⁴ソ⁴ソ⁴エ⁴エ⁴タ⁴タ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0タ⁴ソ⁴セ⁴セ⁴H\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0⁵⁸⁵⁸■⁸■⁸²⁸²⁸ᵉ⁸ᵉ⁸³⁸³⁸ᶠ⁸ᶠ⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ᶠ⁸ᵉ⁸\r⁸\r⁸\0\n\0\0ス⁴ス⁴ス\0ス\0タ⁴タ⁴タ\0タ\0ソ⁴ソ⁴ソ\0ソ\0ケ⁴ケ⁴ケ\0ケ\0ク⁴ク⁴ク\0ク\0セ⁴セ⁴セ\0セ\0ス⁴テ⁴ツ⁴ツ⁴チ⁴ヌ⁴ニ⁴ニ⁴H\n\0\0ᶜ⁸ᶜ⁸ス\0ス\0ᶠ⁸ᶠ⁸タ\0タ\0ᵉ⁸ᵉ⁸ソ\0ソ\0⁸⁸⁸⁸ケ\0ケ\0⁷⁸⁷⁸ク\0ク\0\r⁸\r⁸セ\0セ\0ᶜ⁸□⁸■⁸■⁸▮⁸◀⁸‖⁸‖⁸\0\n\0\0ナ⁴ナ⁴ナ⁴タ⁴タ⁴タ⁴シ⁴シ⁴サ⁴サ⁴サ⁴コ⁴コ⁴コ⁴ケ⁴ケ⁴ケ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\n\0\0⁘⁸⁘⁸⁘⁸ᶠ⁸ᶠ⁸ᶠ⁸ᵇ⁸ᵇ⁸\n⁸\n⁸\n⁸	⁸	⁸	⁸⁸⁸⁸⁸⁸⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\n\0\0",
"█_¹_²_³_⁴_⁵_⁶_⁷_⁸ら	_",
--3.underwater
"ソ⁴ソ⁴チ⁴チ⁴テ⁴テ⁴ト⁴ト⁴ニ⁴ニ⁴ヌ⁴ヌ⁴ネTネTネ⁴ネTネ⁴ネTネ⁴ネ⁴ネ⁴ネTト⁴ト⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴ヘ\0ヘ\0フ⁴フ⁴H▮\0\0ソ⁴ソ⁴セ⁴セ⁴ス⁴ス⁴シ⁴シ⁴ス⁴ス⁴セ⁴セ⁴ソTソTソ⁴ソTチ⁴チTツ⁴ツ⁴ツ⁴ツT\0\0\0\0ト⁴ト⁴ト⁴ト⁴ト\0ト\0テ⁴テ⁴H▮\0\0\0\0\0\0あ¹\0\0の¹\0\0\0\0\0\0あ¹あ¹の¹\0\0\0\0\0\0\0\0\0\0⁙⁸⁙X⁙⁸⁙⁸⁙⁸⁙⁸⁙⁸⁙⁸ᶜ⁸\0\0⁙⁸\0\0「⁸\0\0ᵇ⁸\0\0\0▮\0\0\0\0\0\0あW\0\0くU\0\0\0\0\0\0あWあWくU\0\0\0\0\0\0あW\0\0くU\0\0\0\0\0\0あWあWくU\0\0\0\0\0\0あW\0\0くU\0\0\0\0\0\0\0▮\0\0フ⁴フ⁴\0\0\0\0ヘ⁴ヘ⁴ヘ⁴ヘ⁴\0\0\0\0\0\0ト⁴ニ⁴ネ⁴ノ⁴ヒ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴\0\0\0\0フ⁴フ⁴フ⁴フ⁴ホ⁴ホ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴H▮\0\0テ⁴テ⁴\0\0\0\0ト⁴ト⁴ト⁴ト⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ト⁴ト⁴ト⁴ト⁴\0\0\0\0テ⁴テ⁴テ⁴テ⁴ニ⁴ニ⁴ト⁴ト⁴ト⁴ト⁴H▮\0\0⁙⁸\0\0▶⁸\0\0ᶜ⁸\0\0⁙⁸\0\0「⁸\0\0▮⁸\0\0⁙⁸\0\0「⁸\0\0ᶜ⁸\0\0⁙⁸\0\0「⁸\0\0ᵇ⁸\0\0⁙⁸\0\0▶⁸\0\0ᶜ⁸\0\0⁙⁸\0\0\0▮\0\0あWあWくU\0\0\0\0\0\0あW\0\0くU\0\0\0\0\0\0あWあWくU\0\0\0\0\0\0あW\0\0くU\0\0\0\0\0\0あWあWくU\0\0\0\0\0\0あW\0\0\0▮\0\0\0\0\0\0\0\0\0\0\0\0\0\0ト\0ト⁴ヒ⁴ヒ⁴ヒ⁴ヒ⁴\0\0\0\0ハ⁴ハ⁴ハ⁴ハ⁴\0\0\0\0ヒ⁴ヒ⁴ヒ⁴ヒ⁴\0\0\0\0\0\0ト⁴ニ⁴ネ⁴ノ⁴ハ⁴H▮\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ツ⁴ツ⁴ツ⁴ツ⁴\0\0\0\0チ⁴チ⁴チ⁴チ⁴\0\0\0\0ツ⁴ツ⁴ツ⁴ツ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H▮\0\0「⁸\0\0▮⁸\0\0⁙⁸\0\0「⁸\0\0ᵉ⁸\0\0⁙⁸\0\0▶⁸\0\0\r⁸\0\0□⁸\0\0◀⁸\0\0ᵉ⁸\0\0⁙⁸▶\0▶⁸\0\0ᵇ⁸\0\0⁙⁸⁙\0▶⁸\0\0\0▮\0\0くU\0\0\0\0\0\0あWあWくU\0\0\0\0\0\0あW\0\0くU\0\0\0\0\0\0あWあWくU\0\0\0\0\0\0あW\0\0くU\0\0\0\0\0\0あWあWくU\0\0\0▮\0\0ヒ⁴ヒ⁴ヒ⁴ヒ⁴\0\0\0\0ト⁴ト⁴ト⁴ト⁴ホ⁴ホ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0ト⁴ミ⁴ミ⁴ミ⁴ミ⁴\0\0\0\0ミ⁴ミ⁴H▮\0\0ツ⁴ツ⁴ツ⁴ツ⁴\0\0\0\0シ⁴シ⁴シ⁴シ⁴ニ⁴ニ⁴ト⁴ト⁴ト⁴ト⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ヘ⁴ヘ⁴ヘ⁴ヘ⁴\0\0\0\0ヒ⁴ヒ⁴H▮\0\0ᵉ⁸\0\0⁙⁸\0\0▶⁸\0\0ᵇ⁸\0\0⁙⁸\0\0▶⁸\0\0ᶜ⁸\0\0⁙⁸\0\0「⁸\0\0⁷⁸\0\0⁙⁸\0\0「⁸\0\0ᶜ⁸\0\0⁙⁸\0\0、⁸\0\0ᵇ⁸\0\0\0▮\0\0ミ⁴ミ⁴\0\0\0\0ミ⁴ミ⁴ミ⁴ミ⁴\0\0\0\0ミ⁴ミ⁴メ⁴メ\0\0\0ミ⁴ホ⁴ホ⁴ホ⁴ホ⁴\0\0\0\0ホ⁴ホ⁴ホ⁴ホ⁴\0\0\0\0ホ⁴ホ⁴ホ⁴ホ⁴H▮\0\0ヒ⁴ヒ⁴\0\0\0\0ハ⁴ハ⁴ハ⁴ハ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ヒ⁴ヒ⁴ヒ⁴ヒ⁴\0\0\0\0ハ⁴ハ⁴ハ⁴ハ⁴\0\0\0\0ノ⁴ノ⁴ノ⁴ノ⁴H▮\0\0⁙⁸\0\0¥⁸\0\0\n⁸\0\0⁙⁸\0\0」⁸\0\0\r⁸\0\0⁙⁸\0\0、⁸\0\0ᵉ⁸\0\0‖⁸\0\0。⁸\0\0\r⁸\0\0‖⁸\0\0。⁸\0\0ᶜ⁸\0\0‖⁸\0\0\0▮\0\0\0\0\0\0ホ⁴ホ⁴ミ⁴\0\0\0\0ホ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴\0\0\0\0ニ⁴ニ⁴ネ⁴ネ⁴ホ⁴ホ⁴ヘTヘTヘ⁴ヘ⁴ヘTネ⁴ノ⁴ノ⁴ノ⁴ノ⁴\0\0\0\0H▮\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0ス⁴ス⁴ス⁴ス⁴\0\0\0\0チ⁴チ⁴ツ⁴ツ⁴ネ⁴ネTネTネTネ⁴ネ⁴ネTツ⁴チ⁴チ⁴チ⁴チ⁴\0\0\0\0H▮\0\0。⁸\0\0ᵇ⁸\0\0⁙⁸\0\0。⁸\0\0\0⁸\0\0⁙⁸\0\0、⁸\0\0⁷⁸\0\0⁙⁸\0\0⁙⁸⁙⁸■X■X■⁸■⁸■Xᵇ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸\0▮\0\0",
"█¹²³⁴⁵⁶⁷⁸	\nᵇᶜ\rᵉ³ᶠ▮■⁷□⧗⁘ᵇ",
--4.castle
"ト⁴ヌ⁴ト⁴ニ⁴ト⁴ナ⁴ト⁴ニ⁴ト⁴ヌ⁴ト⁴ネ⁴ト⁴ヌ⁴ト⁴ニ⁴ト⁴ヌ⁴ト⁴ニ⁴ト⁴ナ⁴ト⁴ニ⁴ト⁴ヌ⁴ト⁴ネ⁴ト⁴ヌ⁴ト⁴ニ⁴H\n\0\0\0\0ヒ⁴\0\0ハ⁴\0\0ノ⁴\0\0ハ⁴\0\0ヒ⁴\0\0フ⁴\0\0ヒ⁴\0\0ハ⁴\0\0ヒ⁴\0\0ハ⁴\0\0ノ⁴\0\0ハ⁴\0\0ヒ⁴\0\0フ⁴\0\0ヒ⁴\0\0ハ⁴H\n\0\0ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᵉ⁸ᵉ⁸ᵉ⁸ᵉ⁸ᵉ⁸ᵉ⁸ᵉ⁸ᵉ⁸□⁸□⁸□⁸□⁸□⁸□⁸□⁸□⁸\0\n\0\0テ⁴ニ⁴テ⁴ナ⁴テ⁴ニ⁴テ⁴ヌ⁴テ⁴ニ⁴テ⁴ヌ⁴テ⁴ニ⁴テ⁴ナ⁴テ⁴ニ⁴テ⁴ナ⁴テ⁴ニ⁴テ⁴ヌ⁴テ⁴ニ⁴テ⁴ヌ⁴テ⁴ニ⁴テ⁴ナ⁴H\n\0\0\0\0ハ⁴\0\0ノ⁴\0\0ハ⁴\0\0ヒ⁴\0\0ハ⁴\0\0ヒ⁴\0\0ハ⁴\0\0ノ⁴\0\0ハ⁴\0\0ノ⁴\0\0ハ⁴\0\0ヒ⁴\0\0ハ⁴\0\0ヒ⁴\0\0ハ⁴\0\0ノ⁴I\n\0\0■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸■⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸◀⁸◀⁸◀⁸◀⁸◀⁸◀⁸◀⁸◀⁸\0\n\0\0ヌ⁴ヒ⁴ヌ⁴フ⁴ヌ⁴ヒ⁴ヌ⁴ハ⁴ヌ⁴ヒ⁴ヌ⁴ハ⁴ヌ⁴ノ⁴ヌ⁴ハ⁴ヌ⁴ヒ⁴ヌ⁴フ⁴ヌ⁴ヒ⁴ヌ⁴ハ⁴ヌ⁴ヒ⁴ヌ⁴ハ⁴ヌ⁴ノ⁴ヌ⁴ハ⁴H\n\0\0\0\0ホ⁴\0\0マ⁴\0\0ホ⁴\0\0ヘ⁴\0\0ホ⁴\0\0ヘ⁴\0\0フ⁴\0\0ヘ⁴\0\0ホ⁴\0\0マ⁴\0\0ホ⁴\0\0ヘ⁴\0\0ホ⁴\0\0ヘ⁴\0\0フ⁴\0\0ヘ⁴I\n\0\0‖⁸‖⁸‖⁸‖⁸‖⁸‖⁸‖⁸‖⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸ᶠ⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸▮⁸\0\n\0\0",
"█¹²_³⁴⁵@⁶♥⁸@",
--5.star (p0)
"ノ⁴\0\0ノ⁴\0\0ノ⁴\0\0\0\0ノ⁴\0\0ノ⁴\0\0ら\0ノ⁴\0\0ノ⁴\0\0ネ⁴\0\0ネ⁴\0\0ネ⁴\0\0\0\0ネ⁴\0\0ネ⁴\0\0\0\0ネ⁴\0\0ネ⁴\0\0Hᶜ\0\0ツ⁴\0\0ツ⁴\0\0ツ⁴\0\0ソ⁴ツ⁴\0\0ツ⁴\0\0ソ⁴ツ⁴ソ⁴ツ⁴\0\0チ⁴\0\0チ⁴\0\0チ⁴\0\0ス⁴チ⁴\0\0チ⁴\0\0ス⁴チ⁴ス⁴チ⁴\0\0Hᶜ\0\0ᵉ⁸\0\0\0\0\0\0‖⁸\0\0\0\0¥⁸\0\0\0\0\0\0\0\0‖⁸\0\0¥⁸\0\0ᶜ⁸\0\0\0\0\0\0⁙⁸\0\0\0\0「⁸\0\0\0\0\0\0\0\0⁙⁸\0\0「⁸\0\0\0ᶜ\0\0♥U♥¹あUあUすS\0\0あUあU♥U♥¹あUあUすS\0\0あUあU♥U♥¹あUあUすS\0\0あUあU♥U♥¹あUあUすS\0\0あSあS\0ᶜ\0\0",
"█▒²³",
--6.death (p21-22)
"ニ⁶ニ⁶ト◀ヌ◀ヌ⁶ナ◀ネ◀ネ⁶ネ⁶ネ⁶ネ⁶ニ◀ニV\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H³\0\0ネ⁴ホ⁴\0\0ホTホ⁴ヘ⁴\0\0ヒ⁴ノ⁴\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H□\0\0ト2ヒ2\0\0ヒ2ヒ2ノ2\0\0ネ2ト2チ2\0\0チ2ス2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H□\0\0⁙⁸\0\0\0\0⁙X⁙⁸‖⁸\0\0▶⁸「⁸\0\0⁙⁸\0\0ᶜ⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0□\0\0",
"\0___¹²⬇️n",
--7.game over (p26)
"ノ⁴\0\0\0\0ト⁴\0\0\0\0チ⁴\0\0ニ⁴ニ⁴ネ⁴ネ⁴ニ⁴ニTナ⁴ナ⁴ヌ⁴ヌ⁴ナ⁴ナTト⁴ト⁴ト⁴ト⁴ト⁴ト⁴ト⁴トT\0\0\0\0\0\0\0\0H□\0\0チ⁴\0\0\0\0ス⁴\0\0\0\0ク⁴\0\0ツ⁴ツ⁴ツ⁴ツ⁴ツ⁴ツTツ⁴ツ⁴ツ⁴ツ⁴ツ⁴ツTチ⁴ソ⁴チ⁴チ⁴チ⁴チ⁴チ⁴チT\0\0\0\0\0\0\0\0I□\0\0⁙⁸&▒\0\0▮⁸フ█\0\0ᶜ⁸'▒■⁸■⁸■⁸■⁸■⁸■X\r⁸\r⁸\r⁸\r⁸\r⁸\rXᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜX\0\0\0\0\0\0\0\0¹□\0\0",
"\0¹🐱_",
--8.time running out (p27) 
"チ⁴ヒ⁴\0\0ヒTヒ⁴\0\0ツ⁴フ⁴\0\0フTフ⁴\0\0テ⁴ヘ⁴\0\0ヘTヘ⁴\0\0ホ⁴\0\0ホ⁴ホ⁴ホ⁴ホ⁴ホ⁴ホ⁴ホ⁴\0\0\0\0\0\0\0\0\0\0H\r\0\0オ⁴ナ⁴\0\0ナTナ⁴\0\0カ⁴ニ⁴\0\0ニTニ⁴\0\0キ⁴ヌ⁴\0\0ヌTヌ⁴\0\0ネ⁴\0\0ネ⁴ネ⁴ネ⁴ネ⁴ネ⁴ネ⁴ネ⁴\0\0\0\0\0\0\0\0\0\0H\r\0\0▶⁸#⁸#\0#X#⁸\0\0「⁸$⁸\0\0$X$⁸\0\0」⁸%⁸\0\0%X%⁸\0\0⁙⁸\0\0⁙⁸⁙⁸⁙⁸⁙⁸⁙⁸⁙⁸⁙⁸\0\0\0\0\0\0\0\0\0\0\0\r\0\0",
"\0¹🐱_",
--9.beat level (p28-29)
"ヌ\0オ⁴ク⁴ス⁴チ⁴ト⁴ノ⁴ノ⁴ノ⁴ト⁴ト⁴ト⁴ヌ\0エ⁴ケ⁴ス⁴タ⁴ナ⁴ノ⁴ノ⁴ノ⁴ナ⁴ナ⁴ナ⁴ヌ\0カ⁴サ⁴ソ⁴ツ⁴ヌ⁴ヒ⁴ヒ⁴I▮\0\0ク⁴ス⁴チ⁴ト⁴ノ⁴ヘ⁴ミ⁴ミ⁴ミ⁴ヘ⁴ヘ⁴ヘ⁴ケ⁴ス⁴タ⁴ナ⁴ノ⁴フ⁴ム⁴ム⁴ム⁴フ⁴フ⁴フ⁴サ⁴ソ⁴ツ⁴ヌ⁴ヒ⁴ホ⁴モ⁴モ⁴H▮\0\0‖\0‖\0‖\0ᶜ⁸▮⁸⁙⁸、⁸、⁸、⁸「⁸「\0「\0▮\0▮\0ᶠ\0ᶜ⁸ᶠ⁸⁘⁸•⁸•⁸•⁸「⁸▮\0▮\0▮\0▮\0▮\0ᵉ⁸■⁸◀⁸。⁸。⁸\0▮\0\0ヒTヒ⁴ヒ⁴ヒTユ⁴ユ⁴ユ⁴ユ⁴ユ⁴ユ⁴ユ⁴ユ⁴ユ⁴ユTヌ\0ナ\0ナ\0ト\0ト\0ト\0ト\0ト\0ト\0ト\0ト\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H▮\0\0モTモTモTモTヘ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴ヘ⁴ヘTツ\0ツ\0ツ\0ツ\0ツ\0ツ\0チ\0ソ\0チ\0チ\0チ\0チ\0チ\0チ\0\0\0\0\0\0\0\0\0I▮\0\0。X¥X¥X¥X「⁸「⁸「⁸「⁸「⁸「⁸「⁸「⁸「⁸「X\r\0\r\0\r\0\r\0\r\0\r\0ᶜ\0ᶜ\0ᶜ\0ᶜ\0ᶜ\0ᶜ\0ᶜ\0ᶜ\0\0\0\0\0\0\0\0\0\0▮\0\0",
"\0¹²_³⁴✽_",
--10.beat castle (p41-42)
"ノ⁴ト⁴チ⁴ノ⁴ト⁴チ⁴ノ⁴ノ⁴ノ⁴ノ⁴ノ⁴ノTハ⁴ナ⁴ツ⁴ハ⁴ナ⁴ツ⁴ハ⁴ハ⁴ハ⁴ハ⁴ハ⁴ハTフ⁴ヌ⁴ト⁴フ⁴ヌ⁴ト⁴フ⁴フ⁴H▮\0\0チ⁴ス⁴ク⁴チ⁴ス⁴ク⁴チTチTチTチTチTチTツ⁴セ⁴ケ⁴ツ⁴セ⁴ケ⁴ツTツTツTツTツTツTト⁴タ⁴サ⁴ト⁴タ⁴サ⁴トTトTH▮\0\0ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜXᶜXᶜXᶜXᶜXᶜX\r⁸\r⁸\r⁸\r⁸\r⁸\r⁸\rX\rX\rX\rX\rX\rX◀⁸⁙⁸ᶠ⁸◀⁸⁙⁸ᶠ⁸◀X◀X\0▮\0\0フTホ⁴ホTホ⁴ホTホ⁴ホTミ⁴ミ⁴ミ⁴ミ⁴ミ⁴ミ⁴ミ⁴ミ⁴ミTヒ\0ヌ\0ハ\0ニ\0ノ\0ナ\0ハ\0ニ\0ヒ\0ヌ\0フ\0ネ\0ヒ\0ヌ\0ハ\0ニ\0H▮\0\0トTニ⁴ニTニ⁴ニTニ⁴ニTネ⁴ネ⁴ネ⁴ネ⁴ネ⁴ネ⁴ネ⁴ネ⁴ネT\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H▮\0\0◀X「⁸「X「⁸「X「⁸「X¥⁸¥⁸¥⁸¥⁸¥⁸¥⁸¥⁸¥⁸¥X\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0▮\0\0",
"\0¹²|³⁴✽_",
--11.beat game (p43-44) 
"\0\0\0\0\0\0ク⁴ク⁴ク⁴ク⁴クT\0\0コ⁴コ⁴コ⁴サ⁴サ⁴サ⁴シ⁴シ⁴シ⁴シ⁴シT\0\0チ⁴チ⁴チ⁴ト⁴ト⁴ト⁴ツ⁴ツ⁴ツ⁴ト⁴ト⁴H▮\0\0ト⁴テ⁴ト⁴チ⁴チ⁴チ⁴チ⁴チT\0\0ツ⁴ツ⁴ツ⁴テ⁴テ⁴テ⁴ト⁴ト⁴ト⁴ト⁴トT\0\0ノ⁴ノ⁴ノ⁴ヘ⁴ヘTヘ⁴ヒ⁴ヒ⁴ヒ⁴ヘ⁴ヘ⁴H▮\0\0ᵇ⁸ᵇ⁸ᵇXᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜXᵉ⁸ᵉ⁸ᵉXᶠ⁸ᶠ⁸ᶠX▮⁸▮⁸▮Xᶜ⁸ᶜ⁸ᶜX‖⁸‖⁸‖X⁙⁸⁙⁸⁙X■⁸■⁸■X▮⁸▮⁸\0▮\0\0ト⁴ト⁴ニ⁴ニ⁴ニ⁴ニ⁴ニ⁴ニ⁴ソ⁴ソ⁴ソ⁴ソ⁴ソ⁴ソ⁴ツ⁴ツ⁴ツ⁴ツ⁴ツ⁴ツ⁴ツ⁴ツT\0\0\0\0\0\0\0\0チ⁴チ⁴チ⁴チ⁴チ⁴チTH⁸\0\0ヘ⁴ヘ⁴ホ⁴ホ⁴ホ⁴ホ⁴ホ⁴ホ⁴ネ⁴ネ⁴ネ⁴ネ⁴ネ⁴ネ⁴ヒ⁴ヒ⁴ヒ⁴ヒ⁴ヒ⁴ヒ⁴ヒ⁴ヒT\0\0\0\0\0\0\0\0ノ⁴ノ⁴ノ⁴ノ⁴ノ⁴ノTH⁸\0\0▮⁸▮Xᵉ⁸ᵉ⁸ᵉ⁸ᵉ⁸ᵉ⁸ᵉX■⁸■⁸■⁸■⁸■⁸■X⁙⁸⁙⁸⁙⁸⁙⁸⁙⁸⁙X⁷⁸⁷⁸⁷⁸⁷⁸⁷⁸⁷Xᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜ⁸ᶜX\0⁸\0\0",
"█¹²_³░⁵_",
}

soundfx={
--1.jump
"ソ⁸ソ⁸ソ⁸タ⁸ツ⁸テ⁸ト⁶ナ⁶ニ⁴ヌ⁴ノ²ハ²ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0H⁴\0\0",
--2.flagpole
"コ⁶ス◀タ◀テ◀ヌ◀ヒ◀マ◀モ◀リ◀ワ◀ュ◀ュ▮\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0Hᵉ\0\0",
--3.fireball
"ク⁸ト⁸ミ⁸ワ⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H⁴\0\0",
--4.pipe/damage
"ル⁸ル⁸メ⁸メ⁸ヒ⁸ヒ⁸ト⁸ト⁸ル⁸ル⁸メ⁸メ⁸ヒ⁸ヒ⁸ト⁸ト⁸ス⁸ス⁸カ⁸カ⁸ゅ⁸ゅ⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I¹\0\0",
--5.plip
"ヌ⁸\0\0\0\0\0\0ホ⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I³\0\0",
--6.stomp
"ニ⁶ヌ⁶ネ⁶ノ⁶ハ⁶\0\0\0\0\0\0ホ⁶マ⁶ミ⁶ム⁶メ⁶\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H²\0\0",
--7.bump
"キ⁸カ⁸エ⁸イ⁸ア⁸イ⁸ウ⁸エ⁸オ⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I²\0\0",
--8.swim
"ナ⁸ナ⁸ナ⁸ナ⁸ナ⁸ナ⁶ニ⁶ヌ⁶ネ⁴ノ⁴ハ⁴フ²ホ²ミ²ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0ら\0H¹\0\0",
--9.bowser fall
"ソ⁸ケ「ウ「っ◀れ◀れV\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H⁘\0\0",
--10.1up
"h	hYk	kYt	tYp	pYr	rYw	wY@¹@¹@¹@¹@¹@¹@¹@¹Y¹X¹P¹P¹@¹@¹@¹@¹@¹@¹@¹@¹¹⁸\0\0",
--11.powerup
"ノ⁸ト⁸ノ⁸ヘ⁸ミ⁸ユ⁸ミ⁸ナ⁸ノ⁸フ⁸ム⁸フ⁸ム⁸ユ⁸リ⁸ヲ⁸リ⁸ヌ⁸ヒ⁸ホ⁸モ⁸ホ⁸モ⁸ラ⁸レ⁸ッ⁸レ⁸\0\0\0\0\0\0\0\0\0\0I⁴\0\0",
--12.tick
"ヤ⁶ヤ⁶\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0H⁵\0\0",
--13.kaboom
"ウ⁸イ⁸ア⁸ょ⁸ゅ⁸ゃ⁸っ⁸ん⁸ソ⁸ス⁸サ⁸ケ⁸キ⁸オ⁸ウ⁸ア⁸ゅ⁸っ⁸を⁸ろ⁸る⁸ら⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I²\0\0",
--14.vine
"ス⁸ス⁸ト⁸ナ⁸セ⁸セ⁸ナ⁸ニ⁸ソ⁸ソ⁸ニ⁸ヌ⁸タ⁸タ⁸ヌ⁸ネ⁸チ⁸チ⁸ネ⁸ノ⁸ツ⁸ツ⁸ノ⁸ハ⁸テ⁸テ⁸ハ⁸ヒ⁸ト⁸ト⁸ヒ⁸フ⁸H⁴\0\0",
--15.grow
"ス⁸ス⁸ト⁸ナ⁸セ⁸セ⁸ナ⁸ニ⁸ソ⁸ソ⁸ニ⁸ヌ⁸タ⁸タ⁸ヌ⁸ネ⁸\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I⁴\0\0",
--16.coin
"/⁸4⁸4⁸4⁶4⁶4⁴4⁴4r\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0¹\n\0\0",
--17.flame
"♥	🅾️	⧗	あ	お	け	け	け	け	け	け	お	あ	⧗	🅾️	♥Y\0\0ゆ¹ゆ¹ゆ¹ゆ¹の¹つ¹す¹け¹お¹あ¹⧗¹🅾️¹♥¹♥¹♥¹H⁸\0\0",
--18.shatter
"♥	す	♥	お	♥	の	あ	⧗	♥	♥	す	🅾️	♥	♥	♥	ゆ¹ゆ¹♥¹♥¹♥¹🅾️¹す¹♥¹♥¹⧗¹あ¹ゆ¹♥¹お¹♥¹す¹♥¹H³\0\0",
}
__label__
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
ccccccccccccc777cc7cc777c777cc77ccccccccccccccccccccccccccccccccccccccccc7c7cc77c777c7ccc77cccccccccc777c777c777c777cccccccccccc
ccccccccccccc777c7c7c7c7cc7cc7c7ccccccccccccccccccccccccccccccccccccccccc7c7c7c7c7c7c7ccc7c7cccccccccc7ccc7cc777c77ccccccccccccc
ccccccccccccc7c7c777c77ccc7cc7c7ccccccccccccccccccccccccccccccccccccccccc777c7c7c77cc7ccc7c7cccccccccc7ccc7cc7c7c7cccccccccccccc
ccccccccccccc7c7c7c7c7c7c777c77cccccccccccccccccccccccccccccccccccccccccc777c77cc7c7c777c77ccccccccccc7cc777c7c7c777cccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccc77cc77cc77cc77cc77cc77ccccccccc94ccccccc77cc77ccccccccccccccccc77cccccc77ccccccccccccccccccccccccccccccccccccccccc
ccccccccccccc7c7c7c7c7c7c7c7c7c7c7c7cccccccc9994c7c7c7c7c7c7cccccccccccccccccc7ccccccc7ccccccccccccccccccccccccccccccccccccccccc
ccccccccccccc7c7c7c7c7c7c7c7c7c7c7c7cccccccc9994cc7cc7c7c7c7cccccccccccccccccc7cc777cc7ccccccccccccccccccccccccccccccccccccccccc
ccccccccccccc77cc77cc77cc77cc77cc77cccccccccc94cc7c7c77cc77cccccccccccccccccc777ccccc777cccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffccccccccccccccccccccc
ccccccccccccccccccccf444444444444444444444444444444444444444444444444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf4f4444444444444444444444444444444444444444444444444444444444444444444444444444444444f40cccccccccccccccccccc
ccccccccccccccccccccf444444444444444444444444444444444444444444444444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf444444fff444fff4fff4fffff44444fffff4fffff4444444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf44444fffff44fff4fff4ffffff444ffffff4ffffff444444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf4444fffffff4fff0fff0fffffff4fffffff0fffffff44444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf4444fffffff4fff0fff0fffffff4fffffff0fffffff44444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf4444ffff0000fff0fff0fff0fff0fff00000fff0fff04444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf44444ffff000fff0fff0fff0fff0fff0ff00fff0ff004444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf444440ffff44fff0fff0fff0ff00fff0ff44fff0f0004444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf44444400fff4fff0fff0fff0ff00fff04004fff0ff044444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf4444fffffff4fffffff0fff04004fffffff4fff0fff44444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf4444fffffff0fffffff0fff04004fffffff4fff0fff44444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf44444fffff004fffff00fff044444ffffff0fff0fff04444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf444440fff00040fff000fff0444440fffff0fff0fff04444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf444444000004440000044000444444000000400040004444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf444444400044444000444000444444400000400040004444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf444444444444444444444444444444444444444444444444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf444444444444444444444444444444444444444444444444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccf444444ff444ff44444fff444fffff444fff444fff4444444fffff444fffff44444fff44444fff4444444440cccccccccccccccccccc
ccccccccccccccccccccf44444ffff4ffff444fffff44ffffff44fff44fffff444444ffffff44ffffff444fffff444fffff444444440cccccccccccccccccccc
ccccccccccccccccccccf4444fffffffffff4fffffff4fffffff4fff0fffffff44444fffffff4fffffff4fffffff4fffffff44444440cccccccccccccccccccc
ccccccccccccccccccccf4444fffffffffff4fffffff4fffffff4fff0fffffff44444fffffff4fffffff4fffffff4fffffff44444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff0fff04444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff0fff04444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff0fff04444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff0fff04444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff040004444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0ff00fff0fff0fff04444fff0ff00fff0ff00fff0fff04ffff0004444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0f000fff0fff0fff04444fff0f000fff0f000fff0fff040ffff444444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0ff00fff0fff0fff04444fff0ff00fff0ff00fff0fff04400fff44444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fffffff0fff0fff4fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff0fff44444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fffffff0fff0fff4fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff0fff04444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fffffff0fff0fff0fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff0fff04444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fffffff0fff0fff0fff0fff0fff04444fff0fff0fff0fff0fff0fff0fff0fff04444440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff0fffffff04444fff0fff0fff0fff0fffffff0fffffff0fff4440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff0fffffff04444fff0fff0fff0fff0fffffff0fffffff0fff4440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff04fffff004444fff0ff00fff0fff04fffff004fffff00fff0440cccccccccccccccccccc
ccccccccccccccccccccf4444fff0fff0fff0fff0fff0fff0fff0fff040fff0004444fff0f000fff0fff040fff00040fff000fff0440cccccccccccccccccccc
ccccccccccccccccccccf444440004000400040004000400040004000440000044444400040044000400044000004440000044000440cccccccccccccccccccc
ccccccccccccccccccccf4f4440004000400040004000400040004000444000444444400040444000400044400044444000444000f40cccccccccccccccccccc
ccccccccccccccccccccf444444444444444444444444444444444444444444444444444444444444444444444444444444444444440cccccccccccccccccccc
ccccccccccccccccccccc00000000000000000000000000000000000000000000000000000000000000000000000000000000000000ccccccccccccccccccccc
ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccfffcfffccffccffcccccfffcccccffcccffcffccccfccccccccccccccccccccc
ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccfcfccfccfcccfcfcccccfcfcccccccfcfcfcccfccffccccccccccccccccccccc
ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccffcccfccfcccfcfcfffcfffccccccfccfcfccfccfffccccccccccccccccccccc
ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccfcccfffccffcffccccccfffcccccfffcffccfffcccfccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
ccccccccccccccccccccccccccccccccccccccccc44ccccc777cc7cc777c777cc77cccccc77cc7cc777c777ccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccc4444cccc777c7c7c7c7cc7cc7c7ccccc7ccc7c7c777c77cccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccc4444cccc7c7c777c77ccc7cc7c7ccccc7c7c777c7c7c7ccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccffccccc7c7c7c7c7c7c777c77cccccc777c7c7c7c7c777ccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccc7ccc7c7c777cc77c777cccccc77cc7cc777c777ccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccc7ccc7c7cc7cc7cccc7cccccc7ccc7c7c777c77cccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccc7ccc7c7cc7cc7c7cc7cccccc7c7c777c7c7c7ccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccc777cc77c777c777c777ccccc777c7c7c7c7c777ccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccccc5555cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccccc55rrrr55cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
ccccccccccccccc5rrrrr0rr5ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccccc5rrrrrr0rrr5cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
ccccccccccccc5rrrrr0r0rrrr5ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
cccccccccccc5rrrrrr0rrrrrrr5cccccccccccccccccccc777cc77c777cccccc77cc77cc77cc77cc77cc77ccccccccccccccccccccccccccccccccccccccccc
ccccccccccc5rrrrrrrrrrrrrrrr5cccccccccccccccccccc7cc7c7c7c7ccccc7c7c7c7c7c7c7c7c7c7c7c7ccccccccccccccccccccccccccccccccccccccccc
cccccccccc5rrrrrrrrrrrrrrrrrr5ccccccccccccccccccc7cc7c7c77cc777c7c7c7c7c7c7c7c7c7c7c7c7ccccccccccccccccccccccccccccccccccccccccc
ccccccccc5rrrrrrrrrrrrrrrrrrrr5cccccccccccccccccc7cc77cc7ccccccc77cc77cc77cc77cc77cc77cccccccccccccccccccccccccccccccccccccccccc
cccccccc5rrrrrrrrrrrrrrrrrrrrrr5cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
ccccccc5rrrrr0rrrrrrrr88888rr0rr5cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc55cccccc55cccccc55ccccccccccc
cccccc5rrrrrr0rrrrrrr4494prrr0rrr5cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc5qq55ccc5qq55ccc5qq55ccccccccc
ccccc5rrrrr0r0rrrrrrr4p9p990r0rrrr5cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc5qqqqq5c5qqqqq5c5qqqqq5cccccccc
cccc5rrrrrr0rrrrrrrrrrp944r0rrrrrrr5cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc5qrqrqq55qrqrqq55qrqrqq5cccccccc
ccc5rrrrrrrrrrrrrrrrr448484rrrrrrrrr5ccccccccccccccccccccccccccccccccccccccccccccccccccccccccc55rqqqqqqqrqqqqqqqrqqqqqqqc5cccccc
cc5rrrrrrrrrrrrrrrrrr98p8p9rrrrrrrrrr5ccccccccccccccccccccccccccccccccccccccccccccccccccccccc5qqqqqqqqqqqqqqqqqqqqqqqqqq5q5ccccc
c5rrrrrrrrrrrrrrrrrrrr8888rrrrrrrrrrrr5ccccccccccccccccccccccccccccccccccccccccccccccccccccc5qqqqqqqqqqqqqqqqqqqqqqqqqqqqqq5cccc
5rrrrrrrrrrrrrrrrrrrr44rr44rrrrrrrrrrrr5cccccccccccccccccccccccccccccccccccccccccccccccccccc5qqqqqqqqqqqqqqqqqqqqqqqqqqqqqq5cccc
m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990
94440440944404409444044094440440944404409444044094440440944404409444044094440440944404409444044094440440944404409444044094440440
94440440944404409444044094440440944404409444044094440440944404409444044094440440944404409444044094440440944404409444044094440440
94440994944409949444099494440994944409949444099494440994944409949444099494440994944409949444099494440994944409949444099494440994
94440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m40
40409440404094404040944040409440404094404040944040409440404094404040944040409440404094404040944040409440404094404040944040409440
99409440994094409940944099409440994094409940944099409440994094409940944099409440994094409940944099409440994094409940944099409440
40040004400400044004000440040004400400044004000440040004400400044004000440040004400400044004000440040004400400044004000440040004
m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990m9994990
94440440944404409444044094440440944404409444044094440440944404409444044094440440944404409444044094440440944404409444044094440440
94440440944404409444044094440440944404409444044094440440944404409444044094440440944404409444044094440440944404409444044094440440
94440994944409949444099494440994944409949444099494440994944409949444099494440994944409949444099494440994944409949444099494440994
94440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m4094440m40
40409440404094404040944040409440404094404040944040409440404094404040944040409440404094404040944040409440404094404040944040409440
99409440994094409940944099409440994094409940944099409440994094409940944099409440994094409940944099409440994094409940944099409440
40040004400400044004000440040004400400044004000440040004400400044004000440040004400400044004000440040004400400044004000440040004
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000

__gff__
3d721b3cb21b3dd21b856963096eb56d582adda187b13c520b3d620b3c920b3da20b2553502a5432aa43631963b96513065d4025cd13a251830255530817385432fc52ba9653a165b700bc041a0151b0c5d02190c3a2e61beb26e69beb862921063cda744601e7d92e7227409d0748551635d56339748791d3d2c92f35740600
00020c020182202bb403fa003091013d12027b201b24014d13029b300c020132301962070a012d1301ca2013d620165201ea200c020102304b9012d2201b1201e23065901dd120569000000a010a16da17f18080c1fffff997efffff9b002022241602580a3e16fd1b951fd7964a09dffe1a40424414363c1c040c5c9db6b828
__map__
1c0e080cfb4d840cca043574163417741074b6b0c6d910ce824bab0c9d824c4b95d91bd824a0643e796d92b047bb4241e344e74b134b33b4d8143d3465741a741d74c1b4ebab6d80b94241074c2b4ccb0e6d42b043b181421314c0b0dc80e4d4299910db8f8830c3da0b88341a70e5d47a3904c0b516d1a52a70200b0a010a0b
61f080cc43a742b7344dd64bdb4c0af1b0f3a1f592f783f983ff92fb920a7d672894388708d7098209d209a7146e54fcaf1a10a4d4140aa2564eba4beb0a62180064738a730a2d2310a34020a372184700a84140ac231bc83455644964b0b4b934cc70a4d6518445479090924d2dba781ad720aad91298919c914b1ba3900e5d
429a969a1f4c776ec16ec7f98399d969a16b18445676db16db9564a0a0d9920aa2691667178154082800aed2399b12a281a681aa813c0e080c11107c2db32c8875ca4438b3256e25d80c0db22c3746c836a85114cc282d51c2c31cbc41cc4378c3343b86c78c1dc41c6825cc55857a485d418d314b046b576bc85d0081d31c2a
33c867756e4c1dc21c483581b28841ca8355725081dc330e4630c6430a82565a40200b6b1513bd605181a11d1145d680400a1a01b1b0cb1b0981d06e01f20d81e0d1720a9243e41a74075e940777500200d921a3821b5227755c0751d5c075c5b0e3d84e52275353075c8001a0d201a8207548f07583c17703b177c8c0e1d169
87b49b349e349a749d798d72eb14491349071f0d9c1ec7ee216b957a7739ada01c0e1206080cfbf8211010e4d43bd42430749c747c34b864ffa212d8ae724cab425d344267343574e764cbbb4d80b642465342f73aa724d4b4e2a00cd934b144bc434833425724d7b00ad924a7724b770ced91be42a390aa724b394b8b45d300
bd924a2634e9a008d914fa92597ab4d44441741a745c34c2b599a59bab9d8149a330e28a08154ca4e9a518d1a52c70ac0b260cf2ac928eb12901f252d8208b42636a67962a1d7484b22aa6125a81063e82a2d8363796746280d725e11225e9123c222b3d522b2777839264c9064f6067d5252d4202a3212a992633763e267aa6
423164c8064f502a7d4325781086a263aa654916473064d5081d522537102a883654906413164f603c3d24b27183d824b28c885a086b289a0253102254370643316474064c602a3da12a5923df25b3cd23b25c40725d4108fc28f92643a16567064fa025cd44025c8402ad2125440925241067da643216586025cd13a2544302
548302b992fc5673a651706553164a403c0f0ea41080c197c811073ee8fc8c71fd923efd8e663084d433ef8e4e7787d40885089408a508b40588688d4089318b403e48956f73e4d8956f781d428c4243633e374c0dc712ca823ef8e567a85d455885663085d733e2a73ef8758772cbd812cf818d552c3d813e788c0dcc108fc4
0d18914040700b0e0d47134d6014e6f5111a1161400a1b0111b0cc1b0911d06200d9fd2810d6620db8104371787601e0d911a5821a2131b22377bc81751d8d075747075d8b0777c31d5d830759810773c50d2d103e0939497ec963f61c3f91c6d5c6d546e826e8aed157525d075c95186db286721bc9220d9173d5777ad1e3d1
c2019198719c7173151f0d9c1ec7ee210a045073366b957a871a01439ada500e1206080cf1101bad82436641074136599a59c99ddc2a081a6724b5bbdd80a9814d5b0e9d4220d872cd77a390218d820681bb414a2346a3f5834d274cebbfd49bf8aa7724e5a435d3411354ea6a266a5a0e8d4490c39ec1b172b14148334bc64b
b7b6d47b687994143c7417341c341774e5a4e824dab24fd6b68544774eb659ca5999595a0e8d4792c24ed4518d1a52c74e02500e080cf11074e1da4d8b501da4fba87d8243c4f1b0fc9246dd344d7fba1ffa14e2a4d7b4eea90dc159c756fda9bdc1be50fea14d7b90dc14e6a50ca4f6da88d53a981502a4efa4d3db4dcb0e0d
47525d75111a300a080c11107c2d934c5657cdc214b956bc36bf7c4db62cb83585508a52cea93cf65384d82c723b88114311564456786fc5c1dcf1c1625c5625c9625cd328825086508a508e20569a81d4088408a40c4a33702176bc86be4c1d825c8439cba43cc62389318d508c906b6ac4dc21c79b456c756e75723709d146
b3513ad60080c25171a11c1144d6f0400a1b0111b0cb1d061b0921a0d1a909195919a919f91730573a5753a40758a2075da00e1d91e31a20e9142a7243b7e5d12e5b2ef12efb2756400756a81efd12efb27504a0750ae181d52208911ba93ea1573877504e1750a40200d922069220c921bf117316737673d694d71ef101f0d9
c0a42121ec7ee216b957a8739ada1c0e1206080cf1101439d74193a5815591090d9189808a718c809ee93410341234107412742ad734ac389d53f79287d53a4725511087d53a47295d9142277b5814347424339ed92a39094d919e91fd92551100e0e4744c740000a511d1a52570200d0a010a0b61e080ce9b919f9192d920a4
2f20a69410ae8f38bb2b68545c70aed8130a42b244b24db799d199995422314227142672437749f66eb7bcd85b141480349054916492744d7a881ae454eda0c9d91b7804617a4815f3b5f8b227d8984099919d9130f91ab724f4a91d9590169b959b14b742b78345836d326d396ec46ecb0c3da0aa81ae724e9a90d910e8419b
945fa89b146dc36dca0a0d2f20a050182790ed42b28945174f8a97d910a995216b717d150af2f9a4455f3b0afd2099bd120ae219a6816c0a080c19f901107320dc032348337848432887456c656d6310d3932748334b131c8486a243b056795744313d7580608920701176ca96ce7313d66321c03162a3188432a48835286128
97056e2564a314d847011870c15313da2319938060883070716321d8431557339c08174322d9308dc36c88136d6011815131a004122140d6d040121a01d1b0cd1b0911d06e0152079120b91d2d5f32e857d3d5f39665a881d3d5f374554174c801d3d573ed22ed923b392208d96d6910d9710dd600de702da904db920df5011a
0d531a09392419840e9609c41743d5017489413b6d223b662d0d404e1119314e893ee911f0d9c1ec7ee21734b7429007a8739adadbd5f31b0dc71a017dd222dd922d2d5f32e8573b829d8d570d89701a0d911a051d6d910d9710dd60020896ee70da930daa03df5013b8291a0d511a09105c0e080cf11074e0da4d3b4debacd8
14f9a91d91a38159d74d1db4dcb9cd93ba4246b3f98310a8259795bfda04d7b92d91f4924d9b4efa4d7db98d92b5814747f38310c80ac505bfa04f0aa3d905baa00e6d4330d44592a5966517d1a52b705c0e080cf0ec42110785d329a92bd858d72bd44100815b160549a0ecd42452359876ae7210d80ee42a7814bf992d9142
e7430564f4744b17b9d72863189b19c93b641494748536a065bbda059a7b6d879f91b64646d3a3906a866ab245ed944d9f192618bb3d8290a6b94456d24cbb9ad929f910cda0bc438c314587596959380e7d47999000c60759a352cd75181a100e1206080cf110194d919f954207110da310ab45580097d91b540b981454344b
7103811009299d918e820e5d429a928c61f9830e3d459670003b209da2ba52bc924aa689d72a6810ead439f96bf71491349175511098d900ef44b2b44326413695d95b561b8a2b780448794d920e94700e51840900a51ad1a520d7100e080cfba821107b7d4249874483a372ac724eaa100d70a040a390a590ae7259b8b3d804
54710e80a863ae505f6b0cada0b344bd43a3904b33481d34927a081a490a754ae815fcb0c6d82be8310f80a990af419bd95b340b748a3905f832edd91ba71bd4046c3a390a7900e5d41989021c8b141b082a981b0d42b08210780a741ae725f3b4b9ba3d90a581a772ad810e7d47a97259e152cd75181a800b080c11107c2dc2
1c5825c8c218c11cf8356cc8c5dc21cbc218b36546a6b946bf6c1da3343716b556cb7c1d84589417071470f13c5d226c59448512ca726cdc21c1dc31c7c218473cb8455d00c1dc41cbc21544a70f136b745d0080d41c4427c4c31c78356fd681d618a21cc4296f156f966f5713ad6011c1080c25171a40000b144d695c0e1206
080cf1101bbd4245b35b3a05cc959a9427d735b4a05be9159c8bed845c89596999d914417f080ac815b0605b4a05919b2d46b2864ad3ad816a466a62add815b8a0a3d905baa04e2ab6d44b684fd92a0906a966a7a98d900e944b5714570b9515c29547a0e2d475f93513d1a5277040141a01f1b0cf1b0921d061b011200d9aec
136f266f677355342d6d65b3d7d5a0d69c01b6d511a681d6d5133585dd9223b392204d9220892d3510d6520da590de652757600d6d520d7920db560dc960d4d520d59201a951e960349a1bd943b0d6290d72967190d71947198711f0d9c1ec7ee217a87735639adadad5d3ddd92235851a0161b0c6342d63b829d65b31a9d51d
d922349ad96021b0d91d3d510da590de65220492208923b829d652001c1a12061101080cf5f2db4deb4d7b2edd91a3724faa92d90959098904eca80d70ac724d5b89d704a06a281ae725f1b82d708d31a8724dcb0c3da04e7a50caacd81502abad4749e744e3f9834d4b2e9d912ee91f383591859c7b8d7746a6939059182e5d
934ffa9dd958f71f2a19dd90ae814d8b0c6d73080cc90919491a2725feb4d1db4d8b0e3d448b714c0b5fbb83d70929297928870ffa19ad948c71f3a14e1a90d9381714ecaa8d81503a0e7d4700d50800b70697909990a39052cd75181a1c0e1107080cf9f900e1d4700570642d7355a105982592694d909d900bb4247c354ca2
e2d9198909f9059984015064040034081009ed91bd8159285958bb4094d905b5a05cd959c759f8b3d81be8145475b9a05ffbb6d8044875b3b0083c05b770f7805bd915f9b5fbb9ad90a390ae9059ba2e0d919495ac729ed90a3905bfa059c859a759f590d920e6435cf94ba64b885fdb0e7d4700a80500c51859b3518d1a52c7
1c0e1107080cf148d655b2a059e7145d6b5b291bcd47bc87a5726aea95d919b9114f6345230d786a16148d63ff925b6a059d9141d6730d829cd91b347b3874543ae726a566a8a90d911446f4e9a146d6d6a2a6afa0c8d9114c6ea88114dd6044e76a1a6a9a94d9bf3a1f6a0f880fa6010c4013cd6011e15161a146d670401d1a
01f1b0cfe095206941d06a3d921bee92a3924d8b202d98dc5306b5c0cad66ee913ba23a165a3e92aa83a4d92ae835f2b5f0b59d959b8200d92d88104967a84159b959d83b8d291b6e93a392ac6520cd93a4566682a4d65e6d991a01f1b0cf3b826400206a3d92aa92205d94ea25ea9573796a1a1f0d9c1ec7ee217a773aada1b
0e910c1750ca663b8d291b0e913b8d291c00080c1110716aa0cc8020000a4962b41685448466848620000a31b30ad514847784b7b38844c7200036348633872145532000b31b0a3872004951837783b945d720000a4165bb510042528544855444e59c048f5f380c59490710d980d32844f85d3290d9f87b209005380c694908
f5f710d9370d700825f373d601854637c601373d510387503895038b5038d5038f50874993d9c85a207c03080c4949031c828c72310d46312a031646326a031a6432e3733f91803286328a528e2483d810e84730ed191003aa281a681aa810ac03260c4290142ab922ae3125a5402a3d8325991225f91225911225f1123c521b
__sfx__
0dfbbfcf0f1611f97727f7737b053c2013cc773bf773f8073f7703ef7702f773f1053ef77009773fb243ff7310e73164603f8262fe730654530d673ff603ff7731f77079773ff443f77539f772fc773f1363ef77
e5f1ffe73ff75397711cd4701d373f77728b773af463f77029f771f8573f7143e16410c77372653ff7728f772fc673ff323f77335f772fa773fb353ff771ae773f0343ef7622c45181523df7727d773fd663ff73
ef32478e34f771ff673ff633ff7737f7125f770f05430d673ff143ff7338f771fc773fb263ff733cf771be773ff113f7730af7224f770f1431ee5531f563f773359673f7253ff7735f770fb773f7553eb3323f77
1276f2eb39f773fe773f9452fc773fb453f7753ef770ff553ff713ef7717f773fd5727e773ff673ff3433d672ff1725c163ff711bf771fd773ff563f7773d8773ff433ef7735f773fb773ff363ff773db131fd16
ffe2ffff3fd773fd753ff77078673ff7700f773f73130f773f7301ee773f77438f773ff203cf773fd143ff773f8471ff3206c773f5623df773f3402cc740fb373ff740f673016133ff773fc073ff7715c473ef77
7fc692f4338773f77723f773f7533ef773ff163ff77039773f77724f773f75424f773f7743ef773fc263fd7401c7704f773ff721cd573ff7716c773ff7702f771f0621ee773ff7039f773ff413ff772f6443ef77
04f9ffff08f773ff753cf773f9743ff772fb673f7770fe673ff770f7743bf712b7763bf7727f7717f773f2760ff773f35432f372dd473ff772083006a473ff7721a263ff770b2322f9771f35722f473ff7708001
37c6d8f1228712dc773f9353ff771fc6721f773ff1122f713ff633cf633ff771f911208753f77304c773ff7730f773f7703df401b2521f0140e5072d9672787104f13353433632709724367650673320c3204e35
2309b8041da3333d4324043331003ef443931701d261ab0327f233e5573fa44081441c2630771237f410891725f4721a0628e561101217615089042fe653d7442043421b441b6342e422079770843739a153cf11
583e0bc3071573d86703431046730d63408100398170280733a30301513b8471b54438210395370cf77009073b977102010d1403f7301e91433f063b545029413f80703b111f1043ef440e2443764431a2017677
92e4ce750cb720831213613234353e9070bd37244143813621704027011ea660fe303f1172487134c3436944115271e50201a44154471df42077172407111440233023c7501e1721ee16388702b320225143dd76
8dff0f1c1d4651ea242ee6723f7118e10370133ab6631b56399653f90133c343987326e2121b42345223536310a672117136b30239263e977388360f81631277124433af61070253e6611dd43387340f32221c43
8484446420b472465338f4629673208672db5324b440e13632567369763897031762071010d6522165115e35017723cb050ec303cf143f0323b011397662e775009723d83122b0437e2401f410da631467734c40
1cf01e9a0947732f70268611b16625d021967518c77130203c74437924081353ef0309f3332d4407f7009d771801112011145443861107b640171724c5037d0613e1718223090112cf4633f342f0600da243ed00
fe20bf0c24470013631757037f470753139a1217d661f8370f6210bf2307162137223e1070417312c4722b5731926197701f0201cc433cd40036120dd630991731f770ae670aa2020d112c805238610ad3423427
6810f94d38a303077309e3602d5238f0611733367103fb070ba672f54310b24080710e32211e7539f20307013e776093723ef7704c73270111201112077104300d9452f9373f065007230463219c742543125b54
df2fdc4930f241ae15193433ad550fd461bb6730a26325431ef060a9700b57007770026523ee75387102c144083072cb3118341231223293004e770592229675387043e701054431c5411461408f243fb2005172
c7e338770e82004e07018210082037d470306007473303241ec470b63331f11273442482010b03309341e8771a530237770077512a012a22202e770d11221f11176123c77108c1614e5620d32244550034303f44
969be4de30a463f717089401dc17349371b6670b7100697034c7504d323f2220932209176099110b3463cb011d4433e1543a266326621b26609a4033f77226743e347234400f0441aa4403817244372e66209144
db9b6e8908422098671566424971310340f67538275263411ba62214050754605d511f8361cd4218f043752118704028403d333360260796130907260523fa242155205c013c4260da10254170ce241e90420341
44480213327223bc3707f412746530671220520f9121d2640e771320060e4323a63012c0401a002b230301413936508d060f6162e65207d7237235024460a56317f15083541c4441244419226114640c11306135
081c9ec812263217071411103b70102641a641168353bf31244043cc7324e341cd5111454372711203603b532587123e3027a113a85536024122450e2510f2442c44419c643d17139b7720c663e1452251624516
1cb1035906955108011c12711a26090610105603707309251a4331f357389170376718443361611b6121cc133cf052e5640e255108130d01404c233d71109d052c5441222436622112261db432ea0109b4209f07
91c2515f0254312c44042220df143366609554089642491523222093441840617d4404b170597012401112262224003e443167336262191213364015c050f4262f94023d56110653200206d3021c611613738b15
9584209612c132306402c41228150c7043893124974041123810504104380000607104841120541037131d203900705260083020d4023a1753281206104123202106110224063410124011c103c3051182535945
118604362640714854114010c612398012dc021e6301087019226228203c4442891307e501f866332633421103f3423a11276063c4650853209111099542446712a202165119c470134318a041802419f1103b67
e24a66e305215046102357028424340021c0423c061091500404022c34127163e6701962021161146602897100a201093411c5513a4408222099112c0201ce572575731e3634f70041352043513d353822636c01
c7599ee71fc410dc410d654265172621107b443690406010203642ff2617202267543e5433e544133652c7530845004f07381710231102312066022c8631f916399752c0220382236141046363074124f5402170
4a12be4807e76287061fa661044426e031c122312222b2441aa512440417b260e40725410193010445300b173cb163a02227c21088153cf071c4072c3431640036c4027d503647436c012092423e613444426c06
6480904a104461a20330f242f4343800112a052357006746071311c44302a20204511c0372cd0001d3120430399322193508a4115a220920132e432b1132d6750ac40258703a8240a4263226304a32122320be10
420901f53201219c0714e1211b50086463eb442fc303e906176163b7323aa6610c513a8112fb400462400406160332c27226c74218422eb4014e5432c04168073036129017087471f0441a672113673323536451
b7fe12120b20214a20304460d5221232218c152d0443220112c0628b770834712632205352ed5007d743c1650737217f0425c1331d442c1653245137a6426f4721c10093612c16129537104552a4471e66120d14
9b6c3bb61aa553f0430fa263ca7135831276460e81110404120120811404444082020972406c561245416856383650da2610111120730715721c773d8260a94723f713df112cf2011c7416c4532e443626632662
4066f2002d54522c04132320913709302234460881000e35319751b45530470071121e76408f26094303f84621605040610d51218e64380230f331048203827000707189070c7071d4220ec351ed440731412043
e6c964901931101a0639c1035561360621d6021924021c441e83024c260a01526a240f0171f66622c512dd440c91104a011941103325128112012516e202081124c3424477244603987235b3009d5308d7024743
96e38cc31473108914130723e4411284520c0521f06001501970016a2034a702694413c61056100983703e3009b672614300d6212a67325123273123a55111522cc321f833233601674610a051f8541fd4030034
0620398432141374121c82421576235361c04420b070fa6712c45170353e0403290327f2717b24007070835206f211c01203c16084003916531d64084713e1471ec572374438a47224073db2327e47239140ec25
0792fbf20082121434124643a10716716073240243021f403c03702711025400ba01049643333602f03372533b771058070f513257301e467339612b7213612221d543e3041af6730d2719a412e753042263d814
cb0424f93c707061751130612f110b30205e20089711e422084501be562d5310c811100520637715e0207f171cd0438f122172438861328110ce142a9172c2140ee273ea551de1101663239470167732a0239120
e0751e010597327f0106f401d46736e34352371dc312480025a703cc670b90703947031720e07530c03112732f911091652bb740ee04200432067337f4721e4703e7723937087063d871031000d3651261223020
7a64cd310d352076473177012a643090012870029111c464048201393324b010805708043100120122007473089260875704644383611cd551a06020d343603402c403cc0110c5234a261fe503214410f1610c63
4710fe8f15e5638971139461ca6703a66312171dc65017010e077390720f70104905088142b051244112a63017e0329702073053ec752fc44096530b46334c461ac473f94621c713f0733e7360ec063d07107460
2248c84e1bb672fc203cd572334438d312477430d4634961077030836131e502b40020b363253639f240bd47314411ed240f0610bd602550109c07268111c2113b756275501ce14387013212626e163760026443
c464ff840fa0717b723f03539b111c81723e20128143f4021420424604244160e5473e5403cb271cf3739561319262247510a0418f030726136336309471ed352f0171062319e671af17034171897024a5430260
84842bf5030373434036901304041cf442d402214022102331f5700f5610122032441034503c3027b5533e62365050f7360367322c7333f53089442414328d6618372391171dd70047753256424b060da2004a20
261cf60b3f0053b726336460e64432a412dd342ec440a7771c91704b47238610997104f163ea472f4472c3750c0442146536d402c655337770a7711fb472947734f0707f243fd340e46700b01008462ab6621b45
fe30c7363f8620ea170f95324b010880024770271430e63229022004401af160042233a2431927391631f3201ed250295627a6629b471e8150345130b412c8370471116a700cc171d8131dc543bf672b9213b660
ff20ff3321c3702d3037c503d47734c341e3763f8620d34332f741fc731a1612f473089661f2600e2071fc5431a2430e3631f54315250411120815344772a7731cb6706f7002d1222a7505e301ce4205e703fd26
f238568d39f243ef3039b701f3452ac07078720c712387163b217248713544300f773f9441f00607a1621f0022973309203fc35138371c804257642004200700203103c04310a013990216c772cc71034433c772
87a487fc041441e2011230112a2617c5014171193723e2213eb44031100b015136543fc47314121c704188472d91613e11038100311126b5334b161f6611993010002241400962214e16142113277308c6408c77
1012124a3f76139a042f86719b303f77716a030875632e5717c471f943069170ba20046341e624122440812612224248732e4473947730b773f4130fe6713e743ff110bc403ff7324473307772277709f771fe11
a0412809291423fd36348142d3613fb1717c26172010e870307103f77709e3009f53047120f9263f9113821115e100361309d2623f773fe20303053e1021c2672486321f02248602bc4008f051a3112c7000d416
d9fe48fc1901429136092223e5201722109a54037712175404e30128731005402f010891232b1003a10030131ea142fc063f954230010677407111293120b36314b201f9273fb5118a0332544239132440126c02
ff7f70a63f712392423ff773840511a22022551243023a673ff63041422106721f770fb3000610130433883004e143e76416a0110a4424c4004a20049701877332b201011438b143ff7325f770df77365772cc77
5f4afc123f3220f0730e4140054021a201081403d4701a073f3443275406c311c0620c2051ea0710975303152e80707811183400fd16390013e0322f147389141236332b300f671248600fa110872212e6702f77
257c219412a0004f140f10004f140f1002a4300743612a5407f773f55021f023c30438c470814703714091411711111e1235622187101a83400d10101113282012b64124443c3502e44212c210767302f3108470
895042f804612112242572007420070263cc201f9143fb21071020ce710e2221272416647286403fa463f7233140625b1106326091120c11433e6711a473f734325053ef77319122244405c232407006d473f757
7f26440e02f771f66001430260073016009c303df512c40221c0109111094400926131a2630d541301409c060bc773f9603a7103f9073fb363fb7232c773ff7710f0612020142010a140210631467108c770f222
000000001603428474381422f14729431387100916604e112a4113090706e3027062097122f14700770128340754432654065663cf7438f752517709c44001471847300000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000002000340001400034000000000000000000140000000004000100000400000000000001400000000000000400010000040001400010000140001400
0000000000000004000140001000004000140000000000000000000000000000080000a0000a0000000000000000000000000000080000a0000a0000000000000000000000000000080000a0000a000000000000
00000000000000080000a0000a0000a0000a0000a0000a00000000080000a000080000a0000a000020000000000000080000a0000a0000a00006000180000a000180000a00008000204000a00006000100000000
000080100080000000000000000000a0000a0000a0000200000000020000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
__music__
00 093a7073
00 75351800
04 1f4e5904
00 4143130e
00 0c47486c
08 26285079
00 24616333
0e 2e202325
0f 27292b3f
01 4f4f6810
0f 40434547
0f 494b3b6f
00 61626630
00 5052541c
0f 61636567
0f 696b6d71
00 65385a5c
0c 5e782c2f
0f 73757779
0d 7b471f1b
00 2b2c7a7c
0e 7e303537
07 393d3367
0a 7d7f6b4c
0f 51555759
0f 5b5d5f53
00 497f3b77
00 4b4c7072
00 746a6d6f
00 690f577a
00 07765a6f
04 54362927
01 64393c48
0e 2f1f1c67
0f 6b7e610f
07 66177827
09 574f7f7d
0f 767e6747
05 707f7e7e
0f 72672f7f
0f 7e6c6f06
0a 610f3f0f
0f 7e797b7f
0d 607f407f
0a 417e177f
0f 0b6d7f71
0f 7f781f44
0d 7f25577f
0f 667f736e
0f 3f7f517f
0e 697c0f4f
05 7c4f7e57
0f 7f2f7f59
0f 7f0d7f5d
02 41097f3d
0f 7f3f3c7f
0b 437c3846
0f 1e7f637f
07 727f793f
03 7d3f3e21
0d 792d7f77
0d 7c6f7f3f
05 7a3f7e3f
0f 7f2f7f5f

__change_mask__
00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffff00ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
