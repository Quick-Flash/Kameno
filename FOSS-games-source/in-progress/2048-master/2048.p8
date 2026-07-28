
--2048
--by steven traversi
--https://steven.codes

--judge not my code lest thy
--code be judged

function _init()
 reset_game()

 -- set the initial delay
 -- before repeating. 255 means
 -- never repeat.
 poke(0x5f5c, 255)

 title_tile(24,10,46,0)
 title_tile(0,10+27,46,-.1)
 title_tile(48,10+27*2,46,-.2)
 title_tile(72,10+27*3,46,-.3)

 existed=cartdata("straversi_2048")
 if not existed then
  dset(0,0) -- hi score
  dset(1,1) -- music
  dset(2,1) -- sfx
 end
 state="title"
 music_on=dget(1) == 1
 sfx_on=dget(2) == 1
 if (music_on) music(0)

 menuitem(2, "music: "..(music_on and "on" or "off"),
  function()
   music_on = not music_on
   dset(1, music_on and 1 or 0)
   menuitem(nil, "music: "..(music_on and "on" or "off"))
   music(music_on and 0 or -1)
   return true -- don't close
  end
 )
 menuitem(1, "sfx: "..(sfx_on and "on" or "off"),
  function()
   sfx_on = not sfx_on
   dset(2, sfx_on and 1 or 0)
   menuitem(nil, "sfx: "..(sfx_on and "on" or "off"))
   return true -- don't close
  end
 )
end

function _update60()
 if (state=="game") update_game()
 if (state=="title") update_title()
end

function _draw()
 cls()
 if (state=="game") draw_game()
 if (state=="title") draw_title()
 --rect(0,0,127,127,7)
end

function update_game()
 frame+=1
 if frz then
  frz_t += 1/60
  if frz_t > frz_d then
   frz = false
  else
   return
  end
 end
    if btnp(⬆️) then
     if (anim) do_end_turn()
  game:merge_up()
  dir = ⬆️
 elseif btnp(➡️) then
  if (anim) do_end_turn()
  game:rotate_90()
  game:merge_up()
  game:rotate_90()
  game:rotate_90()
  game:rotate_90()
  dir = ➡️
 elseif btnp(⬇️) then
  if (anim) do_end_turn()
  game:rotate_90()
  game:rotate_90()
  game:merge_up()
  game:rotate_90()
  game:rotate_90()
  dir = ⬇️
 elseif btnp(⬅️) then
  if (anim) do_end_turn()
  game:rotate_90()
  game:rotate_90()
  game:rotate_90()
  game:merge_up()
  game:rotate_90()
  dir = ⬅️
 end

 if not anim and
    game:any_changed() then
  anim = true
  anim_t = 0
  game:add_2_or_4(dir)
 end

 if anim then
  -- 1/60 = 60 fps
  anim_t = anim_t + 1/60
 end

 if anim and anim_t >= anim_d then
  do_end_turn()
 end

 if game_over and btnp(❎) then
  reset_game()
 end
 for r in all(ripples) do
  r:update()
 end
 for s in all(scores) do
  s:update()
 end
end

function draw_game()
 if frz then
  game:draw()
  return -- don't draw effects
 end
 for r in all(ripples) do
  r:draw()
 end
 for s in all(scores) do
  s:draw()
 end
 if intensity > 0 then shake() end
 game:draw()
 if game_over then
  draw_game_over()
 end
 print(tot_score, 11,4,7)
 camera() -- resets shake
end

