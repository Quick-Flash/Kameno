
--cursed flail
--by jusiv

--[[
this was made for the 2021
gmtk game jam, running for
48 hours from 6/11/2021 to
6/13/2021.

the jam theme was
"joined together"

all assets and code are my own
work.

if you'd like to follow future
things of mine, check out my
twitter: @jusiv_

(c) 2021 henry "jusiv" stadolnik
]]

function setup()
    hr = sqrt(0.5) -- half root

 p_x,p_y,p_spd = 0,0,1.25
 p_jump,p_dj,p_jwait = 0,0,0
 p_dir,p_move,p_sp,p_f = 1,false,34,0
 p_fdist = 0 -- distance to the flail
 cam_x,cam_y = 0,0

 logo_wait,intro_wait = 80,0
 show_controls,show_title = true,false
 title_wait,title_mwait = 0,90
 tip1_wait,tip2_wait,tip3_wait = 0,0,0
 ending = false

 sshake = 0
 respawning,advancing = false,false
 p_death,f_death = false,false
 deathtype = 0 --1=fall,2=hit
 trans,t_x,t_y = 30,64,52 --transition progress

 show_flail = false
 f_x,f_y,f_tx,f_ty,f_lx,f_ly = 0,0,0,0,0,0
 f_ldist,f_cdist = 48,40 --launch dist.,chain dist.
 f_timer,f_tmax,f_launch = 0,25,0
 f_mood,f_fall = 0,0 -- 0=shock,1=neutral,2=anger

 -- format: mx,my,mw,mh,px,py,pd,fx,fy
 room_data = {"0,32,16,16,8,14,1,0,0",
              "0,0,16,32,9,30,1,7,30",
              "16,0,16,16,2,6,0,2,4",
              "16,16,16,16,5,2,3,3,2",
              "16,32,32,16,4,2,3,2,2",
              "32,16,16,16,4,14,1,2,14",
              "32,0,16,16,7,14,1,5,14",
              "104,0,24,24,13,22,1,11,22",}
 r_id,r_mx,r_my,r_mw,r_mh = 0,0,0,0,0

 idle = 0
 switch_wait = 0
 has_enemies = false
 boss_start = false

 a_parts,a_overparts,a_enemies = {},{},{}

 load_room(false)
 music(6)
end


-->8
--actors

-- ★ actor creation logic
function make_p_curse(x,y,a)
 local a={
  ox=x,
  oy=y,
  x=x,
  y=y,
  t=0,
  a=a, -- initial angle
  r=0,
  c=8,
  upd=upd_p_curse,
  draw=draw_p_circ,
 }
 add(a_parts,a)
end

function make_p_shard(x,y,sp)
 for i=0,3 do
  local aa = (i*2+1)/16
  local a={
   x=x+2.5*cos(aa),
   y=y-2.5*sin(aa)-1,
   dx=0.6*cos(aa),
   dy=1.8*sin(aa),
   sx=8*(sp%16)+4*flr(rnd"2"),
   sy=8*(sp\16)+4*flr(rnd"2"),
   t=0,
   upd=upd_p_grav,
   draw=draw_p_sspr,
  }
  add(a_overparts,a)
 end
end

function make_p_puff(x,y)
 local a={
  x=x,
  y=y,
  t=0,
  r=1,
  c=12,
  upd=upd_p_simple,
  draw=draw_p_circ,
 }
 add(a_parts,a)
end

function make_bullet(x,y,spd,aoff)
 local ang = atan2(p_x-x,p_y-2-y)+aoff
 local a={
  x=x,
  y=y,
  dx=spd*cos(ang),
  dy=spd*sin(ang),
  sp=48,
  f=0,
  upd=upd_bullet,
  shad=draw_shadow_n,
  draw=draw_p_spr,
 }
 add(a_enemies,a)
 sfx"16"
end

function make_enemy(x,y)
 local a={
  ox=x,
  oy=y,
  x=x,
  y=y,
  t=0,
  upd=upd_enemy,
  shad=draw_shadow_s,
  draw=draw_enemy,
 }
 add(a_enemies,a)
