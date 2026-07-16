-- title:  Balmung
-- author: petet
-- desc:   Explore an island of monsters and mysteries.
-- script: lua
-- saveid: Balmung
local t=0

function set(ls)
	local s={}
	for _,l in ipairs(ls) do s[l]=true end
	function s.contains(s,e)
		return s[e]==true
	end
	function s:add(e)
	 s[e]=true
	end
	function s:remove(e)
	 s[e]=nil
	end
	return s
end

SOLID=set(
{14,15,16,18,20,21,22,26,27,30,31,33,34,37,38,41,42,43,46,47,
48,49,50,57,58,60,63,64,65,69,70,77,82,85,86,88,98,116,
122,123,124,130,137,138,139,140,204,220})

CLIMB=set({17,19,61,62})

WATER=set({14,15,30,31,46,47,57,58,88,122,123,124,137,138,139,140})

GRASS=set({3,6,11,54,120})

function BoxSolid(x,y,w,h,climb)
 local l=x//8
	local r=(x+w)//8
	local u=y//8
	local d=(y+h)//8
	for i=l,r do
	 for j=u,d do
		 if SOLID:contains(mget(i,j)) then
				return true
			elseif not climb
				and CLIMB:contains(mget(i,j)) then
				return true
			end
		end
	end
	return false
end

local cos={1,0,-1,-1,-1,0,1}
cos[0]=1
local sin={1,1,1,0,-1,-1,-1}
sin[0]=0

