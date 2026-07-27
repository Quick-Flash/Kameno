
-- freezing knights
-- by tinyevilwizard
-- music by ohcurtains
-- ohcurtains intro (code and sprites) by ohcurtains
load_mode,version=2,"V1.2.0"  --1 for .p8 files, 2 for BBS cart ID
f,t,potion_char,money_char=false,true,"\^:3e1c3a3e3e000000","\^:1c323a3e1c000000"

menuitem(1,"main menu",function() load_cart"start" end)

function load_cart(cart_name)
  load((load_mode==2 and "#freezing_knights_" or "")..cart_name)
end

function is_present(s)
  return (s and #s>0)
end

function set_ply_colors(ply_pal)
  pal{1,ply_pal.mouth,ply_pal.eyes,4,5,6,7,ply_pal.details,9,10,2,ply_pal.armor,13,ply_pal.skin_sdw,ply_pal.skin}
end

function sort(tb,fn)
  for i=2,#tb do
    local j=i
    while j>=2 and fn(tb[j],tb[j-1]) do
      local k=tb[j]
      tb[j]=tb[j-1]
      tb[j-1]=k
      j-=1
    end
  end
end

function clone(tb)
  local t2={}
  for k,v in next,tb do t2[k]=v end
  return t2
end

function merge(t1,t2,t3)
  local result=clone(t1)
  for i in all(t2) do
    add(result,i)
  end
  for i in all(t3) do
    add(result,i)
  end
  return result
end

function set_vals(tb,str)
  for tt in all(s_split(str)) do
    tb[tt[1]]=tt[2]
  end
end

function multi_add(tb,vals)
  for v in all(vals) do
    add(tb,v)
  end
end

function new_pos(x,y)
  return {x=x,y=y}
end

function pos_clone(pos,x_offset,y_offset)
  return new_pos(pos.x+(x_offset or 0),pos.y+(y_offset or 0))
end

function parse_pos(s)
  local tb=split(s)
  return new_pos(tb[1],tb[2])
end

function is_same_pos(pos1,pos2)
  return (pos1.x==pos2.x and pos1.y==pos2.y)
end

function mv(obj,coo,spd)
  local obj_pos=obj.pos
  local x1,x2,y1,y2=obj_pos.x,coo.x,obj_pos.y,coo.y
  local dx,dy=x2-x1,y2-y1
  local ang,spd_val=atan2(dx,dy),type(spd)=="function" and spd() or spd
  local vx,vy=spd_val*cos(ang),spd_val*sin(ang)
  obj_pos.x=abs(dx)<=abs(vx) and x2 or obj_pos.x+vx
  obj_pos.y=abs(dy)<=abs(vy) and y2 or obj_pos.y+vy
  return is_same_pos(obj_pos,coo)
end

function mv_ang(obj,ang,spd)
  local spd_val=type(spd)=="function" and spd() or spd
  obj.pos.x+=spd_val*cos(ang)
  obj.pos.y+=spd_val*sin(ang)
end

function ang_to(obj,coo)
  return atan2(coo.x-obj.pos.x,coo.y-obj.pos.y)
end

--"[1]=max_spd,[2]=start_spd,[3]=acl"
function new_spd(str)
  local data=s_split(str)
  local max_spd,spd,acl=rnd(data[1]),rnd(data[2]),rnd(data[3])
  return function()
    spd=min(spd+acl,max_spd)
    return spd
  end
end

function sdw(x,y,w)
  w=w or 8
  x_mod=w/2
  ovalfill(x-x_mod+1,y-2,x-x_mod+w-1,y,6)
end

function f_num(n,hundreds)
  local prefix=""
  if (hundreds) return n<10 and "00"..n or n<100 and "0"..n or n
  return n<10 and "0"..n or n
end

function sm_tb(x,y,x2,c,tx,txc)
  pal(1,c)
  pal(5,0)
  sspr(88,24,3,8,x,y)
  sspr(90,24,1,8,x+3,y,x2-x-6,8)
  sspr(88,24,3,8,x2-3,y,3,8,t)
  pal()
  if (tx) ? tx,x+3,y+1,txc and txc or 7
end

function b_print(text,x,y,c,c_b)
  for i=-1,1 do
    for j=-1,1 do
      ? text,x+i,y+j,c_b
    end
  end
  ? text,x,y,c
end

function s_split(s)
  local st={}
  for tb in all(split(s,"|")) do
    add(st,split(tb))
  end
  return st
end

delayed_events={}
function new_delayed_event(time,event)
  add(delayed_events,{t=time,event=event})
end
function update_delayed_events()
  for e in all(delayed_events) do
    e.t-=1
    if e.t<=0 then
      e.event()
      del(delayed_events,e)
    end
  end
end

shake_dur=0
function shake(dur)
  shake_dur=dur or 2
end
function update_shake()
  camera()
  if shake_dur>0 then
    camera(rnd(split"-1,0,1"),rnd(split"-1,0,1"))
  end
  shake_dur=max(0,shake_dur-1)
end

-- fade_step,fading_dir,fading_wait=0,0,0
function fade_in(wait,ended_event)
  fading_dir,fade_step,fading_wait,on_fading_out_ended,on_fading_in_ended=-1,3,wait or 40,nil,ended_event
end
function fade_out(wait,ended_event)
  fading_dir,fade_step,fading_wait,on_fading_out_ended,on_fading_in_ended=1,0,wait or 120,ended_event,nil
end
function process_fade()
  if fade_step==0 then
    pal()
    if on_fading_in_ended then
      on_fading_in_ended()
      on_fading_in_ended=nil
    end
  elseif fade_step==1 then
    pal(split"1,2,3,4,5,6,7,13,8,9,3,13,13,13,13",1)
  elseif fade_step==2 then
    pal(split"0,0,0,2,0,5,5,1,2,2,1,1,1,2,1",1)
  elseif fade_step>=3 then
    pal(split"0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",1)
    if fade_step>3 and on_fading_out_ended then
      on_fading_out_ended()
      on_fading_out_ended=nil
    end
  else
    return
  end
  if fading_wait<=0 then
    fading_wait=10
    fade_step+=fading_dir
  else
    fading_wait-=1
  end
end


function center_print(t,y,c,symbol_count)
  sc=symbol_count or 0
  ? t,64-sc*2-#t*4/2,y,c
end

function t_split(s)
  local result={}
  for t in all(split(s,"|")) do
    st=split(t)
    result[st[1]]=st[2]
  end
  return result
end


function new_bgr(gradient_y,col1,col2)
  local cols,data={col1,col2},s_split"1,0b0000010000000000|1,0b1000000101000000|1,0b0100101001000000|1,0b0010011100100000|2,0b0101111001011011|1,0b1011010111100101|2,0b0000001001110010|2,0b0000010010100100|2,0b0000100000010100|2,0b0000000001000000"
  return {
    draw=function(self)
      local y=gradient_y
      rectfill(0,0,128,y,cols[1])
      for l in all(data) do
        fillp(l[2])
        rectfill(0,y,128,y+3,cols[l[1]])
        y+=4
      end
      fillp()
      rectfill(0,y,128,128,cols[2])
      pal(6,0)
      for coo in all(s_split "-23,22|0,20|30,18|50,22|56,24|73,26|104,24") do
        local mx,my=coo[1],coo[2]
        spr(96,mx,my,4,4)
        rectfill(mx,my+16,mx+32,my+32,0)
      end
      spr(116,112,6)
      pal()
      rectfill(0,50,128,80,0)
    end
  }
end


cartdata("tinyevilwizard_freezing_knights_v0_2_0")

function dget_or_default(mem_id,default)
  return dget(mem_id) != 0 and dget(mem_id) or default
end

function dget_to_table(str)
  vals,res=s_split(str),{}
  for v in all(vals) do
    res[v[1]]=dget(v[2])
  end
  return res
end

-- setup saved settings
player1_controller,player2_controller=0,dget"17"
btns_lbls={[4]="🅾️",[5]="❎"}
confirm_btn,cancel_btn=dget_or_default(14,4),dget_or_default(15,5)
confirm_btn_lbl,cancel_btn_lbl=btns_lbls[confirm_btn],btns_lbls[cancel_btn]


levels={}
unordered_levels={}
function add_level(id,next_ids,type,x,y,enm_ids,cart,map_x,map_y,chars_reversed,corruption_y_base,cleared_exceptions_ids)
  levels[id]={
    id=id,
    next_ids=next_ids,
    type=type,
    x=x,
    y=y,
    enm_ids=enm_ids,
    cart=cart,
    map_x=map_x,
    map_y=map_y,
    chars_reversed=chars_reversed,
    corruption_y_base=corruption_y_base,
    cleared_exceptions_ids=cleared_exceptions_ids
  }
  add(unordered_levels,levels[id])
end

local type_rest=0
local type_battle=1
local type_boss=2
local type_final_boss=3

function load_level(l)
  dset(26,l.map_x)
  dset(27,l.map_y)
  if (l.enm_ids) then
    dset(20,l.enm_ids[1])
    dset(21,l.enm_ids[2])
    dset(22,l.enm_ids[3])
    dset(23,l.enm_ids[4])
    dset(24,l.enm_ids[5])
    dset(25,l.enm_ids[6])
  end
  if (l.type==type_rest) dset(19,l.id)
  dset(18,l.id)
  load_cart(l.cart)
end

local road1_1=10
local road1_2=20
local road1_3=30

local road2a_1=40
local road2a_2=50
local road2b_1=60
local road2b_2=70
local road2_3=80
local road2_4=90

local road3_1=100
local road3_2=110
local road3_3=120
local road3_4=130

local road4_1=140
local road4_2=150

local road5_1=160
local road5_2=170
local road5_3=180
local road5_4=190
local road5_5=200
local road5_6=210
local road5_7=220
local road5_8=230

local road6a_1=240
local road6a_2=250
local road6a_3=260
local road6a_4=270
local road6b_1=280
local road6b_2=290
local road6b_3=300
local road6b_4=310
local road6b_5=320
local road6b_6=330

local road7_1=340
local road7_2=350
local road7_3=360
local road7_4=370

local cart_rest="rest"
local cart_battle_main1="battle1"
local cart_battle_main2="battle2"
local cart_battle_special="battle3"
local cart_battle_boss1="boss1"
local cart_battle_boss2="boss2"
local cart_battle_boss3="boss3"
local cart_battle_boss4="boss4"
local cart_battle_boss5="boss5"
local cart_battle_boss6="boss6"
local cart_battle_boss7="boss7"

add_level(0,{road1_1},type_rest,-20,14,nil,nil,0,0) -- Out of bound fake level, not selectable

add_level(road1_1,{road1_2},type_battle,1,14,{50,52},cart_battle_special,0,0,f,nil)
add_level(road1_2,{road1_3},type_battle,3,14,{51,51,51},cart_battle_special,1,0,f,nil)
add_level(road1_3,{road2a_1,road2b_1},type_rest,5,14,nil,cart_rest,0,0,f,nil)

add_level(road2a_1,{road2a_2},type_battle,8,12,{10,30,30},cart_battle_main1,2,0,f)
add_level(road2a_2,{road2_3},type_battle,10,12,{10,30,30,11},cart_battle_main1,3,0,f)
add_level(road2b_1,{road2b_2},type_battle,8,14,{30,10,10},cart_battle_main1,2,0,f,nil,{road2a_1,road2a_2})
add_level(road2b_2,{road2_3},type_battle,10,14,{30,10,10,11},cart_battle_main1,3,0,f,nil,{road2a_1,road2a_2})
add_level(road2_3,{road2_4},type_boss,12,13,{10,11,11,100},cart_battle_boss1,0,0,f)
add_level(road2_4,{road3_1},type_rest,14,13,nil,cart_rest,1,0,f)

add_level(road3_1,{road3_2},type_battle,14,10,{10,30,30,20},cart_battle_main1,4,0,f)
add_level(road3_2,{road3_3},type_battle,12,10,{30,10,10,30,20,20},cart_battle_main1,5,0,f)
add_level(road3_3,{road3_4},type_battle,10,10,{20,20,20,10,11,11},cart_battle_main1,6,0,f)
add_level(road3_4,{road4_1,road5_1},type_boss,8,10,{20,20,20,200},cart_battle_boss2,0,0,f)

add_level(road4_1,{road4_2,road5_5},type_battle,3,9,{60,40,40},cart_battle_main2,7,0,t,116)
add_level(road4_2,{road6b_1},type_battle,5,7,{70},cart_battle_special,9,0,t,112)

add_level(road5_1,{road5_2},type_rest,5,11,nil,cart_rest,2,0,t,nil,{road4_1,road4_2})
add_level(road5_2,{road5_3},type_battle,3,11,{20,40,40},cart_battle_main2,7,0,t,nil,{road4_1,road4_2})
add_level(road5_3,{road5_4},type_battle,1,11,{60,40,40},cart_battle_main2,9,0,t,124,{road4_1,road4_2})
add_level(road5_4,{road5_5},type_battle,1,9,{40,60,60},cart_battle_main2,8,0,t,120,{road4_1,road4_2})
add_level(road5_5,{road5_6},type_battle,1,7,{60,40,40,21},cart_battle_main2,10,0,t,116,{road4_2})
add_level(road5_6,{road5_7},type_boss,1,5,{300},cart_battle_boss3,0,0,f,112,{road4_2})
add_level(road5_7,{road5_8},type_rest,3,5,nil,cart_rest,3,0,t,108,{road4_1,road4_2})
add_level(road5_8,{road6a_1,road6b_1},type_battle,5,4,{12,31,31,21},cart_battle_main1,11,0,f,104,{road4_1,road4_2})

add_level(road6a_1,{road6a_2},type_battle,7,2,{12,12,12,13,13,13},cart_battle_main1,0,1,f,96,{})
add_level(road6a_2,{road6a_3},type_battle,9,2,{41,41,41,61},cart_battle_main2,1,1,f,88,{})
add_level(road6a_3,{road6a_4},type_battle,9,4,{41,21,21,21},cart_battle_main2,2,1,f,80,{})
add_level(road6a_4,{road7_1},type_battle,9,6,{41,61,61,41,21,21},cart_battle_main2,3,1,f,72,{})

add_level(road6b_1,{road6b_2},type_battle,7,6,{31,12,12,13},cart_battle_main1,0,1,f,100,{road6a_1,road6a_2,road6a_3,road6a_4})
add_level(road6b_2,{road6b_3},type_battle,8,8,{41,61,61},cart_battle_main2,1,1,t,96,{road6a_1,road6a_2,road6a_3,road6a_4})
add_level(road6b_3,{road6b_4},type_battle,10,8,{12,31,31,21,13,13},cart_battle_main1,2,1,t,88,{road6a_1,road6a_2,road6a_3,road6a_4})
add_level(road6b_4,{road6b_5},type_battle,12,8,{61,61,61,41},cart_battle_main2,3,1,t,80,{road6a_1,road6a_2,road6a_3,road6a_4})
add_level(road6b_5,{road6b_6},type_battle,14,8,{31,12,12,13,21,21},cart_battle_main1,4,1,t,72,{road6a_1,road6a_2,road6a_3,road6a_4})
add_level(road6b_6,{road7_1},type_boss,13,6,{21,21,21,201},cart_battle_boss4,0,0,f,64,{road6a_1,road6a_2,road6a_3,road6a_4})

add_level(road7_1,{road7_2},type_rest,11,6,nil,cart_rest,4,0,t,60,{})
add_level(road7_2,{road7_3},type_boss,11,4,{12,12,12,101,13,13},cart_battle_boss5,0,0,t,52,{})
add_level(road7_3,{road7_4},type_boss,11,2,{301},cart_battle_boss6,0,0,t,30,{})
add_level(road7_4,{road1_1},type_final_boss,13,2,{400},cart_battle_boss7,0,0,f,nil,{})


function new_snow_controller()
  local flakes={}
  for i=1,50 do
    add(flakes,new_snow_flake(rnd"0.75"+0.25,rnd(split"13,6,6,7,7,7,7,7,7,7,7,7,7,7")))
  end
  return {
    update=function()
      for f in all(flakes) do f:update(0.25) end
    end,
    draw=function()
      for f in all(flakes) do f:draw() end
    end
  }
end

function new_snow_flake(spd,col)
  local pos,x_mov=new_pos(rnd"200"-50,rnd"140"-15),0
  return {
    update=function(self,wind)
      x_mov+=rnd(split"-0.05,0,0,0,0,0,0.05")
      pos.y+=spd
      pos.x+=wind+x_mov
      if (pos.y>130) pos,x_mov=new_pos(rnd"200"-50,-4),0
    end,
    draw=function()
      pset(pos.x,pos.y,col)
    end
  }
end


new_btn_prompt=function(text,pos,col)
  local anim_timer=0
  return {
    pos=pos,
    draw=function(self)
      spr(0,self.pos.x,self.pos.y+1)
      ? text,self.pos.x,self.pos.y+(anim_timer>50 and 1 or 0),col
      anim_timer=(anim_timer+1)%70
    end,
  }
end



function new_menu(items,player,on_cancel,default,draw_hint)
  return {
    items=items,
    index=default or 1,
    player=player,
    on_cancel=on_cancel,
    draw_hint=draw_hint,
    update=function(self)
      local player=self.player
      if btnp(3,player) or (btnp(1,player) and not self.items[self.index].on_right) then
        self.index+=1
        if (self.index>#(self.items)) self.index=1
        sfx"54"
      elseif btnp(2,player) or (btnp(0,player) and not self.items[self.index].on_left) then
        self.index-=1
        if (self.index<=0) self.index=#(self.items)
        sfx"54"
      end

      self.hint=self.items[self.index].hint

      if btnp(confirm_btn,player) then
        on_confirm=self.items[self.index].on_confirm
        if on_confirm then
          on_confirm(self)
          sfx"56"
        end
      elseif btnp(0,player) then
        on_left=self.items[self.index].on_left
        if on_left then
          on_left(self)
          sfx"54"
        end
      elseif btnp(1,player) then
        on_right=self.items[self.index].on_right
        if on_right then
          on_right(self)
          sfx"54"
        end
      elseif btnp(cancel_btn,player) then
        if self.on_cancel then
          self:on_cancel()
          sfx"55"
        end
      end
    end,
    draw=function(self)
      for k,i in next,self.items do i:draw(k==self.index) end
      if (self.draw_hint) self:draw_hint()
    end,
    select_last=function(self)
      self.index=#self.items
    end
  }
end


intro1={
  done=f,
  time=0,
  end_time=430,
  draw=function(self)
    cls(0)
    spr(128,32,24,8,8)
    ? "TINYEVILWIZARD",36,90,13
  end,
  update=function(self)
    if btnp(4,0) or btnp(5,0) or btnp(4,1) or btnp(5,1) then
      self.done=t
      intro2.done=t
      intro3.done=t
    end
    self.time+=1
    if self.time==self.end_time then
      fade_out(1,function()
        fade_in(70)
        self.done=t
      end)
    end
  end
}


-- Code by OhCurtains ---------------------
function fadeintext(str,x,y,fsf)
  local colors={1,13,13,6,7}
  local colidx=flr(fsf/6)+1
  if colidx>#colors then colidx=#colors end
  local col=colors[colidx]
  print(str,x,y,col)
end
-- End - Code by OhCurtains ---------------

intro2={
  done=f,
  time=-60,
  end_time=330,
  draw=function(self)
    cls(1)

    -- Code by OhCurtains ---------------------
    local offset=self.time*3
    if offset>148 then offset=148 end

    rectfill(0,0,128,128,1)

    spr(202,56,60,2,2)

    spr(234,56-offset/8,58,2,2)
    spr(234,56+offset/8,58,2,2,true)
    rectfill(32,48,48,80,1)
    rectfill(80,48,112,80,1)

    spr(204,48,48,4,4)

    fadeintext(" mUSIC BY\noHcURTAINS",44,84,self.time-20)

    rect(47,47,80,80,7)
    -- End - Code by OhCurtains ---------------
  end,
  update=function(self)
    if btnp(4,0) or btnp(5,0) or btnp(4,1) or btnp(5,1) then
      self.done=t
      intro3.done=t
    end
    self.time+=1
    if self.time==self.end_time then
      fade_out(1,function()
        fade_in(70)
        self.done=t
      end)
    end
  end
}


intro3={
  done=f,
  time=0,
  end_time=430,
  draw=function(self)
    cls(0)
    local y=40
    center_print("fEEDBACK | tESTING",y,7)
    line(20,y+7,108,y+7,7)

    y+=12
    center_print("aRTHURIA",y,13)
    y+=9
    center_print("pARTYBIRD",y,13)
    y+=9
    center_print("oHcURTAINS",y,13)
    y+=9
    center_print("sMELLYfISHsTIKS",y,13)
    y+=9
    center_print("PARAk00pa",y,13)
  end,
  update=function(self)
    if btnp(4,0) or btnp(5,0) or btnp(4,1) or btnp(5,1) then
      self.done=t
    end
    self.time+=1
    if self.time==self.end_time then
      fade_out(1,function()
        fade_in(70)
        self.done=t
      end)
    end
  end
}


mode_lbl="1 player"
start_menu_active=t
start_menu_input_enabled=t
title_screen_done=f
potions_count=10
difficulty_mode=0

function set_mode()
  mode_lbl=player2_controller==1 and "2 players" or "1 player"
end

function swap_p2_controller()
  player2_controller=(player2_controller+1)%2
  save_settings()
end

function swap_confirm_btn()
  local tmp_btn,tmp_btn_lbl=confirm_btn,confirm_btn_lbl
  confirm_btn,confirm_btn_lbl=cancel_btn,cancel_btn_lbl
  cancel_btn,cancel_btn_lbl=tmp_btn,tmp_btn_lbl
  save_settings()
end

function save_settings()
  dset(17,player2_controller)
  dset(14,confirm_btn)
  dset(15,cancel_btn)
end

start_menu_items={
  {
    on_left=function()
      swap_p2_controller()
      set_mode()
    end,
    on_right=function()
      swap_p2_controller()
      set_mode()
    end,
     --on_confirm=function(self)
     --  self:select_last()
     --end,
    draw=function(self,active)
      if active then
        center_print("⬅️ mode: "..mode_lbl.." ➡️",81,7,2)
      else
        center_print("mode: "..mode_lbl,81,13)
      end
    end
  },
  {
    on_left=function()
      swap_confirm_btn()
    end,
    on_right=function()
      swap_confirm_btn()
    end,
     --on_confirm=function(self)
     --  self:select_last()
     --end,
    draw=function(self,active)
      if active then
        center_print("⬅️ confirm/cancel: "..confirm_btn_lbl.."/"..cancel_btn_lbl.." ➡️",93,7,2)
      else
        center_print("confirm/cancel: "..confirm_btn_lbl.."/"..cancel_btn_lbl,93,13)
      end
    end
  }
}

if dget"19"!=0 then
  add(start_menu_items,
    {
      on_left=function() end,
      on_right=function() end,
      on_confirm=function(self)
        continue_game()
      end,
      draw=function(self,active)
        if active then
          center_print(" continue game ",105,7)
        else
          center_print("continue game",105,12)
        end
      end
    }
  )
end

add(start_menu_items,
  {
    on_left=function() end,
    on_right=function() end,
    on_confirm=function(self)
      new_new_game_menu()
    end,
    draw=function(self,active)
      if active then
        center_print(" new game ",117,7)
      else
        center_print("new game",117,12)
      end
    end
  }
)

function new_start_menu()
  start_menu_menu=new_menu(
    start_menu_items,
    player1_controller,
    function()
      title_screen_done=f
    end,
    3
  )
end

new_start_menu()

new_game_menu_items={
  {
    on_left=function() end,
    on_right=function() end,
    on_confirm=function(self)
      potions_count=10
      difficulty_mode=0
      fade_out(10,function()
        new_pal_active=t
        start_menu_input_enabled=f
        start_menu_active=f
        fade_in(10)
      end)
    end,
    draw=function(self,active)
      if active then
        center_print(" new game - normal ",85,7)
      else
        center_print("new game - normal",85,12)
      end
      center_print("rECOMMENDED FOR NEW PLAYERS",95,6)
    end
  },
  {
    on_left=function() end,
    on_right=function() end,
    on_confirm=function(self)
      potions_count=5
      difficulty_mode=1
      fade_out(10,function()
        new_pal_active=t
        start_menu_input_enabled=f
        start_menu_active=f
        fade_in(10)
      end)
    end,
    draw=function(self,active)
      if active then
        center_print(" new game - hard ",107,7)
      else
        center_print("new game - hard",107,12)
      end
      center_print("lESS hp, POTIONS AND MONEY",117,6)
    end
  }
}

function new_new_game_menu()
  start_menu_menu=new_menu(
    new_game_menu_items,
    player1_controller,
    function()
      new_start_menu()
    end
  )
end

update_start_menu=function()
  if (not start_menu_input_enabled) return
  if title_screen_done then
    start_menu_menu:update()
  else
    if btnp(4) or btnp(5) then
      sfx"56"
      title_screen_done=t
    end
  end
end

draw_start_menu=function()
  if (not start_menu_active) return
  rectfill(0,50,128,128,0)
  snow_con:draw()
  spr(68,17,35,12,2)
  line(17,53,110,53,7)
  spr(101,23,56,11,2)
--  spr(4,36,51)
--  pal({[12]=8,[15]=4,[14]=2,[8]=12,[3]=9})
--  spr(4,81,51,1,1,t)
--  pal()
  if title_screen_done then
    start_menu_menu:draw()
  else
    center_print("🅾️/❎",83,6,2)
    center_print("press any to continue",93,6)
    center_print("TINYEVILWIZARD",112,13)
    center_print("mUSIC BY oHcURTAINS",119,13)
    ? version,2,2,1
  end
end

function new_save_file()
  dset(16,difficulty_mode)

  dset(18,0)
  dset(19,0)

  dset(56,10)
  dset(57,10)

  dset(58,0)
  dset(59,potions_count)
  dset(60,potions_count)

  dset(28,1)
  dset(29,0)
  dset(30,0)
  dset(31,0)
  dset(32,0)
  dset(33,0)
  dset(34,0)
  dset(35,0)
  dset(36,0)
  dset(37,0)
  dset(38,1)
  dset(39,0)
  dset(40,1)
  dset(41,0)

  dset(42,0)
  dset(43,0)
  dset(44,0)
  dset(45,0)
  dset(46,1)
  dset(47,0)
  dset(48,0)
  dset(49,0)
  dset(50,0)
  dset(51,0)
  dset(52,1)
  dset(53,0)
  dset(54,1)
  dset(55,0)
end

function start_new_game()
  music(-1,1000)
  fade_out(10,function()
    new_save_file()
    save_palettes()
    load_cart"map"
  end)
end

function continue_game()
  music(-1,1000)
  fade_out(10,function()
    dset(58,dget"61")
    dset(59,dget"62")
    load_level(levels[dget"19"])
  end)
end


new_pal_active=f

pals={
  {armor=12,armor_dark=1,details=8,skin=15,skin_sdw=14,eyes=3,mouth=2},
  {armor=8,armor_dark=2,details=12,skin=4,skin_sdw=2,eyes=9,mouth=14}
}
pal_active_player=1

pal_idxs={{armor=0,skin=0,eyes=0,details=0},{armor=1,skin=1,eyes=1,details=1}}
armor_colors={{armor=12,armor_dark=1},{armor=8,armor_dark=2},{armor=9,armor_dark=2},{armor=3,armor_dark=1},{armor=14,armor_dark=2},{armor=4,armor_dark=2},{armor=2,armor_dark=1},{armor=5,armor_dark=0}} --,{armor=11,armor_dark=3},{armor=5,armor_dark=0},{armor=0,armor_dark=5}}
skin_colors={{skin=15,skin_sdw=14,mouth=2},{skin=4,skin_sdw=2,mouth=8},{skin=14,skin_sdw=2,mouth=8},{skin=6,skin_sdw=13,mouth=2},{skin=13,skin_sdw=2,mouth=8},{skin=11,skin_sdw=3,mouth=2},{skin=12,skin_sdw=13,mouth=2},{skin=0,skin_sdw=0,mouth=2}}
eye_colors={{eyes=3},{eyes=9},{eyes=12},{eyes=5},{eyes=6},{eyes=13},{eyes=14},{eyes=2},{eyes=11},{eyes=4},{eyes=15},{eyes=8}}
details_colors={{details=8},{details=12},{details=13},{details=9},{details=3},{details=11},{details=14},{details=2},{details=4},{details=15},{details=0}}


active_item_idx=1
items=split "armor,skin,eyes,details,continue"

snow_controller=new_snow_controller()

knight_lbls={"knight a","knight b"}

pal_menu=nil

function save_palettes()
  dset(0,pals[1].armor)
  dset(1,pals[1].armor_dark)
  dset(2,pals[1].skin)
  dset(3,pals[1].skin_sdw)
  dset(4,pals[1].eyes)
  dset(5,pals[1].mouth)
  dset(6,pals[1].details)
  dset(7,pals[2].armor)
  dset(8,pals[2].armor_dark)
  dset(9,pals[2].skin)
  dset(10,pals[2].skin_sdw)
  dset(11,pals[2].eyes)
  dset(12,pals[2].mouth)
  dset(13,pals[2].details)
end

function select_last_pal_menu_index()
  pal_menu:select_last()
end

pal_armor_menu_item={
  on_left=function()
    pal_idxs[pal_active_player]["armor"]-=1
    update_colors()
  end,
  on_right=function()
    pal_idxs[pal_active_player]["armor"]+=1
    update_colors()
  end,
  on_confirm=function(self)
    self:select_last()
  end,
  draw=function(self,active)
    if active then
      center_print("⬅️ armor ➡️",65,pals[1].armor==pals[2].armor and 8 or 7,2)
    else
      center_print("armor",65,pals[1].armor==pals[2].armor and 2 or 13)
    end
  end
}

pal_skin_menu_item={
  on_left=function()
    pal_idxs[pal_active_player]["skin"]-=1
    update_colors()
  end,
  on_right=function()
    pal_idxs[pal_active_player]["skin"]+=1
    update_colors()
  end,
  on_confirm=function(self)
    self:select_last()
  end,
  draw=function(self,active)
    if active then
      center_print("⬅️ skin ➡️",75,7,2)
    else
      center_print("skin",75,13)
    end
  end
}

pal_eyes_menu_item={
  on_left=function()
    pal_idxs[pal_active_player]["eyes"]-=1
    update_colors()
  end,
  on_right=function()
    pal_idxs[pal_active_player]["eyes"]+=1
    update_colors()
  end,
  on_confirm=function(self)
    self:select_last()
  end,
  draw=function(self,active)
    if active then
      center_print("⬅️ eyes ➡️",85,7,2)
    else
      center_print("eyes",85,13)
    end
  end
}

pal_details_menu_item={
  on_left=function()
    pal_idxs[pal_active_player]["details"]-=1
    update_colors()
  end,
  on_right=function()
    pal_idxs[pal_active_player]["details"]+=1
    update_colors()
  end,
  on_confirm=function(self)
    self:select_last()
  end,
  draw=function(self,active)
    if active then
      center_print("⬅️ details ➡️",95,7,2)
    else
      center_print("details",95,13)
    end
  end
}

pal_random_menu_item={
  on_confirm=function()
    pal_idxs[pal_active_player]["armor"]=rnd{1,2,3,4,5,6,7,8}
    pal_idxs[pal_active_player]["skin"]=rnd{1,2,3,4,5,6,7,8}
    pal_idxs[pal_active_player]["eyes"]=rnd{1,2,3,4,5,6,7,8,9,10,11,12}
    pal_idxs[pal_active_player]["details"]=rnd{1,2,3,4,5,6,7,8,9,10,11}
    update_colors()
  end,
  on_left=function()
  end,
  on_right=function()
  end,
  draw=function(self,active)
    if active then
      center_print(" randomize ",107,7)
    else
      center_print("randomize",107,13)
    end
  end
}

pal_continue_menu_item={
  on_confirm=function()
    if pals[1].armor!=pals[2].armor then
      if pal_active_player==1 then
        init_p2_menu()
      else
        start_new_game()
      end
    end
  end,
  on_left=function()
  end,
  on_right=function()
  end,
  draw=function(self,active)
    if active then
      center_print(" confirm ",117,pals[1].armor==pals[2].armor and 8 or 7)
    else
      center_print("confirm",117,pals[1].armor==pals[2].armor and 2 or 12)
    end
  end
}

function init_p1_menu()
  pal_active_player=1
  pal_menu=new_menu(
    {pal_armor_menu_item,pal_skin_menu_item,pal_eyes_menu_item,pal_details_menu_item,pal_random_menu_item,pal_continue_menu_item},
    player1_controller,
    function()
      run()
    end
  )
end

function init_p2_menu()
  pal_active_player=2
  pal_menu=new_menu(
    {pal_armor_menu_item,pal_skin_menu_item,pal_eyes_menu_item,pal_details_menu_item,pal_random_menu_item,pal_continue_menu_item},
    player2_controller,
    function()
      init_p1_menu()
    end
  )
end

init_p1_menu()

function new_pal_update()
  if (not new_pal_active) return
  pal_menu:update()
end

function update_colors()
  pals[pal_active_player].armor=armor_colors[((pal_idxs[pal_active_player]["armor"])%#armor_colors)+1].armor
  pals[pal_active_player].armor_dark=armor_colors[(pal_idxs[pal_active_player]["armor"]%#armor_colors)+1].armor_dark

  pals[pal_active_player].skin=skin_colors[(pal_idxs[pal_active_player]["skin"]%#skin_colors)+1].skin
  pals[pal_active_player].skin_sdw=skin_colors[(pal_idxs[pal_active_player]["skin"]%#skin_colors)+1].skin_sdw
  pals[pal_active_player].mouth=skin_colors[(pal_idxs[pal_active_player]["skin"]%#skin_colors)+1].mouth

  pals[pal_active_player].eyes=eye_colors[(pal_idxs[pal_active_player]["eyes"]%#eye_colors)+1].eyes

  pals[pal_active_player].details=details_colors[(pal_idxs[pal_active_player]["details"]%#details_colors)+1].details
end

function new_pal_draw()
  if (not new_pal_active) return
  cls(0)

  snow_con:draw()

  --line(64,0,64,128,7)

  center_print("select "..knight_lbls[pal_active_player],7,7)

  p1_sspr_x,p1_sspr_y,p2_sspr_x,p2_sspr_y=32,0,32,0
  if pal_active_player==1 then
    fillp(0b1010010110100101)
    rectfill(19,17,60,58,0x5D)
    fillp()
    rect(19,17,60,58,7)
    p1_sspr_x,p1_sspr_y=8,0
  end
  set_ply_colors(pals[1])
  sspr(p1_sspr_x,p1_sspr_y,8,8,24,22,32,32)
  pal()

  if pal_active_player==2 then
    fillp(0b1010010110100101)
    rectfill(67,17,104,58,0x5D)
    fillp()
    rect(67,17,104,58,7)
    p2_sspr_x,p2_sspr_y=8,0
  end
  set_ply_colors(pals[2])
  sspr(p2_sspr_x,p2_sspr_y,8,8,72,22,32,32)
  pal()

  pal_menu:draw()
end


--start_game=f
snow_con=new_snow_controller()
bgr=new_bgr(8,0x10,0x01)
set_mode()

function _init()
    --poke(0x5f5c,255) --Prevents auto repeat for btnp().
    fade_in(110)
    new_delayed_event(10,function() music(0,nil,3) end)
    memcpy(0x4300,0x3100,0x100)
  memcpy(0x4400,0x3200,0x1100)
end

function _update60()
  if not intro1.done then
    intro1:update()
  elseif not intro2.done then
    intro2:update()
  elseif not intro3.done then
    intro3:update()
  else
    update_start_menu()
    new_pal_update()
    snow_con:update()
  end
  update_delayed_events()
end

function _draw()
  cls(0)
  if not intro1.done then
    intro1:draw()
  elseif not intro2.done then
    intro2:draw()
  elseif not intro3.done then
    intro3:draw()
  else
    bgr:draw()
    draw_start_menu()
    new_pal_draw()
  end
  process_fade()
end