end

function make_boss()
 local a={
  ox=0,
  oy=0,
  x=0,
  y=0,
  t=0,
  hits=0,
  inv=false,
  upd=upd_boss,
  shad=draw_shadow_b,
  draw=draw_boss,
  path={{8*12,8*18},
        {8*7,8*5},
        {8*17,8*5},
        {8*12,8*18}}
 }
 local p = a.path[1]
 a.ox = p[1]
 a.oy = p[2]
 a.x = a.ox
 a.y = a.oy
 add(a_enemies,a)
end


-- 😐 particle update logic
function upd_p_curse(a)
 a.t += 1
 local t = a.t
 if t > 20 then
  del(a_parts,a)
  return
 end
 local aa = a.a+t/120
 a.r = -5*sin(t/40)
 a.x = a.ox+cos(aa)*t
 a.y = a.oy+sin(aa)*t
end

function upd_p_grav(a)
 a.t += 1
 if a.t > 10 then
  del(a_overparts,a)
  return
 end
 a.x += a.dx
 a.y += a.dy
 a.dy += 0.5
end

function upd_p_simple(a)
 a.t += 1
 local t = a.t
 if t > 2 then
  del(a_parts,a)
 end
end

function upd_bullet(a)
 if #a_enemies <= 1 or
    a.x < -4 or a.y < -4 or
    a.x > r_mw*8+4 or a.y > r_mh*8+4 then
  del(a_enemies,a)
  return
 end
 if p_jump <= 0 and dist(p_x,p_y-2,a.x,a.y) < 3 then
  respawn(true,2)
  sshake += 12
  del(a_enemies,a)
  return
 end
 a.x += a.dx
 a.y += a.dy
 a.f = (a.f+0.25)%2
 a.sp = 48+flr(a.f)
end

function upd_enemy(a)
 local ax,ay = a.x,a.y
 if dist(f_x,f_y,ax,ay-2) < 9 then
  make_p_shard(ax,ay-12,231)
  sfx"17"
  del(a_enemies,a)
  return
 end
 if not respawning and
    mid(p_x,ax-4,ax+4) == p_x and
    mid(p_y,ay-2,ay+6) == p_y then
  respawn(true,2)
  sshake += 12
 end
 a.t += 1
 if a.t >= 90 then
  make_bullet(ax,ay,1,0)
  a.t = 0
 end
 a.x = a.ox+2.5*cos(a.t/45)
 a.y = a.oy+2.5*sin(a.t/45)
end

function upd_boss(a)
 local ax,ay = a.x,a.y
 if not a.inv and dist(f_x,f_y,ax,ay-6) < 11 then
  sfx"18"
  a.hits += 1
  a.inv = true
  if a.hits >= 4 then
   make_p_shard(ax,ay-12,231)
   make_p_shard(ax-4,ay-16,231)
   make_p_shard(ax+4,ay-16,231)
   make_p_shard(ax,ay-20,231)
   del(a_enemies,a)
   return
  end
 end
 if not respawning and
    mid(p_x,ax-6,ax+6) == p_x and
    mid(p_y,ay-4,ay+8) == p_y then
  respawn(true,2)
  sshake += 12
 end
 a.t += 1
 if a.t >= 60 then
  make_bullet(ax,ay,1,0)
  a.t = 0
 end

 local p = a.path[a.hits+1]
 a.ox += (p[1]-a.ox)/32
 a.oy += (p[2]-a.oy)/32
 if dist(a.ox,a.oy,p[1],p[2]) < 4 then
  a.inv = false
 end
 a.x = a.ox+2.5*cos(a.t/45)
 a.y = a.oy+2.5*sin(a.t/45)
end

-- ● actor draw logic
-- draw a circular particle
function draw_p_circ(a)
 circfill(a.x,a.y,a.r,a.c)
end

-- draw a sspr particle
function draw_p_sspr(a)
 sspr(a.sx,a.sy,4,4,a.x-2,a.y-2)
end

-- draw a spr particle
function draw_p_spr(a)
 spr(a.sp,a.x-4,a.y-4)
end