function do_end_turn()
 game:add_doubles()
 anim = false
 merged_ts = game:remove_merged()
 game:reset_loc()
 if (#merged_ts > 0) intensity = 2
 local turn_score = 0
 for m_t in all(merged_tiles) do
  add_ripples(
   m_t.dest.x,
   m_t.dest.y
  )
  turn_score += m_t.val
 end
 if turn_score > 0 then
  tot_score += turn_score
  add(scores,score:new({
    val=turn_score,
    x=11+(#tostr(tot_score))*4,
    y=4
  }))
  if (sfx_on) sfx(34)
  if (tot_score>dget(0)) dset(0,tot_score)
 end
 game:remove_is_new()
 for t in all(merged_ts) do
  if t.val*2 > highest_seen then
   highest_seen = t.val*2
   frz = true
   frz_t = 0
   if (sfx_on) sfx(33)
  end
 end
 if game:no_moves_left() then
  game_over=true
 end
end

function update_title()
 for o in all(title_objs) do o:update() end
 if (btnp(❎)) then
  state="game"
 end
end

function draw_title()
 for o in all(title_objs) do o:draw() end
 local fr = flr(t()*10) % 5
 local c = (fr == 1 or fr == 4) and 6 or 7
 if (fr > 0) then
  print("press ❎ to start", 29, 80, c)
 end
 print("hi score: "..dget(0), 3, 120, 5)
end

function draw_game_over()
 if (flr(t()*2) % 2 == 0) then
  print("press ❎ to restart",26,119,7)
 end
end

function reset_game()
 anim = true -- anim 1st tiles
 anim_d = 0.1 -- duration
 anim_t = 0 -- anin 1st tiles
 intensity = 0
 dir = ⬆️
 ripples = {}
 highest_seen = 8 -- frz on 16
 frz = false
 frz_t = 0
 frz_d = 0.4
 frame = 0 -- will overflow
 tot_score = 0
 scores = {}
 game_over=false

 game:clr()
 game:add_2_or_4(⬆️)
 game:add_2_or_4(⬆️)
end
-->8
game={
 l = 4, -- length
 b = {} -- board
}
tw = 27 -- tile width including 1 gap
ofs = -16 -- offset of tile drawing
function game:clr()
 --self.b = {
 -- tile:new({val=2048,loc={x=4,y=1},dest={x=4,y=1}}),
 -- tile:new({val=2048,loc={x=1,y=2},dest={x=1,y=2}})
 --}
 self.b = {}
end

-- get the tiles at x, y
function game:dest(x, y)
 arr = {}
 for tile in all(self.b) do
  if tile.dest.x == x and
     tile.dest.y == y then
   add(arr, tile)
  end
 end
 return arr
end

function game:draw()
 -- freezing
 if frz then
  for t in all(self.b) do
   if t.val==highest_seen and
      frame%8>3 then
    spr(spr_map[t.val].s,t.dest.x*tw+ofs,t.dest.y*tw+ofs,3,3)
   end
  end
  return
 end
 -- bg
 local bgw=3
 for x=1,self.l do
  for y=1,self.l do
   --spr(64,x*tw+ofs,y*tw+ofs,3,3)
   rect(x*tw+ofs+tw/2-bgw/2-2,
        y*tw+ofs+tw/2-bgw/2-2,
        x*tw+ofs+tw/2+bgw/2-2,
        y*tw+ofs+tw/2+bgw/2-2,
        5)
  end
 end
 -- number tiles
 for t in all(self.b) do
  if t.is_new then
   local sx=spr_map[t.val].sx
   local sy=spr_map[t.val].sy
   sspr(
    sx, -- sprite sheet x
    sy, -- sprite sheet y
    24, -- sprite sheet w
    24, -- sprite sheet h
    tween(t.loc.x*tw+ofs+12,t.dest.x*tw+ofs,anim_t,anim_d),
    tween(t.loc.y*tw+ofs+12,t.dest.y*tw+ofs,anim_t,anim_d),
    tween(10,24,anim_t,anim_d), -- width
    tween(10,24,anim_t,anim_d)  -- height
   )
  else
   local x = tween(
    t.loc.x*tw+ofs,
    t.dest.x*tw+ofs,
    anim_t,
    anim_d
   )
   local y = tween(
    t.loc.y*tw+ofs,
    t.dest.y*tw+ofs,
    anim_t,
    anim_d
   )
   spr(spr_map[t.val].s,x,y,3,3)
  end
 end
end

function game:empties()
 e = {}
 for x=1,self.l do
  for y=1,self.l do
   if #game:dest(x,y) == 0 then
    add(e, {x=x,y=y})
   end
  end
 end
 return e
end

-- whether any tiles have moved,
-- based on loc and dest.
function game:any_changed()
 for t in all(self.b) do
  if t.loc.x != t.dest.x or
     t.loc.y != t.dest.y then
   return true
  end
 end
 return false
end

function game:add_2_or_4(dir)
 e = rnd(game:empties())
 val = rnd({2,2,2,4})
 -- "fly in" start loc
 local lx,ly
 if (dir == ➡️) lx,ly=e.x-4,e.y
 if (dir == ⬇️) lx,ly=e.x,e.y-4
 if (dir == ⬅️) lx,ly=e.x+4,e.y
 if (dir == ⬆️) lx,ly=e.x,e.y+4
 new_tile = tile:new({
  val = val,
  loc = { x=lx, y=ly },
  dest = { x=e.x, y=e.y },
  is_new = true
 })
 add(self.b, new_tile)
 return val
end

-- set all tile dest = loc
function game:reset_dest()
 for t in all(self.b) do
  t.dest = {x=t.loc.x,y=t.loc.y}
 end
end

-- set all tile loc = dest
function game:reset_loc()
 for t in all(self.b) do
  t.loc={x=t.dest.x,y=t.dest.y}
 end
end

function game:remove_is_new()
 for t in all(self.b) do
  t.is_new = false
 end
end

-- find pairs of merged tiles
-- sharing a dest and add a new
-- doubled tile at each dest
function game:add_doubles()
 doubles = {}
 for x=1,self.l do
  for y=1,self.l do
   tiles = self:dest(x,y)
   if #tiles > 1 then
    local t = tiles[1]
    add(doubles, tile:new({
     val=t.val*2,
     dest={x=t.dest.x,y=t.dest.y},
     loc={x=t.dest.x,y=t.dest.y}
    }))
   end
  end
 end
 for d in all(doubles) do
  add(self.b, d)
 end
end

-- remove all tiles marked
-- as merged.
-- returns merged tiles.
function game:remove_merged()
 new_b = {}
 merged_tiles = {}
 for t in all(self.b) do
  if t.merged then
   add(merged_tiles, t)
  else
   add(new_b, t)
  end
 end
 self.b = new_b
 return merged_tiles
end

function game:no_moves_left()
 for x=1,self.l do
  for y=1,self.l do
   local tile = self:dest(x,y)[1]
   if (not tile) return false
   if x!=self.l then
    local tile_r = self:dest(x+1,y)[1]
    if (not tile_r or tile.val == tile_r.val) return false
   end
   if y!=self.l then
    local tile_d = self:dest(x,y+1)[1]
    if (not tile_d or tile.val == tile_d.val) return false
   end
  end
 end
 return true
end

function game:print_b()
 pq("board:")
 for t in all(self.b) do
  pq(
   "val:", t.val,
   "loc:", t.loc,
   "dest:", t.dest,
   "merged:", t.merged
  )
 end
end

function game:rotate_90()
 for t in all(self.b) do
  t.loc.x,t.loc.y = t.loc.y,self.l+1-t.loc.x
  t.dest.x,t.dest.y = t.dest.y,self.l+1-t.dest.x
 end
end

function game:merge_up()
 self:reset_dest()
 for x=1,self.l do
  move_up(x)
  join_up(x)
  move_up(x)
 end
 --self:add_doubles()
end

spr_map={
 [2]={s=67,sx=24,sy=32},
 [4]={s=70,sx=48,sy=32},
 [8]={s=73,sx=72,sy=32},
 [16]={s=76,sx=96,sy=32},
 [32]={s=128,sx=0,sy=64},
 [64]={s=131,sx=24,sy=64},
 [128]={s=134,sx=48,sy=64},
 [256]={s=137,sx=72,sy=64},
 [512]={s=140,sx=96,sy=64},
 [1024]={s=192,sx=0,sy=96},
 [2048]={s=195,sx=24,sy=96},
 [4096]={s=198,sx=48,sy=96}
}
-->8
-- tile, ripple, score

--
-- tile
--
tile = {
       val = 2,
    loc = {},
   dest = {},
 merged = false,
 is_new = false
}

function tile:new(obj)
    -- if obj isn't passed,
    -- create empty object table
    obj = obj or {}

    -- any key not found in obj,
    -- look for it in prototype
    -- (this tile table)
    setmetatable(obj, {__index = self})

    return obj
end

--
-- ripple
--
ripple = {
        x = 0,
        y = 0,
     size = 10,
 max_size = 45,
        c = 12 -- cyan
}
function ripple:new(obj)
    -- if obj isn't passed,
    -- create empty object table
    obj = obj or {}

    -- any key not found in obj,
    -- look for it in prototype
    -- (this tile table)
    setmetatable(obj, {__index = self})

    return obj
end

function ripple:draw()
 rrect(
  self.x*tw+ofs-self.size/2+12,
  self.y*tw+ofs-self.size/2+12,
  self.size,
  self.size,
  2,
  self.c -- cyan
 )
end

function ripple:update()
 local r = self.size/self.max_size
 self.size+=10/(r+1)^4
 if self.size > self.max_size then
  del(ripples, self)
 end
end

function add_ripples(x, y)
 add(ripples, ripple:new({
  x=x,
  y=y,
  size=24,
  max_size=38,
  c=7
 }))
 add(ripples, ripple:new({
  x=x,
  y=y,
  size=1,
  max_size=38,
  c=pget(
   x*tw+ofs,
   y*tw+ofs+5
  )
 }))
end

--
-- score
--
score = {
      val = 0,
        x = 0,
        y = 0,
        t = 0, -- timer
        d = 25, -- duration
        c = 12 -- color
}
function score:new(obj)
    -- if obj isn't passed,
    -- create empty object table
    obj = obj or {}

    -- any key not found in obj,
    -- look for it in prototype
    -- (this tile table)
    setmetatable(obj, {__index = self})

    return obj
end
function score:update()
 self.t += 1
 if self.t % (self.d\2) == 0 then
  self.y -= 1
 end
 -- 1/3 lifespan
 if self.t == self.d\3 then
  self.c = 6
 end
 -- 2/3 lifespan
 if self.t == self.d\3*2 then
  self.c = 5
 end
 if self.t > self.d then
  del(scores, self)
 end
end
function score:draw()
 print("+"..self.val, self.x, self.y, self.c)
end
-->8
-- merge ops

-- moves all tile dests up in
-- col x up.
function move_up(x)
 for d=2,game.l do
  tiles = game:dest(x,d)
  for u=d-1,1,-1 do
   target = game:dest(x,u)[1]
   -- hit another tile
   if target != nil then
    for t in all(tiles) do
     t.dest = {x=x,y=u+1}
    end
    break
   end
   -- hit the top
   if target == nil and
      u == 1 then
    for t in all(tiles) do
     t.dest = {x=x,y=u}
    end
    break
   end
  end
 end
end

-- joins all tile dests up in
-- col x.
function join_up(x)
 for d=2,game.l do
  local t = game:dest(x,d)[1]
  target = game:dest(x,d-1)[1]
  if t != nil and
     target != nil and
     t.val == target.val then
   t.dest = {
    x=target.dest.x,
    y=target.dest.y
   }
   t.merged = true
   target.merged = true
  end
 end
end
-->8
-- anim

function tween(a,b,t,d)
 local alpha = min(t/d, 1)
 return a + (b - a) * alpha
end

function shake()
 local shake_x=rnd(intensity) - (intensity /2)
 local shake_y=rnd(intensity) - (intensity /2)
 if (dir == ⬆️) shake_y += 1
 if (dir == ➡️) shake_x -= 1
 if (dir == ⬇️) shake_y -= 1
 if (dir == ⬅️) shake_x += 1


 camera( shake_x, shake_y )

 --ease and return to normal
 intensity *= .7
 if intensity < .3 then intensity = 0 end
end
-->8
--title screen

tf=t
title_objs={}
function title_tile(sx,dx,dy,delta)
 add(title_objs,{
  sx=sx,
  dx=dx,
  dy=dy,
  delta=delta,
  update=function(o)
  end,
  draw=function(o)
   local xd=min(0,10*sin(tf()+delta)+8)
   sspr(
    sx,32,
    24,24,
    o.dx-xd,
    o.dy,
    24,
    24
   )
  end
 })
end

-->8
-- pq by pancelor: lexaloffle.com/bbs/?tid=42367
function pq(...)printh(qq(...))return...end
function qq(...)local r=""for i=1,select("#",...)do r..=_q(select(i,...),4).." "end return r end
function _q(t,d)if(type(t)~="table"or d<=0)return tostr(t)
local r="{"for k,v in next,t do r..=tostr(k).."=".._q(v,d-1)..","end return r.."}"end