function addAngles(a1,a2)
	local sum=a1+a2
	if sum<0 then
	 sum=sum+8*(sum//8)+8
	end
	return sum%8
end

function round(x)
	return math.floor(x+0.5)
end

function sign(x)
	return x>0 and 1 or x<0 and -1 or 0
end

rf=math.random
r1=math.random
r2=math.random

function clamp(x,min,max)
 return math.min(max,math.max(min,x))
end

function dist1(x1,y1,x2,y2)
	return math.max(math.abs(x2-x1),math.abs(y2-y1))
end

function dist2(x1,y1,x2,y2)
 local dx=x2-x1
	local dy=y2-y1
	return dx*dx+dy*dy
end

function atan(x,y)
	if x>math.abs(y/2) then return (8+sign(round(y*2/x)))%8
	elseif x<-math.abs(y/2) then return 4+sign(round(y*2/x))
	else return 4-2*sign(y) end
end

function getBit(n,pos)
 return (n>>pos)&1==1
end

function setBit(n,pos,val)
 if getBit(n,pos)~=val then
	 return n~(1<<pos)
	end
	return n
end

palette={}
for i=0,47 do
 palette[i]=peek(0x3fc0+i)
end

function Grayscale(amt)
 PaletteAdjust(amt,amt,amt)
end

function PaletteAdjust(ra,ga,ba,rm,gm,bm)
 rm=rm or 1
	gm=gm or 1
	bm=bm or 1
 for i=3,47,3 do
	 poke(0x3fc0+i,clamp(palette[i]*rm+ra,0,255))
		poke(0x3fc0+i+1,clamp(palette[i+1]*gm+ga,0,255))
		poke(0x3fc0+i+2,clamp(palette[i+2]*bm+ba,0,255))
	end
end

function CastRay(x,y,dx,dy)
	local xdist
	local ydist
	local cell
	local iter=40
 for i=1,iter do
	 if dx>0 then
	 	xdist=8*(x//8)+8-x
		else
			xdist=8*math.ceil(x/8)-8-x
		end
		if dy>0 then
		 ydist=8*(y//8)+8-y
		else
		 ydist=8*math.ceil(y/8)-8-y
		end
		if math.abs(dx*ydist)>math.abs(dy*xdist) then
		 x=x+xdist
			y=y+xdist*dy/dx
		else
		 x=x+ydist*dx/dy
			y=y+ydist
		end
		for i=(x-1)//8,(x+1)//8 do
		 for j=(y-1)//8,(y+1)//8 do
			 cell=mget(i,j)	
				if SOLID:contains(cell) 
					or CLIMB:contains(cell) 
					or GRASS:contains(cell) then
					return {x=x,y=y,cell=cell}
				end
			end
		end
	end
end

local function spr45(i,x,y,c,s,f,r,w,h)
	w=w or 1
	h=h or 1
	r=r%8
	if r%2==0 then spr(i,x,y,c,s,f,r//2,w,h)
	else spr(i+w,x,y,c,s,f,r//2,w,h) end
end

camera={}
camera.x=0
camera.y=0
camera.realx=0
camera.realy=0
camera.shake=0
camera.lock=false
camera.lockx=0
camera.locky=0

local function LockCamera(x,y)
 camera.lock=true
	camera.lockx=x
	camera.locky=y
end
local function UnlockCamera()
 camera.lock=false
end

local function ShakeCamera(amt)
 if amt>camera.shake then camera.shake=amt end
end

local function sprc(i,x,y,c,s,f,r,w,h)
 c=c or -1
	s=s or 1
	f=f or 0
	r=r or 0
 w=w or 1
	h=h or 1
	spr(i,x-camera.x,y-camera.y,c,s,f,r,w,h)
end

local function spr45c(i,x,y,c,s,f,r,w,h)
 w=w or 1
	h=h or 1
	spr45(i,x-camera.x,y-camera.y,c,s,f,r,w,h)
end

local STATE_IDLE=0
local STATE_WALK=1
local STATE_ATTACK=2
local STATE_FLEE=3
local STATE_DYING=4
local STATE_WAIT=5

local function Mob(x,y)
	local s={}
	s.x=x
	s.y=y
	s.dir=0
	s.err=0
	s.moving=false
	s.hitpause=0
	s.w=4
	s.h=4
	s.climb=false
	s.health=50
	s.invuln=0
	s.knockback=0
	s.knockbackdir=0
	s.lightness=0.5
	s.stun=0
	s.spawnx=x//8
	s.spawny=y//8
	s.spawntile=1
	s.delete=false
	s.enemy=true
	s.collide=true
	s.boss=false
	s.soul=1
	s.dx=0
	s.dy=0
	s.state=STATE_IDLE
	s.state_timer=0
	s.range=0
	s.val=0
	function s.FacePoint(s,tx,ty)
	 s.dir=atan(tx-s.x,ty-s.y)
	end
	function s.UpdateTimer(s)
		s.state_timer=math.max(s.state_timer-1,0)
	end
	function s.CurrentTile(s)
		return mget(s.x//8,s.y//8)
	end
	function s.CanAct(s)
	 return s.knockback<=0
	 and s.stun<=0 
		and s.health>0
	end
	function s.PlaceFree(s,x1,y1)
	 x1=x1 or s.x
		y1=y1 or s.y
		return not BoxSolid(x1-s.w//2,y1-s.h//2,
		s.w,s.h,s.climb)
	end
	function s.SeesPlayer(s)
		return s:SeesPoint(player.x,player.y)
	end
	function s.SeesPoint(s,x1,y1)
	 local d=dist1(s.x,s.y,x1,y1)
	 if d>160 then
			return false
		end
		local ray=CastRay(s.x,s.y,x1-s.x,y1-s.y)
		if ray==nil then return true end
		return dist1(s.x,s.y,ray.x,ray.y)>d
	end
	function s.Update(s)
	 if s.invuln>0 then s.invuln=s.invuln-1 end
		if s.knockback>0 then
		 s.knockback=s.knockback-1
			s:Move(s.knockbackdir,
			s.knockback*s.lightness)
		end
		if s.stun>0 then
		 s.stun=s.stun-1
		end
		if s.boss and s.health<=0 then
		 s:PreventSpawning()
		end
	end
	function s:Draw()
	end
	function s.Move(s,dir,mag)
	 if mag==0 then return end
		if mag<0 then 
		 dir=(dir+4)%8
			mag=-mag
		end
	 local fr=0
		mag,fr=math.modf(mag)
		local adj=0
		if fr~=0 and t%(1/fr)<1 then adj=1 end
		mag=mag+adj
		local moved=false
		s.dx=mag*cos[dir]
		if s:PlaceFree(s.x+s.dx,s.y) then
			s.x=s.x+s.dx
			moved=true
		end
		s.dy=mag*sin[dir]
		if s:PlaceFree(s.x,s.y+s.dy) then
			s.y=s.y+s.dy
			moved=true
		end
		return moved
	end
	
	function s.MoveAroundObstacles(s,amt)
	 local look=2
		local dd={}
		for i,d in ipairs({0,1,-1,2,-2}) do
		 dd=addAngles(s.dir,d)
			if s:PlaceFree(
				s.x+cos[dd]*look,s.y+sin[dd]*look)
			then
			 s.dir=dd
			 s:Move(dd,amt)
			 return
			end
		end
	end
	function s.HandleMobCollisions(s,mobs)
	 if s.health<=0 or not s.collide then return end
		for i,m in ipairs(mobs) do
		 if m~=nil and m~=s and m.health>0 and m.collide then
			 local l1=s.x-s.w//2
				local l2=m.x-m.w//2
				local u1=s.y-s.h//2
				local u2=m.y-m.h//2
				if l1<l2+m.w and
				   l1+s.w>l2 and
							u1<u2+m.h and
							u1+s.h>u2 then
					s:Move(atan(s.x-m.x,s.y-m.y),1)
				end
			end
		end
	end
	function s.Despawn(s)
		s.delete=true
		mset(s.spawnx,s.spawny,s.spawntile)
	end
	function s.PreventSpawning(s)
	 s.spawntile=mget(s.spawnx,s.spawny)
		SaveDespawn(s.spawnx,s.spawny)
	end
	return s
end

function Interact(x,y)
 for i=1,#mobs do
	 if mobs[i].OnInteract ~= nil 
				and dist1(x,y,mobs[i].x,mobs[i].y)<6 then
		 mobs[i]:OnInteract()
		 return true
		end
	end
	return false
end

global_hitpause=0

local function ProjectileDir(type,x,y,dir,sp)
 dir=(dir+64)%8
	return type(x,y,sp*cos[dir],sp*sin[dir])
end

local function Projectile(x,y,dx,dy)
	s={x=x,y=y,dx=dx,dy=dy,w=8,h=8,life=1000}
	s.dir=atan(dx,dy)
	s.sprite=288
	s.collide_walls=true
	s.can_block=true
	s.damage=10
	s.phantom=true
	function s.Update(s)
	 s.x=s.x+s.dx
		s.y=s.y+s.dy
		if s.life>0 then
		 s.life=math.max(0,s.life-1)
		end
		local tile=mget(s.x//8,s.y//8)
		if s.collide_walls and 
					((SOLID:contains(tile) and not WATER:contains(tile))
	    or CLIMB:contains(tile)) then
			if not s.phantom then
				s.life=0
			end
		else
		 s.phantom=false
		end
		--handle player collision
		if player.health<=0 or cutscene>0 
		or player.invuln>0 
		then return end
		local l1=s.x-s.w//2
		local l2=player.x-4
		local u1=s.y-s.h//2
		local u2=player.y-6
		if s.life~=0 and
		   l1<l2+8 and
				 l1+s.w>l2 and
					u1<u2+8 and
					u1+s.h>u2 then
			if s.can_block and player.block>0 
			   and cos[player.dir]*cos[s.dir]
										+sin[player.dir]*sin[s.dir]<0
			then
			 --on block
				global_hitpause=3
			 s.life=1
				sfx(8,r2(55,65),-1,2)
				player.stamina=player.stamina-s.damage//2
				if player.stamina<0 then
					player.stun=s.damage*5
				end
			else
				--on hit
			 s.life=1
				ShakeCamera(20)
				global_hitpause=8
				if player.block>0 then
					player.health=player.health-s.damage//2
					player.stamina=player.stamina-s.damage//4
				else
					player.health=player.health-s.damage
				end
				player.invuln=10
				if player.health<=0 then
				 global_hitpause=30
				end
				s:OnPlayerHit()
			end
		end
	end
	function s.OnPlayerHit(s)
	 sfx(5,r2(25,35),-1,2)
		HitEffect(
		(player.x+s.x)//2,(player.y+s.y)//2)
	end
	function s.Draw(s)
	 spr45c(s.sprite,s.x-4,s.y-4,
								0,1,0,s.dir)
	end
	table.insert(projectiles,s)
	return s
end

local function FireAtPoint(x,y,tx,ty,sp)
 local dx=tx-x
	local dy=ty-y
	local d=math.max(math.sqrt(dx*dx+dy*dy),1)
	dx=dx/d
	dy=dy/d
	return Projectile(x,y,dx*sp,dy*sp)
end

local function FireAtPlayer(x,y,sp)
	return FireAtPoint(x,y,player.x,player.y,sp)
end

function Effect(x,y)
 local	s={x=x,y=y,life=10}
	function s:Draw()
	end
	table.insert(effects,s)
	return s
end
function HitEffect(x,y)
 local hit=Effect(x,y)
	hit.life=11
	function hit.Draw(s)
	 sprc(291-(s.life)//6,s.x-4,s.y-4,0)
	end
	return hit
end
function CurseEffect(x,y)
 local curse=Effect(x,y)
	curse.life=r2(40,100)
	function curse.Draw(s)
	 pix(s.x-camera.x,s.y-camera.y,1)
		s.y=s.y-0.05
	end
	return curse
end

function Wither(x,y)
 local e=Effect(x,y)
	e.life=79
	function e.Draw(s)
	 sprc(377-s.life//20,s.x,s.y,0)
	end
	return e
end

function FogCloud(x,y)
 local z=rf()*0.2+1
 local f=Effect(x+camera.x*z,y)
	f.z=z
	f.life=300
	f.dx=rf()*0.3-0.1
	function f.Draw(s)
	 s.x=s.x+s.dx
		local cx=2*(((s.x-camera.x*s.z)
		-camera.x)//2)+camera.x
		local cy=y
		local w=8
		if s.life<80 then
		 w=s.life//10
		elseif s.life>220 then
		 w=30-s.life//10
		end
		local xo=24
  textri(cx,cy,cx+xo,cy,cx+xo,cy+w,
		104,120,128,120,128,120+w,false,0)
		textri(cx,cy,cx,cy+w,cx+xo,cy+w,
		104,120,104,120+w,128,120+w,false,0)
	end
	return f
end

mobs={}
projectiles={}
effects={}

player=Mob(37*8+4,113*8+4)

cutscene=0

camera.realx=player.x-120
camera.realy=player.y-68

player.climb=true
player.maxhealth=50

player.healthshards=0
player.staminashards=0

player.maxstamina=30
player.enemy=false

player.attackpower=10

player.range=10000
function player.Attacking(s)
	return s.attack>-s.cooldown
end

player.supUpdate=player.Update

hregen=0
sregen=0
deaths=0
money=0

function player.Update(s)
 s:supUpdate()
	if s.curse>0 and t%5==0 then
	 local c=CurseEffect(
			s.x+r2(-2,2),
			s.y+r2(-8,-4))
		if GRASS:contains(s:CurrentTile()) then
		 CutGrass(s.x//8,s.y//8)
			Wither(8*(s.x//8),8*(s.y//8))
		end
	end
	if not s:CanAct() then 
	 s.walktimer=0
		s.block=0
		s.attack=-s.cooldown
		if s.health<=0 then
		 fading=true
			if fade>200 then
			 deaths=deaths+1
			 RespawnPlayer()
				fading=false
				if deaths>1 then
				StartDialog({"You try my patience, vengeful one.",
				"But I will overlook thy incompetence for now.",
				"Bear my blessing until thy task is complete.",
				"Do not fail me again."},6)
				else
				StartDialog({"(A voice rings out.)",
				"Hail, vengeful one.",
				"I have brought thee back from beyond death.",
				"In return, I simply ask of thee...",
				"Rend my wrath upon those who oppose thee.",
				"Bear my blessing until thy task is complete.",
				"Do not fail me."},6)
				met_demon=true
				end
				s.curse=math.min(1500,250+50*deaths)
			end
		end
		return 
	end
	local dx=0
	local dy=0
	s.block=0
	
	if cutscene<=0 then
		if btn(0) then dy=dy-1 end
		if btn(1) then dy=dy+1 end
		if btn(2) then dx=dx-1 end
		if btn(3) then dx=dx+1 end
		if not s:Attacking() then
			s.attackid=0
			if btn(4) and not CLIMB:contains(s:CurrentTile())
			  then 
					s.block=1 
					if btnp(4) then
					 sfx(16,r2(40,45),-1,2)
					end
			end
		end
		
		if btnp(5) and s.attack<-5 and s.stamina>5 then 
		 if dx~=0 or dy~=0 then
		 	s.dir=atan(dx,dy)
			end
			if not Interact(s.x+6*cos[s.dir],
				s.y+6*sin[s.dir]) then
				s.stamina=s.stamina-10
				s.attack=20 
				s.attackid=1+(s.attackid%3)
			end
		end
	end
	
	if s.attack>-s.cooldown then
		s.attack=s.attack-1
		if s.attack==3 then
		 if s.attackid==3 then
				sfx(4,r2(15,25),-1,3,12)
			else
		 	sfx(3,r2(20,40),10,3,8)
			end
		end
		if s.attack>-5 and s.attack<10 then
		 if s.attack<3 and s.attack>-2 then
		 	s:Move(s.dir,1)
			else
		 	s:Move(s.dir,0.25)
			end
		end
	end
	
 if dx~=0 or dy~=0 then
		s.moving=true
		local mult=1
		if s:CurrentTile()==35 then mult=0.75 end
		if s.stamina<0 then mult=mult*0.5 end
		if CLIMB:contains(s:CurrentTile()) then
		 s.dir=6+(t//20)%2
			s:Move(atan(dx,dy),0.2*mult)
			s.moving=false
			if t%30==0 then
				sfx(7,r2(90,100),-1,3)
			end
	 elseif s.block>0 then
		 s.dir=atan(dx,dy)
		 s:Move(atan(dx,dy),0.25*mult)
		elseif s:Attacking() then
		 if s.attack>10 then
			 s.dir=atan(dx,dy)
				s.moving=false
			elseif s.attack<0 then
				s:Move(atan(dx,dy),0.25*mult)
			end
		else
		 s.dir=atan(dx,dy)
			s:Move(s.dir,0.5*mult)
		end
	else
		s.moving=false
		s.walktimer=0
	end
	if s.moving and s.attack<-10 then
		if s.walktimer%20==0 then
		 if GRASS:contains(s:CurrentTile()) then
			 sfx(7,r2(90,100),-1,3)
			else
				sfx(2,r2(40,50),5,3,4)
			end
		end
		s.walktimer=s.walktimer+1
	end
	if s.attack>0 then
	  --halt stamina recovery
	elseif s.block>0 then
	 s.stamina=s.stamina+0.02
	elseif CLIMB:contains(s:CurrentTile()) then
	 s.stamina=s.stamina-0.1
	else
	 s.stamina=s.stamina+0.2
	end
	if sregen>0 then
	 sregen=sregen-1
		s.stamina=s.stamina+0.05
	end
	if hregen>0 then
	 hregen=hregen-1
		s.health=math.min(s.health+0.02,s.maxhealth)
	end
	s.stamina=clamp(s.stamina,-20,s.maxstamina)
end

grass_cuts={}
function CutGrass(i,j)
 table.insert(grass_cuts,{i=i,j=j})
	mset(i,j,mget(i,j)-1)
end

function GrowGrass()
 for _,g in ipairs(grass_cuts) do
	 mset(g.i,g.j,mget(g.i,g.j)+1)
	end
	grass_cuts={}
end

function Drop(x,y)
 local s=Effect(x,y)
	s.life=r2(30,120)
	s.v=0
	function s.Draw(s)
 if s.life==1 then
  s:OnPickup()
	elseif s.life>1 then
	 sprc(s.sp,s.x-1,s.y-3,0)
		local sf=30/(s.life*s.life)
	 s.x=s.x+(player.x-s.x)*sf
		s.y=s.y+(player.y-s.y)*sf+s.v
	end
	end
	return s
end

function Heart(x,y)
 s=Drop(x,y)
	s.sp=262
	s.v=-0.2
	function s.OnPickup(s)
	 player.health=math.min(player.health+5,player.maxhealth)
		sfx(9,70,-1,2)
	end
	return s
end

function Coin(x,y,sp,val)
 s=Drop(x,y)
	s.sp=sp
	s.val=val
	function s.OnPickup(s)
	 money=money+s.val
		SavePlayerStatus()
		sfx(20,70,-1,3)
	end
	return s
end

function DropCoins(x,y,amt)
 while amt>40 do
	 Coin(x+r2(-3,3),y+r2(-3,3),279,25)
		amt=amt-25
	end
	while amt>7 do
	 Coin(x+r2(-3,3),y+r2(-3,3),278,5)
		amt=amt-5
	end
	for i=1,amt do
	 Coin(x+r2(-3,3),y+r2(-3,3),277,1)
	end
end

function PlayerAttack(x,y,w,h,dmg)
if player.curse>0 then 
dmg=(dmg*(5+player.curse//450))//4 end
for i=(x-w/2)//8,(x+w/2)//8 do
 for j=(y-h/2)//8,(y+h/2)//8 do
	local tile=mget(i,j)
	if GRASS:contains(tile) then
		CutGrass(i,j)
		sfx(7,r2(90,100),-1,2)
	end
	end
end
tile=mget(player.x//8,player.y//8)
if GRASS:contains(tile) then
 CutGrass(player.x//8,player.y//8)
	sfx(7,r2(90,100),-1,2)
end
for i,m in ipairs(mobs) do
	if m.enemy and m.health>0 
	and m.collide and m.invuln==0 then
	local l1=x
	local l2=m.x-m.w//2
	local u1=y
	local u2=m.y-m.h//2
	if l1<l2+m.w and
	   l1+w>l2 and
				u1<u2+m.h and
				u1+h>u2 then
		--register collision
		sfx(5,r2(40,50),-1,2)
		player.hitpause=5
		m.hitpause=5
		m.health=m.health-dmg
		m.invuln=10
		m.knockback=5
		m.knockbackdir=atan(m.x-player.x,m.y-player.y)
		m.stun=m.stunamt or 25
		ShakeCamera(5)
		HitEffect((m.x+x)//2,(m.y+y)//2-2)
		if m.health<=0 then
		 DropCoins(m.x,m.y,m.val)
		 if r1(10)==1 then
		 Heart(m.x,m.y)
			end
		end
		if m.soul>0 then
			player.curse=math.max(0,player.curse-dmg)
		end					
		end
	end
end
end

function player.Draw(s)
if not CLIMB:contains(s:CurrentTile()) then
	sprc(321,s.x-4,s.y-3,0)
end
if s.health<=0 then
  sprc(260,s.x-4,s.y-6,0)
	return
end
--jump
if s.attackid==3 
			and s.attack<5 and s.attack>0 then 
	s.y=s.y-1
end
local swordx=-cos[s.dir]-4
local swordy=-sin[s.dir]-7
local swordangle=1
local swordfront=sin[s.dir]<0
if not swordfront then swordangle=3 end
local facedir=s.dir
if s.attack>-s.cooldown then
 swordfront=false
 local angle=s.dir
	local dist=3
	local yoffset=-6
	if s.attack<=0 then dist=6 end
	if s.attackid==1 then
	 angle=angle+clamp(-s.attack,-3,1)
	elseif s.attackid==2 then
		angle=angle+clamp(s.attack,-1,3)
	elseif s.attackid==3 then
	 if s.attack>5 then 
			angle=angle+4
		elseif s.attack>0 then 
			angle=6 
			dist=6
			swordfront=true
		else
   if s.attack==0 then camera.shake=10 end
			dist=6
			yoffset=-4
		end
	end
	swordangle=(angle+8)%8
	swordx=-4+dist*cos[swordangle]
	swordy=yoffset+dist*sin[swordangle]
	swordfront=swordfront or sin[swordangle]>=0
	facedir=swordangle
	--attack
	if s.attackid<3 and 
				s.attack>=-1 and s.attack<=2 then
		PlayerAttack(s.x+swordx,s.y+swordy+2,8,8,
		s.attackpower)
	elseif s.attackid==3 and s.attack==0 then
	 PlayerAttack(s.x+swordx,s.y+swordy,12,12,
		(s.attackpower*5)//2)
	end
end
local shieldx=-cos[facedir]-4
local shieldy=-sin[facedir]-6
local shieldfront=sin[facedir]<0
if s.block>0 then
 shieldfront=sin[s.dir]>=0
	shieldx=2*cos[s.dir]-4
	shieldy=2*sin[s.dir]-6
	if shieldfront then shieldy=shieldy+1 end
end
if not swordfront then		
	spr45c(272,s.x+swordx,
	 				s.y+swordy,0,1,0,swordangle)
end
if not shieldfront then
 sprc(275,s.x+shieldx,s.y+shieldy,0)
end
local flip=0
if cos[facedir]<0 then flip=1 end
local img=256
if s.moving then
	img=256+s.walktimer%20//5
end
if s.curse>0 then
	img=img+8
end
sprc(img,s.x-4,s.y-6,0,1,flip)
if shieldfront then
 sprc(274,s.x+shieldx,s.y+shieldy,0)
end
if swordfront then		
	spr45c(272,s.x+swordx,s.y+swordy,0,1,0,swordangle)
end
--reset y
if s.attackid==3 
	and s.attack<5 and s.attack>0 then 
	s.y=s.y+1
end
local tile=s:CurrentTile()
if GRASS:contains(tile) then
	flip=0
	if s.moving then flip=t%10//5 end
	local sp=320
	if tile==6 then
	 sp=322
	elseif tile==11 then
	 sp=323
	elseif tile==54 then
	 sp=324
	end
	sprc(sp,s.x-4,s.y-5,0,1,flip)
end
if (s.stun>0) then
 sprc(325,s.x-4,s.y-12,0,1,0,(t//5)%4)
end
end

table.insert(mobs,player)

local function WhiteEmber(x,y)
 local s=Effect(x,y)
	s.life=r2(40,80)
	s.ax=rf()*0.03
	s.ay=rf()*0.03
	s.vx=-0.3
	s.vy=-0.3
	function s.Draw(s)
	 if s.life%10==0 then
	 	s.ax=(rf()-0.5)*0.03
			s.ay=(rf()-0.8)*0.03
		end
		s.vx=s.vx+s.ax
		s.vy=s.vy+s.ay
		s.x=s.x+s.vx
		s.y=s.y+s.vy
		pix(s.x-camera.x,s.y-camera.y,15)
	end
end

local function Shine(x,y)
 local s=Effect(x,y)
	s.life=11
	function s.Draw(s)
	 sprc(301-s.life//3,x-4,y-4,0)
	end
end

function Shop(x,y)
 local s=Mob(x,y)
	s.enemy=false
	s.sp=171
	s.price=100
	s.mem=-1
	function s.OnInteract(s)
	 if money<s.price then
		 StartDialog({"You don't have enough coin."})
		else
		 money=money-s.price
			s:Buy()
			SavePlayerStatus()
			if s.mem>0 then
				s.price=s.price+80
				pmem(s.mem,s.price)
			end
		end
	end
	function s.Draw(s)
	 if s.mem>0 then s.price=pmem(s.mem) end
	 sprc(s.sp,x-4,y-4,0)
	 if t%100==0 then
		 Shine(s.x-r1(3),s.y-r1(3))
		end
		local w=print(s.price,0,-20,15,false,1,true)
		print(s.price,x-camera.x-w//2,y+5-camera.y,15,
		false,1,true)
	end
	return s
end

function HealthShop(x,y)
 s=Shop(x,y)
	s.sp=171
	s.mem=PMEM_HBUY
	function s.Buy(s)
	 player.maxhealth=player.maxhealth+5
		player.health=player.health+5
		StartDialog({"You purchase a health shard.",
		"Health increased."})
	end
	return s
end

function StaminaShop(x,y)
 s=Shop(x,y)
	s.sp=173
	s.mem=PMEM_SBUY
	function s.Buy(s)
		player.maxstamina=player.maxstamina+5
		StartDialog({"You purchase a stamina shard.",
		"Stamina increased."})
	end
	return s
end

function HRegenShop(x,y)
 s=Shop(x,y)
	s.sp=235
	s.price=90
	function s.Buy(s)
	 hregen=60*240
		StartDialog({"You purchase a health potion.",
		"Your health begins to regenerate!"})
	end
	return s
end

function SRegenShop(x,y)
 s=Shop(x,y)
	s.sp=236
	s.price=100
	function s.Buy(s)
	 sregen=60*180
		StartDialog({"You purchase a stamina potion.",
		"Stamina recovery boosted!"})
	end
	return s
end

local function Powerup(x,y)
 local s=Mob(x,y)
	s.enemy=false
	s.w=2
	s.h=2
	s.pickedup=false
	s.sprite=171
	s.respawn=false
	s.shine=true
	function s.Update(s)
	 if s.pickedup then return end
	 if s.shine and t%100==0 then
		 Shine(s.x-r1(3),s.y-r1(3))
		end
		if dist1(s.x,s.y,player.x,player.y)<8 then
			s.pickedup=true
			s:OnPickup()
			s.health=0
			if not s.respawn then
			 SavePlayerStatus()
				s:PreventSpawning()
			end
		end
	end
	function s:OnPickup()
	end
	function s.Draw(s)
	 if not s.pickedup then
	 	sprc(s.sprite,x-4,y-4,0)
		end
	end
	return s
end

keys=set({})

local function Key(keyid)
 function fn(x,y)
 	local s=Powerup(x,y)
		s.sprite=keyid
		function s:OnPickup()
		 music(3,-1,-1,false)
			keys:add(keyid)
			StartDialog({"You found a chromatic keystone!",
			"Use it to open gates with a matching crest."})
			SaveKey(keyid)
		end
		return s
	end
	return fn
end

local function Gate(keyid)
 function fn(x,y)
	 local s=Mob(x,y)
		s.enemy=false
		s.anim=0
		s.open=false
		s.collide=false
		s.keyspr=keyid
		function s.Update(s)
		 local tileid=204
			if s.anim<8 then 
			 if s.open then
				 cutscene=2
				 s.anim=s.anim+0.05
					ShakeCamera(2)
					sfx(63,10,2,3,r2(4,6))
				end
			else
			 tileid=203 
				if s.spawntile>184 then
					s.spawntile=s.spawntile-3
				end
			end
			for i=-1,1 do
		 	mset(s.spawnx+i,s.spawny,tileid)
			end
			if keys:contains(s.keyspr)
				and dist1(s.x,s.y,player.x,player.y)<9 then
			 s.open=true
			end
		end
		function s.Draw(s)
		 sprc(344,s.x-12-s.anim,s.y-14,0,1,0,0,2,2)
			sprc(346,s.x+s.anim,s.y-14,0,1,0,0,2,2)
			sprc(s.keyspr,s.x-4-s.anim,s.y-10,0)
		end
		return s
	end
	return fn
end

local function OpenGate(keyid)
 local gatefn=Gate(keyid)
 function fn(x,y)
		local gate=gatefn(x,y)
		gate.anim=8
		gate.open=true
		return gate
	end
	return fn
end

local function HealthFlower(x,y)
 local s=Powerup(x,y)
	s.sprite=155
	s.respawn=true
	function s:OnPickup()
	 Heart(s.x-2,s.y)
		Heart(s.x+2,s.y)
		Heart(s.x,s.y-2)
		Heart(s.x,s.y+2)
	end
	return s
end

local function HealthShard(x,y)
 local s=Powerup(x,y)
	s.sprite=171
	function s:OnPickup()
		player.maxhealth=player.maxhealth+5
		player.health=player.health+5
		StartDialog({"You found a health shard.",
		"Health increased."})
	end
	return s
end

local function HealthGem(x,y)
 local s=Powerup(x,y)
	s.sprite=172
	function s:OnPickup()
		player.maxhealth=player.maxhealth+15
		player.health=player.maxhealth
		StartDialog({"You found a health gem.","Health increased!"})
	end
	return s
end

local function StaminaShard(x,y)
 local s=Powerup(x,y)
	s.sprite=173
	function s:OnPickup()
		player.maxstamina=player.maxstamina+5
		StartDialog({"You found a stamina shard.",
		"Stamina increased."})
	end
	return s
end

local function StaminaGem(x,y)
 local s=Powerup(x,y)
	s.sprite=174
	function s:OnPickup()
		player.maxstamina=player.maxstamina+10
		StartDialog({"You found a stamina gem.",
		"Stamina increased!"})
	end
	return s
end

local function AttackGem(x,y)
 local s=Powerup(x,y)
	s.sprite=175
	function s:OnPickup()
		player.attackpower=player.attackpower+5
		StartDialog({"You found a power gem!",
		"Attack power increased!"})
	end
	return s
end

local function Checkpoint(x,y)
 local s=Mob(x,y)
	s.enemy=false
	s.w=8
	s.h=8
	s.activated=false
	function s:OnInteract()
	 StartDialog({"The stone glows with a strange inner light."})
	end
	function s.Update(s)
	 if boss==nil 
		and dist1(s.x,s.y,player.x,player.y)<20 then
			player.spawnx=s.spawnx
			player.spawny=s.spawny+1
			if not s.activated or
			player.health<player.maxhealth then
			 sfx(9,60,-1,2,15,0)
			 player.health=player.maxhealth
				for i=#mobs,1,-1 do
				 local m=mobs[i]
					if m~=player and m~=s then
					 m:Despawn()
						table.remove(mobs,i)
					end
				end
				GrowGrass()
				s.activated=true
				SpawnMobs()
				SavePlayerStatus()
				fade=-255
			end
		else
		 s.activated=
			 (player.spawnx==s.spawnx
				 and player.spawny==s.spawny+1)
		end
		if s.activated and t%10==0 then
		 WhiteEmber(x+r2(-2,2),y-r2(4,6))
		end
	end
	function s.Draw(s)
	 sprc(342,s.x-4,s.y-12,0,1,0,0,2,2)
		if s.activated then
			sprc(326,s.x-4,s.y-9,0)
		end
	end
	return s
end

local function Breakable(sp)
 function fn(x,y)
		local s=Mob(x+r2(-1,1),y+r2(-1,1))
		s.health=1
		s.w=6
		s.h=6
		s.sprite=sp
		s.anim=0
		s.soul=0
		if r1(5)==1 then
		 s.val=5
			if r1(10)==1 then
			 s.val=15
			end
		end
		function s.Draw(s)
		 if s.health<0 then
			 s.anim=s.anim+1
			end
		 if s.anim<60 and (s.anim//3)%2==0 then
			 sprc(s.sprite,s.x-4,s.y-4,0)
			end
		end
		return s
	end
	return fn
end

local function Imp(x,y)
 local s=Mob(x,y)
	s.health=24
	s.supUpdate=s.Update
	s.targetx=s.x
	s.targety=s.y
	s.stunamt=30
	s.spd=0.5
	if r1(2)==1 then
		s.val=5
	end
	s.dmg=7
	s.sp=336
	function s.Update(s)
	 s:supUpdate()
		if s:CanAct() then
		 s.state_timer=math.max(s.state_timer-1,0)
		 if t%30==0 then
			 if s:SeesPlayer() then 
				 if s.state==STATE_IDLE then
					 s.state=STATE_WALK
						s.state_timer=r2(30,60)
					end
					s.targetx=player.x
					s.targety=player.y
				elseif s.state==STATE_WALK 
					and r2(1,100)<10 then
					s.state=STATE_IDLE
				end
			end
			if s.state==STATE_WALK then
			 if t%20==0 then
					s:FacePoint(s.targetx,s.targety)
				end
				local dist=dist1(s.x,s.y,
																player.x,player.y)
			 if dist>5 then
					s:MoveAroundObstacles(s.spd)
				end
			 if dist<20 and s.state_timer<=0 then
				 if s:SeesPlayer() then
					 s.targetx=player.x
						s.targety=player.y
					end
				 s:FacePoint(s.targetx+player.dx*10,
							s.targety+player.dy*10)
				 s.state=STATE_ATTACK
					s.state_timer=20
				end
			elseif s.state==STATE_ATTACK then
			 if s.state_timer==10 then
				 sfx(3,r2(40,50),-1,2)
				end
			 if s.state_timer<10 then
				 s:Move(s.dir,1)
				end
			 if s.state_timer<=0 then
				 s.state=STATE_WALK
					s.state_timer=r2(60,120)
					s.stun=20
					local attack=ProjectileDir(
						Projectile,s.x+2*cos[s.dir],
						s.y+2*sin[s.dir],
						s.dir,1)
					attack.damage=s.dmg
					attack.life=5
				end
			end
		elseif s.state==STATE_ATTACK then
		 s.state=STATE_WALK
		end
	end
	function s.Draw(s)
	 sprc(321,s.x-4,s.y-3,0)
	 if s.health>0 then
		 local flip=0
			if cos[s.dir]<0 then flip=1 end
			if s.state==STATE_WALK then
				sprc(s.sp+(t//20)%2,s.x-4,s.y-6,0,1,flip)
			elseif s.state==STATE_ATTACK then
			 sprc(s.sp+2,s.x-4,s.y-6,0,1,flip)
			else
			 sprc(s.sp,s.x-4,s.y-6,0)
			end
		else
		 sprc(s.sp+3,s.x-4,s.y-6,0)
		end
	end
	return s
end

function DireImp(x,y)
 local s=Imp(x,y)
	s.dire=true
	s.health=60
	s.val=20
	s.dmg=12
	s.sp=384
	s.spd=0.75
 return s
end

function Mino(x,y)
 local s=Mob(x,y)
	s.health=40
	s.supUpdate=s.Update
	s.targetx=s.x
	s.targety=s.y
	s.stunamt=30
	s.dmg=5
	s.sp=352
	s.asp=292
	if r1(3)==1 then
	 s.val=10
	end
	function s.Update(s)
	 s:supUpdate()
		if s:CanAct() then
		 s:UpdateTimer()
			local dist=dist1(s.x,s.y,
								player.x,player.y)
		 if t%30==0 then
			 if s:SeesPlayer() then 
				 if s.state==STATE_IDLE then
					 s.state=STATE_WALK
						s.state_timer=r2(30,60)
					end
					s.targetx=player.x
					s.targety=player.y
				elseif s.state==STATE_WALK 
					and r2(1,100)<10 then
					s.state=STATE_IDLE
				end
			end
			if s.state==STATE_WALK then
			 if t%20==0 then
					s:FacePoint(s.targetx,s.targety)
					if dist<50 then s.dir=addAngles(s.dir,4) end
				end
				if dist<50 then
				 s:MoveAroundObstacles(0.5)
				elseif dist>80 then
				 s:MoveAroundObstacles(0.25)
				end
			 if s.state_timer<=0 then
				 if s:SeesPlayer() then
					 s.targetx=player.x
						s.targety=player.y
					end
				 s.state=STATE_ATTACK
					s.state_timer=45
				end
			elseif s.state==STATE_ATTACK then
		 	s:FacePoint(player.x,player.y)
			 if s.state_timer<=0 then
				 s.state=STATE_WALK
					s.state_timer=r2(30,60)
					if dist<120 then
					 s.stun=40
						local attack=FireAtPlayer(s.x,s.y-5,1)
						attack.sprite=s.asp
						attack.damage=s.dmg
						attack.life=-1
					end
				end
			end
		elseif s.state==STATE_ATTACK then
		 s.state=STATE_WALK
		end
	end
	function s.Draw(s)
	 sprc(321,s.x-4,s.y-3,0)
	 if s.health>0 then
		 local flip=0
			if cos[s.dir]<0 then flip=1 end
			if s.state==STATE_WALK then
				sprc(s.sp+(t//20)%2,s.x-4,s.y-6,0,1,flip)
			elseif s.state==STATE_ATTACK then
			 sprc(s.sp+2,s.x-4,s.y-6,0,1,flip)
				spr45c(s.asp,s.x-4,s.y-12,0,1,0,s.dir)
			else
			 sprc(s.sp,s.x-4,s.y-6,0)
			end
		else
		 sprc(s.sp+3,s.x-4,s.y-6,0)
		end
	end
	return s
end

function DireMino(x,y)
 local s=Mino(x,y)
	s.sp=400
	s.asp=308
	s.dmg=9
	s.health=70
	s.val=30
	return s
end

local function Blast(x,y)
 local s=Projectile(x,y,0,0)
	s.life=17
	s.w=8
	s.h=8
	s.can_block=false
	function s.Draw(s)
	 sprc(296-s.life//6,x-4,y-12,0,1,0,0,1,2)
	end
	return s
end

local function LineBlast(x1,y1,dx,dy,dmg,freq)
 dmg=dmg or 6
	freq=freq or 8
 local s=Effect(x1,y1)
	s.life=80
	function s.Draw(s)
 	local d=clamp(1-s.life/50,0,1)
		local d2=clamp(4-s.life/20,0,1)
	 if (s.life//2)%2==1 then
	 line(x1+dx*d-camera.x,y1+dy*d-camera.y,
		x1+dx*d2-camera.x,y1+dy*d2-camera.y,15)
		end
	 if s.life<50 and s.life%freq==1 then
		 local b=Blast(x1+dx*d,y1+dy*d)
			b.damage=dmg
			sfx(10,r2(20,30),32,3,4)
		end
	end
	return s
end

local function LineBlast2(x1,y1,dx,dy,dmg,freq)
 dmg=dmg or 6
	len=math.sqrt(dx*dx+dy*dy)//1
 local s=Effect(x1,y1)
	s.life=55
	function s.Draw(s)
	 if (s.life//2)%2==1 then
	 line(x1-camera.x,y1-camera.y,
		x1+dx-camera.x,y1+dy-camera.y,6)
		end
	 if s.life==1 then
		 sfx(10,r2(10,15),32,3,10)
		 for i=0,len,10 do
			 local d=i/len
			 local b=Blast(x1+dx*d,y1+dy*d)
				b.damage=dmg
			end
		end
	end
	return s
end

local function Sentinel(x,y)
 local s=Mob(x,y)
	s.health=80
	s.supUpdate=s.Update
	s.tx1=s.x
	s.tx2=s.x
	s.ty1=s.y
	s.ty2=s.y
	s.attackid=0
	s.dire=false
	s.val=15
	function s.Update(s)
	 s:supUpdate()
	 local dist=dist1(s.x,s.y,player.x,player.y)
		if s:CanAct() then
		 s:UpdateTimer()
			if s.state==STATE_IDLE and dist<60 then
			 s.state=STATE_WALK
				s.dir=r2(0,7)
				s.state_timer=60
			end
		 if dist>120 then
			 s.state=STATE_IDLE
			end
			if s.state==STATE_WALK then
			 s:MoveAroundObstacles(0.25)
				if s.state_timer==0 then
				 s.state=STATE_ATTACK
					s.state_timer=50
					sfx(9,65,32,2)
					local dir=rf()*2*math.pi
					local cc=math.cos(dir)*50
					local ss=math.sin(dir)*50
					s.tx1=player.x+cc
					s.ty1=player.y+ss
					s.tx2=-2*cc
					s.ty2=-2*ss
					if s.dire then
					LineBlast2(s.tx1,s.ty1,s.tx2,s.ty2)
					else
					LineBlast(s.tx1,s.ty1,s.tx2,s.ty2)
					end
				end
			elseif s.state==STATE_ATTACK then
			 if s.state_timer==0 then
				 s.state=STATE_WALK
				 if s.dire and s.attackid==0 then
					 s.state_timer=1
						s.attackid=1
					else
					 s.state_timer=r2(80,120)
					 s.dir=r2(0,7)
						s.attackid=0
					end
				end
			end
		end
	end
	function s.Draw(s)
	 local sp=368
		if s.dire then
		 sp=416
		end
	 sprc(321,s.x-4,s.y-3,0)
	 if s.health>0 then
		 local flip=0
			if cos[s.dir]<0 then flip=1 end
			if s.state==STATE_WALK then
				sprc(sp+(t//20)%2,s.x-4,s.y-6,0,1,flip)
			elseif s.state==STATE_ATTACK then
			 sprc(sp+2,s.x-4,s.y-6,0,1,flip)
				if s.state_timer>40 then
				 local d=5-s.state_timer/10
					line(s.x-camera.x,s.y-camera.y,
					s.tx1+s.tx2*d-camera.x,
					s.ty1+s.ty2*d-camera.y,6)
				end
			else
			 sprc(sp,s.x-4,s.y-6,0,1,flip)
			end
		else
		 sprc(sp+3,s.x-4,s.y-6,0)
		end
	end
	return s
end

local function DireSentinel(x,y)
 local s=Sentinel(x,y)
	s.dire=true
	s.health=140
	s.val=45
	return s
end

local function Golem(x,y)
 local s=Mob(x,y)
	s.health=400
	s.maxhealth=400
	s.supUpdate=s.Update
	s.targetx=s.x
	s.targety=s.y
	s.stunamt=5
	s.lightness=0.1
	s.attackid=0
	s.w=7
	s.h=7
	s.name="Mithril Golem"
	s.boss=false
	s.val=100
	function s.Update(s)
	 s:supUpdate()
		if s:CanAct() then
		 s:UpdateTimer()
			local dist=dist1(s.x,s.y,
								player.x,player.y)
			if s.state~=STATE_IDLE and not s.boss and
			 dist>80 and t%100==0 and not s:SeesPlayer()
				 then s.state=STATE_IDLE
			end
		 if s.state==STATE_IDLE and dist<50 then
			 s.state=STATE_ATTACK
				s.state_timer=180
				if s.boss then
				 global_hitpause=120
					LockCamera(150*8+4,83*8+4)
					LockRoom(150,80,180,100)
					boss=s
					music(1)
				end
			end
			if s.state==STATE_ATTACK then
				if s.state_timer<=0 then
				 s.dir=r2(0,7)
				 s.state=STATE_WALK
					s.state_timer=60
				end
    if s.attackid==0 then
				 if s.state_timer==110 then
					 sfx(9,65,32,2)
					 s.targetx=player.x+r2(-dist//2,dist//2)
						s.targety=player.y+r2(-dist//2,dist//2)
				 	s:FacePoint(s.targetx,s.targety)
					elseif s.state_timer<80 then
						if s.state_timer%6==1 then
						 local dx=s.targetx-s.x
							local dy=s.targety-s.y
							local d=math.max(math.sqrt(dx*dx+dy*dy),1)
							dx=dx/d
							dy=dy/d
							local adist=90-s.state_timer
							local b=Blast(
								s.x+dx*adist+r2(-4,4),
								s.y+dy*adist+r2(-4,4))
							b.damage=7
							sfx(10,r2(20,30),32,3,4)
						end
					end
				elseif s.attackid==1 then
				 if s.state_timer==179 then
					 sfx(9,75,32,3)
					end
				 if s.state_timer<90 then
					 if s.state_timer%15==1 then
						 local b=FireAtPlayer(s.x,s.y-10,1.5)
							b.damage=3
							sfx(10,r2(40,50),32,3,4)
						end
					end
				elseif s.attackid==2 then
				 --walk towards target
					if s.state_timer%40==21 then
					 s.dir=atan(player.x-s.x,player.y-s.y)
					end
					s:MoveAroundObstacles(0.25)
					if dist<20 then
					 s.attackid=3
						s.state_timer=120
					end
				elseif s.attackid==3 then
				 if s.state_timer%15==1 
								and s.state_timer<40 then
						local adist=20-s.state_timer//3
						for i=0,7 do
							local b=Blast(s.x+adist*cos[i],
								s.y+adist*sin[i])
							b.damage=3
						end
						sfx(10,r2(10,15),32,3,4)
					end
				end
			elseif s.state==STATE_WALK then
			 s:MoveAroundObstacles(0.25)
				if s.state_timer<=0 then
				 s.state=STATE_ATTACK
					s.state_timer=180
					s.attackid=r2(0,2)
				end
			end
		elseif s.health<=0 
			and s.state~=STATE_DYING then
		 s.state=STATE_DYING
			s.state_timer=90
		end
		if (s.health<=0 or player.health<=0)
		 and boss==s then
			UnlockCamera()
			UnlockRoom(150,80,180,100)
			boss=nil
			if s.health<=0 then
				music(2,-1,-1,false)
				cutscene=64*9
			else
			 music(-1)
			end
		end
	end
	function s.Draw(s)
	 if s.health>0 then
		 --draw shadow
		 sprc(332,s.x-8,s.y-2,0,1,0,0,2)
		 local flip=0
			if cos[s.dir]<0 then flip=1 end
			local sp=480
			if s.attackid==2 or s.state==STATE_WALK then
			 sp=480+2*((s.state_timer//20)%2)
			elseif s.attackid==3 
					and s.state_timer>40 then
			 sp=484
			end
			sprc(sp,s.x-8,s.y-12,0,1,flip,0,2,2)
			if s.state~=STATE_ATTACK then return end
			if s.attackid==0 
					and s.state_timer>95 
					and s.state_timer<110 then
				local dx=s.targetx-s.x
				local dy=s.targety-s.y
				local d=math.max(math.sqrt(dx*dx+dy*dy),1)
				dx=dx/d
				dy=dy/d
				local adist=(120-s.state_timer)*4
				line(s.x-camera.x,s.y-camera.y-10,
				s.x+dx*adist-camera.x,s.y+dy*adist-camera.y,6)
			elseif s.attackid==1 then
			 if s.state_timer>140 or
							(s.state_timer//3)%2==0 then
			 	line(s.x-camera.x,s.y-camera.y-10,
					player.x-camera.x,player.y-camera.y,6)
				end
			end
		else
		 if s.state_timer>=0 then
			 sprc(480,s.x-8+(t//5)%2,s.y-12,0,1,flip,0,2,2)
				if t%9==0 then
				 HitEffect(s.x+r2(-8,8),
					s.y+r2(-12,4))
				end
				s.state_timer=s.state_timer-1
			end
		end
	end
	return s
end

local function GolemBoss(x,y)
 s=Golem(x,y)
	s.boss=true
	return s
end

local function Leaf(x,y)
 s=Effect(x,y)
	s.dx=(rf()-0.5)*0.2
	s.dy=(rf()-0.8)*0.2
	function s.Draw(s)
	 pix(s.x-camera.x,s.y-camera.y,5)
		s.x=s.x+s.dx
		s.y=s.y+s.dy
	end
end

local function Crosshair(x,y)
 s=Effect(x,y)
	function s.Draw(s)
	 if (s.life//2)%2==1 then
	 	sprc(314,s.x-8,s.y-12,0,1,0,0,2,2)
		end
	end
	return s
end

local function PlayerCrosshair()
 s=Effect(0,0)
	function s.Draw(s)
	 if (s.life//2)%2==1 then
	 	sprc(314,player.x-8,player.y-12,0,1,0,0,2,2)
		end
	end
	return s
end

local function RisingArrow(x,y)
 s=Effect(x,y)
	s.life=60
	function s.Draw(s)
	 sprc(304,s.x-4,s.y-2*(64-s.life),0,1,0,3)
	end
	return s
end

local function FallingArrow(x,y)
 s=Effect(x,y)
	s.life=70
	function s.Draw(s)
	 if ((s.life//2)%2==1 and s.life<20)
		or (s.life>=20 and (s.life//3)%3==1) then
	 	sprc(314,s.x-8,s.y-12,0,1,0,0,2,2)
		end
	 sprc(304,s.x-4,s.y-2*s.life,0,1,0,1)
		if s.life==1 then
		 local b=Blast(s.x,s.y)
			sfx(10,r2(20,30),32,3,4)
			b.damage=10
		end
	end
	return s
end

local function ArrowBarrage()
 s=Effect(0,0)
	s.life=240
	function s.Draw(s)
	 if s.life%12==1 then
		 FallingArrow(player.x+r2(-30,30),
			player.y+r2(-30,30))
		end
		if s.life%80==40 then
		 FallingArrow(player.x,
			player.y)
		end
	end
end

function ArcherBoss(x,y)
 local s=Mob(x,y)
	s.health=250+player.attackpower*15
	s.maxhealth=s.health
	s.supUpdate=s.Update
	s.targetx=s.x
	s.targety=s.y
	s.stunamt=5
	s.lightness=0.5
	s.attackid=0
	s.w=4
	s.h=4
	s.name="Master Huntress"
	s.boss=true
	s.val=200
	function s.Update(s)
 s:supUpdate()
 if s:CanAct() then
 s:UpdateTimer()
	local st=s.state_timer
	local dist=dist1(s.x,s.y,
		player.x,player.y)
 if s.state==STATE_IDLE and dist<50 then
	 StartDialog({"Prove your worth!"},11)
	 s.state=STATE_WALK
		s.state_timer=90
		LockRoom(121,30,147,47)
		boss=s
		music(1)
	end
	if s.state==STATE_WALK then
	 if st>30 then
	 	s:MoveAroundObstacles(1)
		else
		 s:MoveAroundObstacles(0.25)
		end
		if st==60 then s.dir=r2(0,7) end
		if st<=0 then
		 s.state=STATE_ATTACK
			s.state_timer=180
			s.attackid=r2(0,1)
		end
	elseif s.state==STATE_ATTACK then
	 if s.attackid==0 then
		 s:FacePoint(player.x,player.y)
		 if st==160 then
			 sfx(14,"G-4",-1,2)
				local c=PlayerCrosshair()
				c.life=90
			end
		 if st<120 and st>60 and st%20==10 then
			 local p=FireAtPoint(s.x,s.y-3,
				player.x+player.dx*10,player.y+player.dy*10,1.5)
				p.sprite=304
				p.damage=7
				sfx(21,r2(30,34),-1,3)
			end
		elseif s.attackid==1 then
		 if st<150 and st>60 and st%10==1 then
			 RisingArrow(s.x,s.y)
				sfx(21,r2(40,45),-1,3)
			end
			if st==60 then
			 ArrowBarrage()
			end
		end
		if st<=0 then
		 s.dir=r2(0,7)
		 s.state=STATE_WALK
			s.state_timer=90
		end
	end
elseif s.health<=0 
	and s.state~=STATE_DYING then
 s.state=STATE_DYING
	s.state_timer=90
end
if (s.health<=0 or player.health<=0)
 and boss==s then
	UnlockRoom(121,30,147,47)
	boss=nil
	if s.health<=0 then
		music(2,-1,-1,false)
		cutscene=64*9
	else
	 music(-1)
	end
	end
	end
	function s.Draw(s)
		if s.state==STATE_WALK and
		GRASS:contains(s:CurrentTile()) then
		 if t%15==0 then
			 for i=0,3 do
				 Leaf(s.x+r2(-3,3),
					s.y+r2(-3,3))
				end
			end
	 	return
		end
		local st=s.state_timer
		sprc(321,s.x-4,s.y-3,0)
	 if s.health>0 then
		 local flip=0
			if cos[s.dir]<0 then flip=1 end
			if s.state==STATE_WALK then
				sprc(464+(t//7)%2,s.x-4,s.y-6,0,1,flip)
			elseif s.state==STATE_ATTACK then
			 if s.attackid==0 then
				 sprc(464,s.x-4,s.y-6,0,1,flip)
				elseif s.attackid==1 then
				 sprc(466,s.x-4,s.y-6,0)
				end
			else
			 sprc(464,s.x-4,s.y-6,0)
			end
		else
		 sprc(467,s.x-4,s.y-6,0)
		end
	end
	return s
end

function LerpProj(x,y,x2,y2)
 local s=Effect(x,y)
	s.life=55
	function s.Draw(s)
	 if t%2==0 then
	 	d=1-s.life/40
			sprc(332,x+(x2-x)*d-8,y+(y2-y)*d-4,0,1,0,0,2,1)
	 	sprc(302,x+(x2-x)*d-8,y+(y2-y)*d-s.life-16,
			0,1,0,0,2,2)
		end
	end
	return s
end

function ArcaneBoss(x,y)
 LockRoom(50,10,70,20)
 local s=Mob(45*8,14*8)
	s.maxhealth=300+player.attackpower*10
	s.health=s.maxhealth
	s.range=2000
	s.supUpdate=s.Update
	s.stunamt=5
	s.lightness=0.2
	s.attackid=0
	s.w=6
	s.h=6
	s.name="Arcane Grenadier"
	s.boss=true
	s.targetx=0
	s.targety=0
	s.val=250
	function s.Update(s)
 s:supUpdate()
	s:UpdateTimer()
	if s:CanAct() then
	local dist=dist1(0,0,player.x,player.y)
	if player.y<160 and peek(0x13ffc)==4 
	and peek(0x13ffe)==0 then
	 music(1)
	end
	if s.state~=STATE_IDLE and dist>550 then 
	 s.state=STATE_IDLE 
		boss=nil
		music(-1)
	elseif s.state==STATE_IDLE and dist<400 then
	 s.state=STATE_WALK
		s.state_timer=20
		boss=s
		music(4)
	elseif s.state==STATE_ATTACK then
	 if s.state_timer<=0 then
		 s.state=STATE_WALK
			s.dir=r2(0,7)
			s.state_timer=80
		end
	 if s.attackid==0 then
		 if s.state_timer<60 and 
			s.state_timer%15==1 then
			 local p
			 local dir=math.atan(s.targety-s.y+6,
				s.targetx-s.x)
				for i=-1,1 do
					p=Projectile(s.x,s.y-6,math.cos(dir+i/2),
					math.sin(dir+i/2))
					p.collide_walls=false
					p.damage=5
					p.sprite=308
					p.w=6
					p.h=6
				end
				sfx(10,r2(50,60),-1,3,8)
			end
		elseif s.attackid==1 then
		 if s.state_timer==75 or 
			(s.state_timer==20 and s.health<200)
			then
			 sfx(14,70,-1,3)
				local fn=LineBlast
				if r1(2)==1 then
				 fn=LineBlast2
					LerpProj(s.x,s.y,player.x,player.y)
				end
			 if r1(2)==1 then
				 fn(player.x-80,player.y,160,0,7,5)
					fn(player.x,player.y-80,0,160,7,5)
				else
				 fn(player.x-60,player.y-60,120,120,7,5)
					fn(player.x+60,player.y-60,-120,120,7,5)
				end
			end
		end
	elseif s.state==STATE_WALK then
	 s:MoveAroundObstacles(0.25)
		if s.state_timer<=0 then
		 s.state=STATE_ATTACK
			s.attackid=r2(0,1)
			s.targetx=player.x
			s.targety=player.y
			s.state_timer=120
		end
	end
	end
	if player.health<=0 and boss==s then
	 boss=nil
		music(-1)
	end
	if s.health<=0 then
	 if s.state~=STATE_DYING then
		 s.state=STATE_DYING
			s.state_timer=90
			UnlockRoom(50,10,70,20)
			music(2,-1,-1,false)
			cutscene=64*9
			boss=nil
		end
	end
	end
	function s.Draw(s)
 	--draw shadow
		if s.health>0 then
		 sprc(332,s.x-8,s.y-2,0,1,0,0,2)
		 local flip=0
			if cos[s.dir]<0 then flip=1 end
			local sp=486
			if s.state==STATE_ATTACK then
			 sp=490
				if s.attackid==0 and s.state_timer>70 
				and (t//2)%2==1 then
				 local dir=math.atan(s.targety-s.y+6,
						s.targetx-s.x)
					for i=-1,1 do
						line(s.x-camera.x,s.y-6-camera.y,
						s.x+100*math.cos(dir+i/2)-camera.x,
						s.y+100*math.sin(dir+i/2)-camera.y,6)
					end
				end
			elseif s.state==STATE_WALK then
			 sp=486+2*((t//20)%2)
			end
			sprc(sp,s.x-8,s.y-12,0,1,flip,0,2,2)
		else
		 if s.state_timer>0 then
			 sprc(486,s.x-8+(t//5)%2,s.y-12,0,1,flip,0,2,2)
				if t%9==0 then
				 HitEffect(s.x+r2(-8,8),
					s.y+r2(-12,4))
				end
			end
		end
	end
	return s
end

function Siegfried(x,y)
 local s=Mob(x,y)
	s.health=300+player.attackpower*30
	s.maxhealth=s.health
	s.supUpdate=s.Update
	s.targetx=s.x
	s.targety=s.y
	s.stunamt=5
	s.lightness=0.2
	s.attackid=0
	s.w=4
	s.h=4
	s.name="Siegfried"
	s.boss=true
	s.two=false
	function s.Update(s)
	 s:supUpdate()
	 if s:CanAct() then
		 s:UpdateTimer()
			local st=s.state_timer
			local dist=dist1(s.x,s.y,
				player.x,player.y)
		 if s.state==STATE_IDLE and dist<45 then
			 StartDialog({"At last, you've returned...",
				"Even after all these years, I regret nothing.",
				"Now fall before my blade!"},15,"Sigfried")
			 s.state=STATE_WALK
				s.state_timer=90
				LockRoom(210,30,230,40)
				boss=s
				music(1)
			elseif s.state==STATE_WALK then
			 s:MoveAroundObstacles(0.5)
				if st%30==15 and st<50 then
				 s:FacePoint(player.x,player.y)
				end
				if st<=0 then
				 sfx(14,70,-1,2)
				 s.state=STATE_ATTACK
					s.state_timer=100
					s.attackid=r2(0,2)
				end
			elseif s.state==STATE_ATTACK then
			 if s.attackid==0 then
				 local spd=0
				 if st>60 then
					 spd=0.25
						if st>70 then
						 s:FacePoint(player.x,player.y)
						end
					elseif st>50 then
					 spd=0.5
					elseif st>40 then
					 spd=0.25
					end
					if st==50 then
					 sfx(3,r2(10,14),10,2)
					 for i=-2,2 do
						 local aa=math.abs(i)
						 local att=ProjectileDir(
								Projectile,s.x+(2-2*aa)*cos[s.dir]-3*i*sin[s.dir],
								s.y+(2-2*aa)*sin[s.dir]+3*i*cos[s.dir],
								s.dir,1-aa*0.2)
							att.damage=10-aa*2
							att.life=14-aa
						end
					end
					s:MoveAroundObstacles(spd)
				elseif s.attackid==1 then
				 if st>40 and st<80 and st%7==0 then
					 local dd=rf()*6.29
					 LineBlast(s.x,s.y,
						100*math.cos(dd),100*math.sin(dd))
					end
				elseif s.attackid==2 then
				 if st<=84 and st>0 and st%7==0 then
					 local dd=math.pi*(st/42+s.dir/4)
					 local pr=FireAtPlayer(
						player.x+100*math.cos(dd),
						player.y+100*math.sin(dd),0.4)
						pr.sprite=453
						pr.collide_walls=false
						sfx(3,r2(30,40),10,3,8)
					end
				end
			 if st<=0 then
				 if s.two and s.health<s.maxhealth/2 then
					 s.two=false
						s.state_timer=90
						s.attackid=0
						sfx(14,70,-1,2)
					else
					 s.two=true
					 s.state=STATE_WALK
					 s.state_timer=90
						s.dir=r2(0,7)
					end
				end
			end
		end
		if (s.health<=0 or player.health<=0)
		 and boss==s then
			UnlockRoom(210,30,230,40)
			boss=nil
			music(-1)
			if s.health<=0 then EndGame() end
		end
	end
	function s.Draw(s)
		local st=s.state_timer
		sprc(321,s.x-4,s.y-3,0)
	 if s.health>0 then
		 local flip=0
			local sp=469
			if cos[s.dir]<0 then flip=1 end
			if s.state==STATE_WALK or 
			(s.state==STATE_ATTACK and s.attackid==0 and
			st>50) then
				sp=469+(t//9)%2
			end
			sprc(sp,s.x-4,s.y-6,0,1,flip)
			if s.state==STATE_ATTACK then
			 if s.attackid==0 then
			  local sd=addAngles(s.dir,clamp(st-50,-3,3))
				 spr45c(453,s.x+cos[sd]*5-4,s.y-7+sin[sd]*5,0,1,0,sd)
				else
				 sprc(453,s.x-4,s.y+clamp(50-st,-8,0),0,1,0,1)
				end
			end
		else
		 sprc(472,s.x-4,s.y-6,0)
		end
	end
	return s
end

boss=nil

function LockRoom(l,u,r,d)
 for i=l,r do
	 for j=u,d do
	  if mget(i,j)==115 then
			 mset(i,j,116)
			end
		end
	end
end

function UnlockRoom(l,u,r,d)
 for i=l,r do
	 for j=u,d do
	  if mget(i,j)==116 then
			 mset(i,j,115)
			end
		end
	end
end

function depthsort(a,b)
 if a.y==b.y then return b.x<a.x end
 return a.y<b.y
end

spawntiles={}
spawntiles[80]=Imp
spawntiles[192]=Imp
spawntiles[193]=Mino
spawntiles[196]=Sentinel
spawntiles[197]=DireImp
spawntiles[198]=DireMino
spawntiles[199]=DireSentinel

spawntiles[194]=Golem
spawntiles[195]=GolemBoss
spawntiles[200]=ArcherBoss
spawntiles[201]=ArcaneBoss
spawntiles[202]=Siegfried

spawntiles[176]=Breakable(176)
spawntiles[177]=Breakable(177)
spawntiles[178]=Breakable(178)

spawntiles[188]=Checkpoint

spawntiles[182]=OpenGate(157)
spawntiles[183]=OpenGate(158)
spawntiles[184]=OpenGate(159)

spawntiles[185]=Gate(157)
spawntiles[186]=Gate(158)
spawntiles[187]=Gate(159)

spawntiles[157]=Key(157)
spawntiles[158]=Key(158)
spawntiles[159]=Key(159)

spawntiles[155]=HealthFlower
spawntiles[171]=HealthShard
spawntiles[172]=HealthGem
spawntiles[173]=StaminaShard
spawntiles[174]=StaminaGem
spawntiles[175]=AttackGem

spawntiles[233]=HealthShop
spawntiles[234]=StaminaShop
spawntiles[235]=HRegenShop
spawntiles[236]=SRegenShop

function NPC(sp,dialogs,loop,name)
 local function fn(x,y)
 local s=Mob(x,y)
 s.name=name or ""
	s.enemy=false
	s.dpos=0
	s.sp=sp
	s.loop=loop
	s.flip=0
	s.range=10000
	s.over=sp<160
	function s.OnInteract(s)
	 if loop then
	 	s.dpos=(s.dpos%#dialogs)+1
		else
			s.dpos=math.min(s.dpos+1,#dialogs)
		end
		if s.dpos==#dialogs then
		 s.over=true
		end
		StartDialog(dialogs[s.dpos],15,s.name)
	end
	function s.Draw(s)
	 if t%30==1 and s.sp>=160 then
			if player.x<s.x then s.flip=1 
			else s.flip=0 end
		end
	 sprc(321,s.x-4,s.y-3,0)
	 sprc(s.sp,s.x-4,s.y-6,0,1,s.flip)
		if not s.over then
			sprc(282+(t//20)%4,s.x+2,s.y-15,0)
		end
	end
 return s
	end
	return fn
end

spawntiles[161]=function (x,y)
local dia={
{"Hail, traveler.",
"What brings you to this accursed isle?",
".........",
"To the east of here, there lies a great city.",
"...or what remains of one, at least.",
"You will find your answers there."},
{"...They... he wronged us all.  ",
"It's too late to mend what remains.  I know that.",
"But perhaps you'll find closure in the east..."}}
if keys:contains(159) then
 dia={{"...I see you've learned a bit more.",
	"Northeast of here, there is a lush forest.",
	"I believe you might find her there."}}
 if keys:contains(158) then
	 dia={{"You've done well to find two keystones.",
		"There is a red mountain to the west of here.",
		"I will meet you at its base."}}
	 if keys:contains(157) then
		 dia={{"It appears you've acquired the keystones.",
			"In the eyes of the gods, you are blessed.",
			"Your final quarry lies to the east, beyond the gates.",
			"I wish you luck."}}
		end
	end
end
return NPC(161,dia,false,"Andrea")(x,y) end

spawntiles[163]=NPC(161,{
{"Hail, traveler.",
"There are rumors of a scholar who lives on the mountain.",
"But there's a guardian at the peak.",
"The climb will not be easy."},
{"I've seen it destroy anything that gets too close.",
"If you intend to climb, best be prepared."},
{"What of the scholar?",
"I've heard they specialize in mechanics.",
"I wonder if those golems are their legacy..."}},
true,"Andrea")

spawntiles[165]=NPC(162,{
{"...h-Hello, t-traveler...",
"...I've been researching the crystals of the isle...",
"...the results are these potions...",
"...would you like to buy some?..."},
{"...the red one will let you heal on your own... ",
"...whereas the green one will make you less tired..."}},
false,"Josiah")

spawntiles[166]=NPC(166,{
{"Greetings, wanderer.",
"Want to buy anything?"},
{"I haven't got all day, you know..."}},
true,"Eril")

spawntiles[167]=NPC(166,{
{"Greetings, wanderer.",
"Been a long time since anyone's visited these ruins.",
"After all these years, it only seems like yesterday..."},
{"You're in search of the traitor, right?",
"The castle lies north of here.  Good luck getting there.",
"You'll find him waiting for you."}},
true,"Eril")

spawntiles[168]=NPC(168,{
{"Hail, comrade!",
"There's a strong foe just north of here.",
"My shield kept me alive, thankfully."},
{"'Twas some sort of...mechanism?",
"Sometimes, 'twould cause the ground to erupt!",
"It's often a good idea to keep your shield up."}},
true,"Roderick")

spawntiles[169]=NPC(168,{
{"Hail, comrade!",
"I've done a bit of scouting ahead.",
"The forest path to the north looks quite promising!"},
{"Just between us, I've heard rumors.",
"Something about a huntress from the old kingdom?",
"...well, no matter! Keep your guard up."}},
true,"Roderick")


spawntiles[146]=NPC(146,
{{"\"Eris, Master Huntress.\""}},true)
spawntiles[147]=NPC(147,
{{"\"Melchior, Scholar and Vizier.\""}},true)
spawntiles[148]=NPC(148,
{{"\"Siegfried, Protector of the King.\""}},true)
spawntiles[149]=NPC(149,
{{"The inscription was smashed."}},true)
spawntiles[151]=NPC(151,
{{"\"Ben, the Just.\"."}},true)

spawntiles[150]=NPC(150,
{{"You find a torn journal on the body.",
"\"...stole the sapphire key...\"",
"\"...the others are protected somewhere to the west...\""},
{"Page 2",
"\"...Eris...forest glade...riverbank...\"",
"\"...They say she's gone mad...\""},
{"Page 3",
"\"...on a mountaintop...\"",
"\"...guarded by his creations...\""}},true)

spawntiles[152]=NPC(152,
{{"You find a torn journal on the body.",
"\"...designs progressing well...\"",
"\"...arcane arms integrated successfully...\""},
{"Page 2",
"\"...the madman...my work corrupted...\"",
"\"...Siegfried has no idea what he's set in motion...\""},
{"Page 3",
"\"...she's no help either...\"",
"\"...no longer listens to reason...\""}},true)

savedtiles=set({195,200,201,157,158,159,
171,172,173,174,175})

treetiles={}
function Tree(x,y)
 local s=Mob(x,y)
	s.collide=false
	function s.Draw(s)
	 sprc(224,s.x-8,s.y-12,0,1,0,0,2,2)
	end
	return s
end
treetiles[208]=Tree
SOLID[209]=true

local function TileEmpty(i,j)
	local id=mget(i,j)
	return (not (SOLID:contains(id) or CLIMB:contains(id)))
									and spawntiles[id]==nil
end

local function EmptyAdjacent(i,j)
 if TileEmpty(i-1,j) then
	 return mget(i-1,j)
	elseif TileEmpty(i+1,j) then
	 return mget(i+1,j)
	elseif TileEmpty(i,j-1) then
	 return mget(i,j-1)
	elseif TileEmpty(i,j+1) then
	 return mget(i,j+1)
	else
		return 1
	end
end

local function MakeEmpty(i,j)
	mset(i,j,EmptyAdjacent(i,j))
end

function SpawnMobs()
 local mob
	for i=(camera.realx//8)-5,(camera.realx//8)+35 do
	 for j=(camera.realy//8)-5,(camera.realy//8)+22 do
			local tree=treetiles[mget(i,j)]
			if tree ~= nil then
			 mob=tree(i*8+4,j*8+4)
				mob.spawnx=i
				mob.spawny=j
				mob.spawntile=mget(i,j)
			 table.insert(mobs,mob)
				mset(i,j,mob.spawntile+1)
			end
			local spawn=spawntiles[mget(i,j)]
			if spawn~=nil then
			 mob=spawn(i*8+4,j*8+4)
				mob.spawnx=i
				mob.spawny=j
				mob.spawntile=mget(i,j)
			 table.insert(mobs,mob)
				MakeEmpty(i,j)
			end
			if mget(i,j)==160 then
			 MakeEmpty(i,j)
			end
		end
	end
end

player.curse=0

function RespawnPlayer()
 player.x=player.spawnx*8+4
	player.y=player.spawny*8+4
 camera.realx=player.x-120
	camera.realy=player.y-68
	
	player.block=0
	player.attack=-30
	player.cooldown=30
	player.attackid=1
	player.walktimer=0
	player.health=player.maxhealth
	player.stamina=player.maxstamina

	for i=#mobs,1,-1 do
	 local m=mobs[i]
		if m~=player then
		 m:Despawn()
			table.remove(mobs,i)
		end
	end
	
	projectiles={}
	effects={}
	
	SpawnMobs()
	GrowGrass()
	boss=nil
	music(-1)
	
	SavePlayerStatus()
end

local function BirdChirp(v,pitch,ch)
 sfx(13,pitch+4+r2(3),32,ch,v)
 s=Effect(0,0)
	s.life=90
	s.pitch=pitch
	s.ch=ch
	s.v=v
	function s.Draw(s)
	 if peek(0x13ffc)~=255 then return end
	 if s.life<=80 and s.life%6==0 then
		 local vol=clamp((s.life*s.v/16)//6,0,15)
		 sfx(12,s.pitch+r1(1),32,s.ch,vol)
		end
	end
end

local function BirdChirps(ch)
 s=Effect(0,0)
	s.life=800
	s.pitch=r2(50,60)
	s.rate=r2(100,200)
	s.ch=ch
	function s.Draw(s)
	 if peek(0x13ffc)~=255 then return end
	 if s.life%s.rate==0 then
		 local vol=15
			if s.life>650 then vol=80-s.life//10
			elseif s.life<150 then vol=s.life//10 end
			BirdChirp(vol,s.pitch+r1(4),s.ch)
		end
	end
end
local function Seagull(ch)
 s=Effect(0,0)
	s.life=800
	s.pitch=r2(54,60)
	s.rate=r2(40,60)
	s.ch=ch
	function s.Draw(s)
	 if peek(0x13ffc)~=255 then return end
	 if s.life%s.rate==0 then
		 local vol=15
			if s.life>650 then vol=80-s.life//10
			elseif s.life<150 then vol=s.life//10 end
		 sfx(12,s.pitch+r1(3),32,s.ch,vol)
		end
	end
end

local function CricketChirp(ch)
 s=Effect(0,0)
	s.life=900
	s.pitch=r2(65,80)
	s.rate=r2(30,50)
	s.channel=ch
	function s.Draw(s)
	 if peek(0x13ffc)~=255 then return end
	 if s.life%s.rate==0 then
		 local vol=15
			if s.life>750 then vol=90-s.life//10
			elseif s.life<150 then vol=s.life//10 end
		 sfx(11,s.pitch,32,s.channel,vol)
		end
	end
end


mtrack=0
local function TimeOfDayMusic(s)
 if peek(0x13ffc)~=255 then return end
	s=(s//60+300)%360
	if s==0 then
	 music(mtrack,-1,-1,false)
		if mtrack==0 then mtrack=5 else mtrack=0 end
	end
	if t%450==0 then
	 local ch=(t//450)%2
		if s>210 and s<330 then
		 CricketChirp(ch)
		else
		 local snd=r1(2)
			if snd==1 then
			 BirdChirps(ch)
			else
			 Seagull(ch)
			end
		end
	end
end

local function TimeOfDayColors(s)
	s=(s/60+300)%360
	local q
	if s<30 then
	 return {r=10-s//3,g=-20+(2*s)//3,b=-30+s//1}
	elseif s<180 then
	 return {r=0,g=0,b=0}
	elseif s<210 then
	 q=s-180
		return {r=q,g=-(2*q)//3,b=-(5*q)//3}
	elseif s<240 then
	 q=s-210
	 return {r=30-(11*q)//3,g=-20-(2*q)//1,b=-50+(5*q)//3}
	elseif s<330 then
	 return {r=-80,g=-80,b=0}
	else
	 q=s-330
	 return {r=-80+(3*q)//1,g=-80+(2*q)//1,b=-q//1}
	end
end

function HudBar(x,y,col)
 s={x=x,y=y,col=col,delay=0,prev=0,delayval=0,dcol=14}
	function s.Draw(s,val,max)
		if val<s.prev then
		 s.delayval=s.prev
			s.delay=60
		elseif s.delay>0 then
		 s.delay=s.delay-1
		else
			s.delayval=math.max(val,s.delayval-0.5)
		end
		s.prev=val
	 rect(s.x+1,s.y+1,max,5,1)
		rect(s.x,s.y,s.delayval,5,s.dcol)
		rect(s.x,s.y,val,5,s.col)
		rectb(s.x,s.y,max,5,15)
	end
	return s
end

healthbar=HudBar(5,5,6)
staminabar=HudBar(5,11,11)

bossbar=HudBar(5,120,6)

fade=255
fading=false

dialog={}
dialog_color=15
caption=""
dialog_pos=1
text_pos=1
function StartDialog(di,col,cp)
 dialog=di
	dialog_color=col or 15
	caption=cp or ""
	dialog_pos=1
	text_pos=1
end

cutscene_bars=0

PMEM_X=1
PMEM_Y=2
PMEM_HEALTH=3
PMEM_STAMINA=4
PMEM_ATTACK=5
PMEM_CURSE=6
PMEM_DEATHS=7
PMEM_MONEY=8
PMEM_HBUY=9
PMEM_SBUY=10
PMEM_KEYS=20
PMEM_SPAWNS=21

savelocs={}
for i=0,249 do
 for j=0,135 do
	 if savedtiles:contains(mget(i,j)) then
		 table.insert(savelocs,{i=i,j=j})
		end
	end
end

function SaveDespawn(i,j)
	for n=1,#savelocs do
	 local loc=savelocs[n]
		if loc.i==i and loc.j==j then
		 local m=PMEM_SPAWNS+n//32
		 pmem(m,setBit(pmem(m),n%32,true))
			return
		end
	end
end

function SavePlayerStatus()
 pmem(PMEM_X,player.spawnx)
	pmem(PMEM_Y,player.spawny)
	pmem(PMEM_HEALTH,player.maxhealth)
	pmem(PMEM_STAMINA,player.maxstamina)
	pmem(PMEM_ATTACK,player.attackpower)
	pmem(PMEM_CURSE,player.curse//1)
	pmem(PMEM_DEATHS,deaths)
	pmem(PMEM_MONEY,money)
end

function SaveKey(k)
 pmem(PMEM_KEYS,setBit(pmem(PMEM_KEYS),k-156,true))
end

function LoadGame()

 if pmem(PMEM_HEALTH)==0 then
	 ResetGame()
	end

 player.spawnx=pmem(PMEM_X)
	player.spawny=pmem(PMEM_Y)
	player.maxhealth=pmem(PMEM_HEALTH)
	player.maxstamina=pmem(PMEM_STAMINA)
	player.attackpower=pmem(PMEM_ATTACK)
	player.curse=pmem(PMEM_CURSE)
	deaths=pmem(PMEM_DEATHS)
	money=pmem(PMEM_MONEY)
	keys=set({})
	for k=157,159 do
	 if getBit(pmem(PMEM_KEYS),k-156) then
		 keys:add(k)
		end
	end
	for n=1,#savelocs do
	 local loc=savelocs[n]
		if getBit(pmem(PMEM_SPAWNS+n//32),n%32) then
		 MakeEmpty(loc.i,loc.j)
		end
	end
	RespawnPlayer()
end

function Completion()
 local c=0
 for n=1,#savelocs do
	 local loc=savelocs[n]
		if getBit(pmem(PMEM_SPAWNS+n//32),n%32) then
		 c=c+1
		end
	end
	return c/#savelocs
end

function ResetGame()
 local x=37 --37
	local y=111 --111
 for i=0,249 do
 	for j=0,135 do
		 if mget(i,j)==160 then
			 x=i
				y=j
			end
		end
	end
 pmem(PMEM_X,x)
	pmem(PMEM_Y,y)
	pmem(PMEM_HEALTH,50)
	pmem(PMEM_STAMINA,30)
	pmem(PMEM_ATTACK,10)
	pmem(PMEM_KEYS,0)
	pmem(PMEM_CURSE,0)
	pmem(PMEM_DEATHS,0)
	pmem(PMEM_MONEY,0)
	pmem(PMEM_HBUY,100)
	pmem(PMEM_SBUY,120)
	for i=0,#savelocs//32+1 do
	 pmem(PMEM_SPAWNS+i,0)
	end
end

function DrawEffects()
 for i=#effects,1,-1 do
	 effects[i]:Draw()
		if effects[i].life<=0 then
		 table.remove(effects,i)
		else
		 effects[i].life=effects[i].life-1
		end
	end
end

animtiles={{14,2},{30,2},{46,2},{137,4}}

function UpdateGame()
 TimeOfDayMusic(t)
	
	local pal=TimeOfDayColors(t)
	PaletteAdjust(pal.r-fade,pal.g-fade,pal.b-fade)
	if fade<0 then
	 fade=math.min(fade+5,0)
	elseif fading and fade<255 then
	 fade=fade+1
	elseif fade>0 then
	 fade=fade-1
	end
	
	camera.x=camera.realx
	camera.y=camera.realy
	if global_hitpause>0 then
	 global_hitpause=global_hitpause-1
	else
		SpawnMobs()
		local i
		for i=#mobs,1,-1 do
		 local m=mobs[i]
			if m==nil then
		 elseif m.hitpause>0 then
			 m.hitpause=m.hitpause-1
			elseif m.health>0 
					and (math.abs(m.x-player.x)>m.range+200
					or math.abs(m.y-player.y)>m.range+150) then
			 m:Despawn()
				table.remove(mobs,i)
			else
			 local prevx=m.x
				local prevy=m.y
				m:Update()
				m.dx=m.x-prevx
				m.dy=m.y-prevy
				m:HandleMobCollisions(mobs)
			end
		end
		
		for i=#projectiles,1,-1 do
		 projectiles[i]:Update()
			if projectiles[i].life==0 then
			 table.remove(projectiles,i)
			end
		end
		
		if t%30==0 then
			FogCloud(r2(-100,340),r2(124,136))
		elseif t%30==15 then
			FogCloud(r2(-100,340),r2(-8,6))
		end
	end
	if camera.lock then
	 if camera.realx<camera.lockx then
		 camera.realx=math.min(camera.realx+3,camera.lockx)
		else
		 camera.realx=math.max(camera.realx-3,camera.lockx)
		end
		if camera.realy<camera.locky then
		 camera.realy=math.min(camera.realy+3,camera.locky)
		else
		 camera.realy=math.max(camera.realy-3,camera.locky)
		end
	else
	 if camera.realx>player.x-100 then
		 camera.realx=camera.realx-1
		elseif camera.realx<player.x-140 then
		 camera.realx=camera.realx+1
		end
		if camera.realy>player.y-58 then
		 camera.realy=camera.realy-1
		elseif camera.realy<player.y-78 then
		 camera.realy=camera.realy+1
		end
	end
	camera.x=camera.realx
	camera.y=camera.realy
	if camera.shake>0 then
	 camera.shake=camera.shake-1
		camera.x=camera.x+(t//3)%2
	end
	cls(13)
	
	for i,m in ipairs(mobs) do
		if m.health>0 then
		 sprc(390+(t//10+m.x//2)%4,
			m.x-4,m.y+3,0)
		end
	end
	
	map(camera.x//8,camera.y//8,31,18,
				8*(camera.x//8)-camera.x,
				8*(camera.y//8)-camera.y,13,1,
				function (tile,x,y)
				for _,a in ipairs(animtiles) do
				 if tile>=a[1] and tile<a[1]+a[2] then
					return a[1]+(t//15+x+y*2)%a[2] end
				end return tile end)
	
	table.sort(mobs,depthsort)
	
	for i,m in ipairs(mobs) do
		m:Draw()
	end
	
	for i,p in ipairs(projectiles) do
		p:Draw()
	end
	
	DrawEffects()
	
	healthbar:Draw(player.health,player.maxhealth)
	staminabar:Draw(player.stamina,player.maxstamina)
	if (t//60%2)==0 then
	if hregen>0 then
	 spr(287,6+player.maxhealth,5,0)
	end
	if sregen>0 then
	 spr(287,6+player.maxstamina,11,0)
	end
	end
	
	local kx=5
	for k,t in pairs(keys) do
		if t==true then
		 spr(k,kx,18,0)
			kx=kx+8
		end
	end
	
	local w=print(money,0,-99)
	print(money,235-w,5)
	spr(279,230-w,6,0)
	if player.curse>0 then
	 for i=0,player.curse//450 do
			spr(270,5+8*i,28,0)
		end
		print(math.ceil(player.curse),14+8*(player.curse//450),29,6)
	end
	
	if boss~=nil then
	 bossbar:Draw(boss.health*230/boss.maxhealth,230)
		print(boss.name,10,110)
	end
	
	if cutscene>0 then 
	 cutscene_bars=math.min(cutscene_bars+0.25,8)
		cutscene=cutscene-1
	else
	 cutscene_bars=math.max(cutscene_bars-0.25,0)
	end
	if cutscene_bars>0 then
	 rect(0,0,240,cutscene_bars,0)
		rect(0,136-cutscene_bars,240,8,0)
	end
	
	if dialog~=nil and dialog[dialog_pos]~=nil then
	 local str=dialog[dialog_pos]
		local len=string.len(str)
		if btnp(5) and text_pos>=2 then
		 if text_pos<len then
			 text_pos=len
			else
			 text_pos=1
			 dialog_pos=dialog_pos+1
			end
		end
	 if dialog_pos<=#dialog then
		 rect(5,105,230,26,1)
 		rectb(5,105,230,26,15)
   
   print(caption,10,100,dialog_color)
   
		 print(string.sub(str,1,text_pos),10,110,
				dialog_color,false,1,true)
			global_hitpause=1
			if text_pos<len and t%4==0 then 
				text_pos=text_pos+1
				sfx(15,48,-1,3) 
			end
		else
		 dialog_pos=1
			dialog=nil
		end
	end
	
	t=t+1
end

STATE_MENU=0
STATE_GAME=1
STATE_SPLASH=2
STATE_MAP=3
STATE_END=4

state=STATE_SPLASH
menu={}
menu.item=0
menu.title=true
function menu:Draw()
 t=t+1
	if t<=60 then
	 Grayscale((t-60)*4)
	end
 spr(460,206,106,0,1,0,0,4,4)
 camera.realx=0
	camera.realy=0
	WhiteEmber(r1(240),136)
 DrawEffects()

	print("BALMUNG",80,20,15,false,2)
	print("a game by petet",95,40,7,false,1,true)
	if menu.title then
	 if (time()//1000)%2==0 then
	 	print("Press [x]",96,110)
		end
		if btnp(5) then
		 menu.title=false
		end
	else
	if btnp(0) or btnp(1) then
  sfx(15,48,-1,3)
	end
	if pmem(PMEM_HEALTH)==0 then 
		menu.item=1
 else
	 print("Continue",100,100)
	 if btnp(0) then
		 menu.item=0
		end
		if btnp(1) then
		 menu.item=1
		end
	end
	spr(272,88,99+menu.item*10,0)
	print("New Game",100,110)
	if btnp(5) then
	 if menu.item==1 then
		 ResetGame()
		end
		LoadGame()
		t=0
		state=STATE_GAME
	end
	if btnp(4) then
	 menu.title=true
	end
	end
end

ending={}

function EndGame()
 state=STATE_END
	completion=Completion()*100
	t=0
end

function ending.Draw()
 t=t+1
 if t<100 then
	 Grayscale(2*t)
	elseif t==100 then
	 music(6,-1,-1,false)
	else
	 if t<300 then
		 Grayscale(300-t)
		else
		 Grayscale(0)
		end
		cls(0)
		if player.curse<=0 then
		 spr(256,78,20,0,4)
		else
		 spr(264,78,20,0,4)
		end
		spr(273,62,32,0,4,1)
		spr(472,122,20,0,4)
		spr(453,154,28,0,4)
		print("THE END",42,68,15,false,4)
		print("Deaths: "..deaths,5,113)
		print("Completion: "..(completion//1).."%",5,123)
		if t>4400 then
		 Grayscale((4400-t)//4)
		end
		if t>5200 then
		 t=0
			state=STATE_SPLASH
		end
	end
end

mj=0

function TIC()
	if state==STATE_MENU then
  cls(0)
		menu:Draw()
	elseif state==STATE_GAME then
	 mj=0
		UpdateGame()
		if btnp(7) then
		 state=STATE_MAP
		end
	elseif state==STATE_MAP then
	 if btnp(7) then
		 state=STATE_GAME
		end
	 if mj<136 then
	 for i=0,239 do
		 local c=14
			if WATER:contains(mget(i,mj)) then
			 c=8
			elseif SOLID:contains(mget(i,mj)) or
			CLIMB:contains(mget(i,mj)) then
			 c=9
			end
		 pix(i,mj,c)
		end
		mj=mj+1
		else
		 spr(256,player.x//8-4,player.y//8-8,0)
			print("Press [s] to close",5,128)
		end
	elseif state==STATE_SPLASH then
	 t=t+1
		if t<=60 then
		 Grayscale(4*t-240)
		end
		if t>=120 then
		 Grayscale(4*(120-t))
		end
	 cls(0)
	 spr(460,104,48,0,1,0,0,4,4)
		print("battle of the bits",88,84,15,false,1,true)
		if t>180 or btnp(5) then
			state=STATE_MENU
			music(0)
			t=0
		end
	elseif state==STATE_END then
	 ending.Draw()
	end
end