-- draw a shadow
function draw_shadow_n(a)
 --nothing
end
function draw_shadow_s(a)
 ovalfill(a.x-4,a.y-2,a.x+3,a.y+1,1)
end
function draw_shadow_b(a)
 ovalfill(a.x-7,a.y-4,a.x+6,a.y+2,1)
end

-- draw an enemy
function draw_enemy(a)
 local xx,yy,ym = a.x-4,a.y-9,false
 if idle%4 >= 2 then
  ym = true
 end
 spr(239,xx-4,yy,1,1,false,ym)
 spr(239,xx+4,yy,1,1,true,ym)
 spr(255,xx,yy)
 local ex,ey = 3,2
 if p_x > a.x then ex += 1 end
 if p_y > a.y then ey += 1 end
 pset(xx+ex,yy+ey,0)
end

-- draw the boss
function draw_boss(a)
 local xx,yy,ym = a.x-4,a.y-24,false
 if idle%4 >= 2 then
  ym = true
 end
 -- wings
 spr(253,xx-16,yy-4,2,1,false,ym)
 spr(253,xx+6,yy-4,2,1,true,ym)
 -- body
 spr(205,xx-12,yy,2,3,false,false)
 spr(205,xx+4,yy,2,3,true,false)
 -- head
 local bob = 1.5*sin(idle/20)
 local hy = yy-8+bob
 spr(207,xx-4,hy,1,2)
 spr(207,xx+4,hy,1,2,true,false)
 local lx,ly = xx+4+sign((p_x-a.x)\12),hy+10+sign((p_y-a.y)\12)
 local xoff = 0
 if a.inv then
  xoff = 1
 end
 ovalfill(lx-2+xoff,ly-2+xoff,lx+1-xoff,ly+1-xoff,0)
end

-->8
--main

-- evaluate sign
function sign(n)
 if n > 0 then
  return 1
 elseif n < 0 then
  return -1
 else
  return 0
 end
end

-- calculate distance
function dist(x1,y1,x2,y2)
 local f = 128
 local dx,dy = (x2-x1)/f,(y2-y1)/f
 return sqrt(dx*dx+dy*dy)*f
end

-- random sound
function rsfx(s,n)
 sfx(s+flr(rnd(n)))
end

-- load or reload a level
-- if to_next is true, load next
-- otherwise, reload current
function load_room(to_next)
 if to_next then
  r_id += 1
  if r_id >= #room_data then
   music(-1)
   if not ending then
    sfx"25"
   end
   ending = true
   return
  end
 else
  -- reload map if restarting room
  reload(0x1000,0x1000,0x2000)
 end
 local data = split(room_data[r_id+1])
 r_mx,r_my,r_mw,r_mh = data[1],data[2],data[3],data[4]
 p_x,p_y,p_dir,p_jump = data[5]*8,data[6]*8+3,data[7],0
 f_x,f_y,f_mood = data[8]*8,data[9]*8,1
 f_lx,f_ly,p_fdist = f_x,f_y,0
 idle,tip1_wait,tip2_wait = 0,0,0
 if p_dir == 1 then
  p_sp = 34
 elseif p_dir == 3 then
  p_sp = 32
 else
  p_sp = 36
 end
 p_death,f_death,f_fall,deathtype = false,false,0,0
 if r_id == 0 then
  show_flail = false
 else
  f_timer,f_launch = -30,0
 end
 -- enemies
 a_enemies = {}
 has_enemies = false
 for mx=r_mx,r_mx+r_mw do
  for my=r_my,r_my+r_mh do
   if mget(mx,my) == 247 then
    make_enemy(8*mx+4-8*r_mx,8*my+4-8*r_my)
    mset(mx,my,10)
    has_enemies = true
   end
  end
 end
 -- boss
 if r_id == 7 then
  make_boss()
  has_enemies = true
  if not boss_start then
   boss_start = true
   music(0)
  end
 end
end

-- play the respawn animation
function respawn(was_player, dtype)
 -- skip if already dying
 if p_death or f_death then return end
 if was_player then
  p_death,t_x,t_y = true,p_x,p_y-4
 else
  f_death,t_x,t_y = true,f_x,f_y
 end
 respawning,deathtype = true,dtype
 if deathtype == 1 then
  sfx"1"
 elseif deathtype == 2 then
  sfx"0"
 end
 trans = 60
 p_f = 0
 f_mood,f_launch,f_timer = 0,0,0
end

-- load the next room
function next_room()
 advancing = true
 trans,t_x,t_y = 60,p_x,p_y-4
end

-- initial setup
function _init()
 setup()
end

-- check the flag at the coordinate
function flag(rx,ry,f)
 return fget(mget(r_mx+rx\8,r_my+ry\8),f)
end

-- check if the actor is
-- touching the indicated flag
function collide(x,y,w,h,f,every)
 local ww,hh = w/2,h/2
 --[[
  sample 8 points

  --w--
  . . . |
  . _ . h
  . . . |

 --]]
 local e = every or false
 local f1 = flag(x,     y-hh,  f)
 local f2 = flag(x-ww,  y,     f)
 local f3 = flag(x+ww-1,y,     f)
 local f4 = flag(x,     y+hh-1,f)
 local f5 = flag(x-ww,  y-hh,  f)
 local f6 = flag(x+ww-1,y-hh,  f)
 local f7 = flag(x-ww,  y+hh-1,f)
 local f8 = flag(x+ww-1,y+hh-1,f)
 if e then
  return f5 and f6 and f7 and f8
 else
  return f1 or f2 or f3 or f4 or f5 or f6 or f7 or f8
 end
end

-- move and handle collisions
-- returns: final dx, final dy, did hit
function check_move(x,y,dx,dy,w,h)
 local enddx,enddy,didhit = dx,dy,false
 -- if diagonal hits, check components
 if collide(x+dx,y+dy,w,h,0) then
  -- check x
  if collide(x+dx,y,w,h,0) then
   enddx,didhit = 0,true
  end
  -- check y
  if collide(x,y+dy,w,h,0) then
   enddy,didhit = 0,true
  end
 end
 return enddx,enddy,didhit
end

-- destroy a breakable block
-- also flips switches
function break_blocks()
 for xx=-9,7,4 do
  for yy=-9,7,4 do
   local frx,fry = (f_x+xx)\8,(f_y+yy)\8
   local mx,my = r_mx+frx,r_my+fry
   local mm = mget(mx,my)
   --make_p_puff(8*frx+4,8*fry+4)
   if fget(mm,1) then
    -- break
    local sp = 24
    if mm == 57 then
     sp = 8
    end
    make_p_shard(8*frx+4,8*fry-4,sp)
    mset(mx,my,43)
    sshake += 2
    rsfx(7,3)
   elseif fget(mm,2) then
    -- toggle
    toggle_switch()
   end
  end
 end
end

-- toggles yellow and blue switches
function toggle_switch()
 sfx"16"
 if switch_wait <= 0 then
  switch_wait = 15
  for mx=r_mx,r_mx+r_mw do
   for my=r_my,r_my+r_mh do
    local mm = mget(mx,my)
    if mm == 196 or mm == 212 or mm == 198 then
     mset(mx,my,mm+1)
    elseif mm == 197 or mm == 213 or mm == 199 then
     mset(mx,my,mm-1)
    end
   end
  end
 end
end

-- removes all red blocks
function unlock_blocks()
 sshake += 8
 for mx=r_mx,r_mx+r_mw do
  for my=r_my,r_my+r_mh do
   if mget(mx,my) == 211 then
    make_p_shard(8*mx+4-8*r_mx,8*my-4-8*r_my,231)
    mset(mx,my,43)
   end
  end
 end
end

-- run game
function _update()
 -- intro credits
 if ending then
  if logo_wait < 120 then
   logo_wait += 1
  elseif btn"4" or btn"5" then
   setup()
  end
 elseif logo_wait > 0 then
  logo_wait -= 1
  if logo_wait > 5 then
   return
  end
 end
 -- idle animations
 idle = (idle+1)%60
 -- screenshake
 if sshake > 0 then
  sshake -= 1
  if sshake > 12 then
   sshake = 12
  end
 end
 -- misc. timers
 if tip1_wait > 0 then
  tip1_wait -= 1
 end
 if tip2_wait > 0 then
  tip2_wait -= 1
 end
 if tip3_wait > 0 then
  tip3_wait -= 1
 end
 if switch_wait > 0 then
  switch_wait -= 1
 end
 -- animate tiles
 if idle%5 == 0 then
  for mx=r_mx,r_mx+r_mw do
   for my=r_my,r_my+r_mh do
    local mm = mget(mx,my)
    if fget(mm,6) then
     local mnext = mm+1
     if mm%2 == 1 then
      mnext -= 2
     end
     mset(mx,my,mnext)
    end
   end
  end
 end
 -- animate particles
 if #a_parts > 0 then
  for i=#a_parts,1,-1 do
   a_parts[i]:upd()
  end
 end
 if #a_overparts > 0 then
  for i=#a_overparts,1,-1 do
   a_overparts[i]:upd()
  end
 end
 -- transitions
 if trans > 0 then
  if not ending or trans > 30 then
   trans -= 1
  end
  -- player and flail fall animations
  local pfdst = max(1,dist(p_x,p_y,f_x,f_y))
  local xstep,ystep = 2*(f_x-p_x)/pfdst,2*(f_y-p_y)/pfdst
  if deathtype == 1 then
   if p_death then
    if trans < 50 then
     p_sp = 27
    elseif trans < 55 then
     p_sp = 23
    else
     p_sp = 22
    end
    -- player pulled toward pit
    local pxx,pyy = p_x-1,p_y-1
    p_x -= (pxx-((pxx\8)*8+4))/2
    p_y -= (pyy-((pyy\8)*8+6))/2
    -- ball pulled toward player
    local fdx,fdy = check_move(f_x,f_y,-xstep,-ystep,7.5,7.5)
    f_x += fdx
    f_y += fdy
   end
   if f_death then
    if trans < 50 then
     f_fall = 3
    elseif trans < 55 then
     f_fall = 2
    else
     f_fall = 1
    end
    -- ball pulled toward pit
    local fxx,fyy = f_x-1,f_y-1
    f_x -= (fxx-((fxx\8)*8+4))/2
    f_y -= (fyy-((fyy\8)*8+5))/2
    -- player pulled toward ball
    local pdx,pdy = check_move(p_x,p_y-1,xstep,ystep,6,4)
    p_x += pdx
    p_y += pdy
   end
  end
  if trans == 30 then
   -- only advance if not respawning
   load_room(not respawning)
   -- reveal player first
   t_x,t_y = p_x,p_y-4
  elseif trans <= 0 then
   respawning,advancing = false,false
  end
  return
 end
 -- unlocks (when all enemies dead)
 if has_enemies and #a_enemies <= 0 then
  unlock_blocks()
  has_enemies = false
 end

 -- player jump
 if p_jwait > 0 then
  p_jwait -= 1
 end
 if p_jump > 0 then
  p_jump += p_dj
  p_dj -= 0.5
  if p_jump <= 0 then
   p_jump,p_jwait = 0,3
   if not collide(p_x,p_y-1,4,5,7,true) then
    sfx"11"
   end
  end
 end
 -- intro animation
 if intro_wait > 0 then
  intro_wait -= 1
     p_y += 1.5
     f_y += 1
     if intro_wait == 18 then
      f_mood = 1
     elseif intro_wait == 16 then
      f_mood = 0
     elseif intro_wait == 10 then
      f_mood = 1
     elseif intro_wait == 8 then
      f_mood = 2
     elseif intro_wait <= 0 then
      tip1_wait = 90
     end
  return
 end
 -- player movement
 if show_title then
  p_x,p_sp,p_f = 64,40,0
 else
  -- walk
  local pdx,pdy,phit = 0,0,false
  if btn"0" then pdx -= 1 end
  if btn"1" then pdx += 1 end
  if btn"2" then pdy -= 1 end
  if btn"3" then pdy += 1 end
  if pdx != 0 and pdy != 0 then
   pdx *= hr
   pdy *= hr
  end
  pdx,pdy,phit = check_move(p_x,p_y-1,pdx*p_spd,pdy*p_spd,6,4)
  local pnx,pny = p_x+pdx,p_y+pdy
  p_fdist = dist(p_x,p_y-2,f_x,f_y)
  if not show_flail or p_fdist < f_cdist then
   -- only allow movement if flail in range
   p_x,p_y = pnx,pny
  elseif p_fdist >= f_cdist then
   -- nudge flail back toward flail
   local nudgex,nudgey = check_move(f_x,f_y,(p_x-f_x)/p_fdist,(p_y-f_y-2)/p_fdist,7.5,7.5)
   f_x += nudgex
   f_y += nudgey
   p_fdist = dist(p_x,p_y-2,f_x,f_y)
   if p_fdist >= f_cdist then
    -- if still stuck, nudge player
    nudgex,nudgey = check_move(p_x,p_y-1,(f_x-p_x)/p_fdist,(f_y-p_y-2)/p_fdist,6,4)
    p_x += nudgex
    p_y += nudgey
   end
  end
  -- room transition
  if p_x <= 4 or p_x >= 8*r_mw-4 or
     p_y <= 6 or p_y >= 8*r_mh-1 then
   next_room()
  end
  -- jump
  if (btn"4" or btn"5") and p_jwait <= 0 and p_jump <= 0 then
   p_jump = 3
   p_dj = 2.5
   sfx"10"
  end

  -- die
  if p_jump <= 0 then
   -- hit flail
   if show_flail then
    local steps = 4
    for i=0,steps-1 do
     local fx = f_lx+i*(f_x-f_lx)/steps
     local fy = f_ly+i*(f_y-f_ly)/steps
     if mid(p_x,fx-6,fx+5) == p_x and
        mid(p_y,fy-4,fy+8) == p_y then
      respawn(true,2)
      sshake += 12
      return
     end
    end
   end
   -- fall
   if collide(p_x,p_y-1,4,5,7,true) then
    respawn(true,1)
    return
   end
  end

  -- animate
  if pdx == 0 and pdy == 0 then
   p_move = false
   p_f = 0
  else
   -- update facing direction
   p_dir = flr(atan2(pdx,pdy)*4+0.125)%4
      -- update sprite
   if p_dir == 1 then
    p_sp = 34
   elseif p_dir == 3 then
    p_sp = 32
   else
    p_sp = 36
   end
   -- update frame and mirror
   p_f = (p_f+0.25)%4
  end
 end

 -- flail movement
 if show_flail then
  local pfd = dist(p_x,p_y,f_x,f_y)
  if f_launch > 0 then
   local fdx,fdy,fhit = check_move(f_x,f_y,(f_tx-f_x)/8,(f_ty-f_y)/8,7.5,7.5)
   f_lx,f_ly = f_x,f_y -- track last position
   f_x = mid(0,8*r_mw,f_x+fdx)
   f_y = mid(0,8*r_mh,f_y+fdy)
   if fhit then
    if f_mood > 0 then
     f_mood = 0
     sshake += 4
     rsfx(4,3)
    end
    break_blocks()
    f_launch -= 7 -- lose "momentum"
    f_timer -= 7 -- track lost time
   end
   f_launch -= 1
   if f_launch <= 0 then
    f_mood = 1
   end
  else
   -- detect pit
   if collide(f_x,f_y,4,4,7,true) then
    respawn(false,1)
    return
   end
   -- prepare next attack
   f_timer += 1
   if f_timer == f_tmax-10 then
    rsfx(12,3)
   elseif f_timer == f_tmax-15 then
    f_mood = 2
   end
   if f_timer > f_tmax then
    f_tx,f_ty = f_x+f_ldist*(p_x-f_x)/pfd,f_y+f_ldist*(p_y-f_y)/pfd
    f_timer,f_launch = 0,40
   end
  end
 else
  f_x,f_y = p_x,p_y
  -- open chest
  if r_id == 0 then
   if not show_title then
    if mid(p_x,57,69) == p_x and
       mid(p_y,44,54) == p_y then
     -- open chest
     show_title = true
     sshake = 4
     idle = 0
     if title_wait < title_mwait then
      sfx"3"
     else
      sfx"2"
     end
    end
   end
   if show_title then
    if title_wait < title_mwait then
     title_wait += 1
    elseif btn() > 0 and btn() <= 0b111111 then
     show_title,sshake,intro_wait = false,8,20
     f_x,f_y,f_tx,f_ty,f_lx,f_ly,f_mood = 64,32,64,96,64,32,2
     show_flail = true
     p_dir,p_sp,p_jump,p_dj = 1,34,4,3
     sfx"10"
     rsfx(4,3)
    end
    if title_wait > 35 then
     local aoff = idle/30
     for i=0,3 do
      make_p_curse(64,31,i/4+aoff)
     end
    end
   end
  end
 end

 -- enemies
 if #a_enemies > 0 then
  for i=#a_enemies,1,-1 do
   a_enemies[i]:upd()
  end
 end

 -- room-specific
 if r_id == 0 then
  if p_y < 88 then
   show_controls = false
  end
  if show_flail and p_y < 32 then
   tip2_wait = 10
  end
 elseif r_id == 7 then
  if p_y < 12 and mid(p_x,8*12,8*14) == p_x then
   next_room()
  end
 end
end
-->8
--drawing

-- sets the entire palette to
-- one color
function pal_all(c)
 for i=0,15 do
  pal(i,c)
 end
end

-- draws an outlined sprite
function spro(sp,x,y,w,h,m,oc)
 pal_all(oc)
 for ox=-1,1 do
  for oy=-1,1 do
   spr(sp,x+ox,y+oy,w,h,m,false)
  end
 end
 pal()
 spr(sp,x,y,w,h,m,false)
end

-- prints centered text
function cprint(str,y,c)
 print(str,64-2*#str,y,c)
end

-- draws the player
function draw_player()
 local pff,poc = flr(p_f),0
 local pm = p_dir == 2 or (p_dir != 0 and pff >= 3)
 if p_dir%2 == 1 then
  pff = pff%2
 end
 if deathtype == 2 then
  poc = 8
 end
 spro(p_sp+pff,p_x-4,p_y-8-p_jump,1,1,pm,poc)
end

-- draws the flail
function draw_flail()
 if show_flail then
  if f_fall <= 0 then
   local fx,fy = f_x,f_y
   if f_launch <= 0 and f_timer > f_tmax-10 then
    fx += rnd(2)-1
    fy += rnd(2)-1
   end
   -- eye
   pal(1,0)
   local lx,ly = sign((p_x-fx)\12),max(0,sign((p_y-fy)\12))
      if f_mood == 0 then
       lx,ly = 0,0
      end
      spr(3,fx+lx-4,fy+ly-4)
      if f_launch <= 0 then
       pal(8,0)
      end
      -- body
   spr(0,fx-8,fy-8,2,2)
   pal()
   -- eyelid
   rectfill(fx-2,fy-3,fx+1,fy-3+f_mood,13)
  elseif f_fall <= 2 then
   spr(5+f_fall,f_x-4,f_y-4)
  end
 end
end

-- draw the game
function _draw()
 -- draw room
 cls()
 local pfdx,pfdy = f_x-p_x,f_y-p_y
 cam_x += (mid(0,p_x-63+pfdx/4,r_mw*8-128)-cam_x)/2
 cam_y += (mid(0,p_y-67+pfdy/4,r_mh*8-128)-cam_y)/2
 local ssx,ssy = rnd(sshake)-sshake/2,rnd(sshake)-sshake/2
 camera(cam_x+ssx,cam_y+ssy)
 map(r_mx,r_my,0,0,r_mw,r_mh)

 -- draw room-specific things
 if r_id == 0 then
  local chest = 18
  if show_flail or show_title then
   chest = 19
  end
  spr(chest,56,39)
  spr(chest,64,39,1,1,true,false)
 end

 -- draw player shadow
 if not p_death then
  ovalfill(p_x-4,p_y-2,p_x+3,p_y+1,1)
 end
 -- draw enemy shadows
 if #a_enemies > 0 then
  for i=1,#a_enemies do
   a_enemies[i]:shad()
  end
 end
 -- draw particles
 if #a_parts > 0 then
  for i=1,#a_parts do
   a_parts[i]:draw()
  end
 end
 -- draw chain
 if show_flail then
  --ovalfill(f_x-5,f_y-2,f_x+5,f_y+2,1)
  if p_fdist > f_cdist-2 then
   pal(13,14)
  end
  local cs = 5 -- chain segments
  for i=1,cs do
   local f = i/(cs+1)
   spr(2,p_x+pfdx*f-4,p_y+pfdy*f-7+3*f-p_jump*(1-f))
  end
  pal()
 end
 -- draw flail
 draw_flail()
 -- draw enemies
 if #a_enemies > 0 then
  for i=1,#a_enemies do
   a_enemies[i]:draw()
  end
 end
 -- draw player
 draw_player()

 -- draw overlay particles
 if #a_overparts > 0 then
  for i=1,#a_overparts do
   a_overparts[i]:draw()
  end
 end

 -- draw text
 local c1,c2 = 6,13
 if idle%30 > 15 then
  c1,c2 = 7,12
 end
 if r_id == 0 then
  if show_controls then
   rect(2,119,24,119,5)
   rect(111,119,125,119)
   print("move",6,113,c1)
   print("jump",111,113)
   print("arrows",2,121,c2)
   print("❎ ",115,121)
  end
 end

 camera()
 -- draw tips
 if tip1_wait > 0 then
  cprint("jump to dodge",19,c2)
 elseif tip2_wait > 0 then
  cprint("the flail can",70,c2)
  cprint("break things",77,c2)
 elseif tip3_wait > 0 then
  --todo
 end
 -- draw title
 if show_title then
  -- item
  local float = 1.5*cos(idle/60)
  spro(4,56,23+float,2,2,false,0)
  -- title
  local curse = mid(0,7,(title_wait-35)/2)
  ovalfill(30,55,97,79+curse,0)
  cprint("you got the",60,5)
  sspr(0,119-curse,40,9+curse, 44,67)
  -- indicator
  if title_wait >= title_mwait and idle >= 30 then
   rectfill(31,97,95,103,0)
   cprint("press any button",98,6)
  end
 end
 -- draw transition
 if trans > 0 then
  local trans_color = 0
  if respawning then
   trans_color = 8
  end
  local tm = (trans-30)/15
  local tpos,tx,ty = tm*tm,t_x-cam_x,t_y-cam_y
  local curve = 1
  if trans <= 30 then
   curve = -1
  end
  for i=0,7 do
   for j=0,10 do
    local aa,rr = i/8+j*tpos*curve/120,2*j*j+8*tpos*j+1
    circfill(tx+rr*cos(aa),ty+rr*sin(aa),10*j-15*tpos,trans_color)
   end
  end
 end
 -- draw logo
 if logo_wait > 0 and (ending or logo_wait < 76) then
  local lc,yoff = 13,0
  if logo_wait <= 2 or (not ending and logo_wait >= 74) then
   lc,yoff = 1,2
  elseif logo_wait <= 5 or (not ending and logo_wait >= 71) then
   lc,yoff = 5,1
  end
  if ending then
   cprint("★ thanks for playing! ★  ",46-yoff,lc)
   cprint("this was made in 48 hours",62-yoff,lc)
   cprint('by henry "jusiv" stadolnik',70-yoff,lc)
   cprint("for the 2021 gmtk game jam",78-yoff,lc)
   if logo_wait >= 80 and idle >= 30 then
    cprint("❎ ",122,1)
   end
  else
   cprint("a game by",47-yoff,lc)
   cprint("jusiv",73-yoff,lc)
   pal(13,lc)
   spr(229,56,55-yoff,2,2)
   pal()
  end
 end

 -- debug
 --print("+",f_tx-2,f_ty-3,8)
 --print(r_mw.." "..r_mh,1,1,12)
end
