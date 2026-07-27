
k="!#$%&()*" v="2B1G1S1R3B1Q1M4B" rep={}
N=1 E=2 S=4 W=8
room_w=16 room_h=11 room_area=room_w*room_h
world_w=16 world_h=8
global_w=world_w*room_w global_h=world_h*room_h
px_w=room_w*8 px_h=room_h*8 maxx=px_w-1 maxy=px_h-1
p={x=60,y=64,spd=0.75,w=6,h=6,dir=4,anim_dist=-1,anim_f=0,hp=6,hp_max=6}
player_spr={[1]={80,81},[2]={82,66},[4]={64,65}}
room_x=7 room_y=7 cur_world=nil world_tiles={} room_buf={}
room_items,nritems={},{}
pickup=nil picked_items={} bwall_restore={} bwall_slot={}
room_enemies,nrenem,rprojs,ranims,room_drops={},{},{},{},{}
inv={} item_cb={} item_instant={}
bombs={} bomb_btn=false
attack=nil sword_btn=false
knockback=nil iframes=0
scrolling=false scroll_dir=0 scroll_px=0
nrbuf={} nrrx=0 nrry=0
msg=nil
anim_t=0
rsv=false game_over=false just_ported=false port_lock=false
portal_msg=nil portal_t=0
princess_anim=nil
intro=false
persist_items={}



function initrep()
  if k and v then
    for i=1,#k do
      rep[sub(k,i,i)]=sub(v,i*2-1,i*2)
    end
  end
end
function repmk(s)
  local out=""
  for i=1,#s do
    local ch=sub(s,i,i)
    out=out..(rep[ch] or ch)
  end
  return out
end
local function p1(b)
  return btn(b) and 1 or 0
end
function cprint(s,y,c) print(s,64-#s*2,y,c) end
function _pkey(tag,rx,ry,tx,ty) return tag..":"..rx..","..ry..":"..tx..","..ty end
function pnear(bx,by,r) return abs(p.x-bx)<r and abs(p.y-by)<r end
function rmt() return 90+flr(rnd(60)) end
function abtn() return btn(4) or btn(5) end
function clrtile(tx,ty) room_buf[ty*room_w+tx+1]=0 mset(tx,ty,0) end
function mksword(sp,co,n,rq)
  return {spr=sp,cost=co,req=rq,
    cb=function()inv.sword=n end,
    cond=function()return(inv.sword or 0)<n end}
end
function nxths()
  for b in all(split("2,8,0,1,7,9,3,12,6,5,4,10,11",",",true)) do
    for w in all(WL) do
      if(w.heart_bit==b and dget(11)&shl(1,b)==0)return w
    end
  end
end
function show_msg(txt,cb,nb)
  msg={pages=txt,idx=1,t=0,cb=cb,nb=nb}
end
function setpal(t)
  pal()
  if t then for s,d in pairs(t) do pal(s,d,0) end end
end
function rledec(rle)
  local out={} local i=1
  local n=#rle
  while i<=n do
    local ch=sub(rle,i,i)
    if ch>="0" and ch<="9" then
      local j=i
      while j<=n do
        local d=sub(rle,j,j)
        if d<"0" or d>"9" then break end
        j+=1
      end
      local cnt=tonum(sub(rle,i,j-1))
      local sym=sub(rle,j,j)
      i=j+1
      for k=1,cnt do add(out,sym) end
    else
      add(out,ch)
      i+=1
    end
  end
  return out
end
function sym2t(syms)
  local tiles={}
  for s in all(syms) do add(tiles,1+(ord(s)-65)) end
  return tiles
end








WORLD_RLE=[[
224R17^14R1^26R$($(19R$(25R1Z26R$(30R$(25R1Z25R$(10R1Z%$(10R$(8R17^14R1^18R(6R5B12R$(5R!(22R$*($($11B(5R$($!(26R$($!(7R$($9B(3R$1!(3R$11B(8R$*2R$&(2R$*(5R17^%1!%1^17R$1B6R5B(1%!(4R&(20R$10B1K)*1K)&4R$6B13R$(10R$6B7R5B1A7B(2R!1W7X1Y&2R$*1N1O1P6B8R5B($5B($6B(14R7^%!1N1P1B1N1k1P1B1N1P1B%1^17R!($(2R$6B(9R$&(2R$*(14R$(2R$10B1K2R)!1K2R)!($($7B($($(7R$!(2R$(2R$($7B($($(%$*1A9B2R!1]7^1_&2R!1H1B1H1T1Z1V1H1B1H&7R$21B(8R1Z4R7^%!1T1V1B1T1Z1V1B1T1V1B%1^7R5!6R$*($11B4R!4R55B1A1B1A1B1A1B1A1B1A!2R!1]7^1_&2R1*6R25B(6R1B4R7^%1!%1^7R1F9L1*1K3L1F5L)11B1K4L1F6R18B(2R$!(2R$!1K)1K)7B1K)1K)1K5L1F1L)!1K2L)1K2L)1K)7B1K)1K)1K1L)*1A9B2R!1`1a3^3a1b&2R!1H1B1H&1H1B1H&6R1F)2*6R1B4R7^%1!%1^7R1F9R)1!1K4R1F6R10B1K5R1F6R30B4R)6B10R1F2R)1K10R)6B7R5B1A7B1K2R*1d1^1c7B2R)1&6R1F%5B1K)5B1K)10B6R1B4R7^%1!%1^7R1F10R1!5R1F6R)8B1K6R1F6R)*1K)7B1K)1K)11B1K5R)1K)!1K10R1F15R)1K)!1K7R)1K)9B1K3R)*1^7B1K3R)11B1K6R1F%)*2R)&1K2R)8B1K6R1F4R7^%1!%1^7R1F10R5L1F4L)1K5R1F7R8L7R1F7R4L2R7L4R11L9R)1K1%1F18R)1K1%9L5R4L1^6L1F5R4L1F6L7R1F2R2L)1K3R3L4R7L1F7R1F4R7^%6L1F5L%1^7R1F15R1F1%1F22R1F57R1F49R1^6R1F9R1F13R1F23R1F7R1F4R7^7R1F6R1^7R1F15R1F1%1F22R1F57R1F49R1g6R1F9R1F13R1F23R1F7R1F25R1^7R1F15R1F1%1F22R1F6R$(2%$(8R$(12R$(2R1F49R1g6R1F9R1F13R1F23R1F7R1F25R1^2R$27B(4R1F3R$11B(6R1F3R$15B(9R!($!($($!($!6R$&(%1F49R1g6R1F4R$10B(3R$18B(8R1F7R1F3R$20B%1^%$!1A6B1C1E!1C1E!1C1E7B1A!4R1F2R$!1C1E1B1C1E1B1C1E&(5R1F2R$17B9R16B5R$5B%1F49R1g6R1F4R&1A8B3R20B5R$(%1F7R1F3R9B1C1E1B1C1D1E!1C1E!%1^%5B1A*1I1J!1I1J!1I1J5B1A*4R1F%$&1I1J1B1I1J1B1I1J*(4R1F%$6B1H!1H!1H&1H1B(7R$16B(%$($6B(1F%1W47a1\6R1F3R$1B1A*1A1B1A&(%$6B1H1B1H1B1H1B1H7B5R1&2R9B1I1J1B1I1Z1J!1I1J!%1^%&1A&1A15B1A&1A!2R$47B($!($31B1^6!1A6B1A2!1A1B%$39B%1^%5B1A5B1C1E*1C1E6B1A*2R9B1C1E1B1C1E20B1H!1H!1H&1H29B1K)9B1^56B2L)1B1A*1A1B1A&1K1L)6B1H1B1H1B1H1B1H7B%&1W13X2L11B1C1E!1C1E1B1C1E1B%1^%)!1A7B1I1J*1I1J8B1A!2R9B1I1J1B1I1J60B2R)8B1^17B31L8B3R&1A8B3R20B%&1]13^2R11B1I1J!1I1J1B1I1J1B%1^2R)27B1K2R)47B1K)!1K)&1K)!1K)1K)!1K)5B3R)7B1^17B3%8B3R)10B1K3R)18B1K%)!1]13^2R21B%1^3R27L4R31L)1K7L1F6L2R1F1L2R1L)1K2R1L1F4R)1K2R5L4R7L1^*13L3%8L4R4L1F5L5R1L1F14L1F1L3R!1]13^2R21L%1^74R1F8R1F9R1F24R1^*60R1F1%1F14R1F4R!1]13^24R1^30R2G42R1F8R1F9R1F24R1^*5R16G5%1F14R1F4R!1]22^16R30R2G38R$(2R1F%$(5R1F2R$(2R1Z2R1F24R1^*5R16G5%1F14R1F3R$!1]22^16R2R$27B2G2R1!3R$5B(2R$8B($25B(2R$&(2R$1B12R1^*3R16B#1B48U1!6R1F%5B1]22^%1!3R2R1B1i!1i!1i!1i6B1i!1i!1i!1i1B2G2R*1N2j1P*3R7B2R37B2R5B($!(%$(%$(%$(%$1^*(%$1&#*48U6B1K2R)!6R1F%5B1]22^%1B1N1P1B1N1O1P1B1N1P!3R2R28B2G2R1B3H1T2ZV3H1B3R&1A&2R8B1H!1H!1H!1H!1H&1H!1H!1H!1H&2R21B1^2!#!48U5B1K4R)1B(5R1F$5B1`14a8^%1B1T1V1B1T1Z1V1B1T1V!3R2R1B1i!1i!1i!1i6B1i!1i!1i!1i1B2G2R1!3R!1A1B1A!2R37B2R21B1^1e19B#*48U5B6R29B1d7^%1!3R2R28B2G2R1B3H*3H1B3R&1A&2R8B1H!1H!1H!1H!1H&1H!1H!1H!1H&2R8B1W12X2^14X1Y6B#!48U5B(4R$30B1]6^%1!3R2R1B1i!1i!1i!1i6B1i!1i!1i!1i1B2G2R1!3R7B2R37B2R5B1K)1B1]28^1_*#*48U41B1]6^%1!3R2R28B2G2R1!3R)5B1K2R)8B1K)25B1K2R)&1K2R)1]28^1_7B#1B48U41B1]6^%1!3R2R1!4L1!2G2R5L1F6L4R4L1F4R2L1F5L2R1L)1K4L)1K6L1F1L)1K6L4R!1L4R1]28^1_!7G18L13U2L13U24L)!9L7B1]6^%5L1F6L3R2R1!4R1!2G7R1F14R1F6R1F22R1F13R!5R1]28^1_!7G18R13U2R13U25R!9R7B1]6^6R1F9R2R1!4R1!2G7R1F14R1F6R1F22R1F13R!5R8^14R7^1_!7G18R13U2R13U18R7G!7G2R7B1]22^2R1!(2R$1!2G7R1F%$(1%1F6R1F22R1F13R!5R8^14R7^1_!7G18R13U2R13U14R$(2R7G!7G2R7B1]22^2R28B2G2R$(3R1F%!(6R1!3R$1!6R1F13R!5R8^%1!%7^1_&#*#%$1!(3R28U4R$11B(%#1*#2R7B1]22^2R1B1i!1i!1i!1i6B1i!1i!1i!1i1B2G($!(2R1F%&(5R1!3R1&(5R1F%$(3R$(2R$($!(%$($8^%1B1C1E1B1C1D1E1B1C1E!%7^1_8B#%*1W4X1Y*3R28U3R$*1N1O1P6B%#1B#1B#6B#R7B1]22^2R35B(%1F$*(3R$1B1H1B1H1B1H1B1H1B1H!3R1B1H1B1H1B1H8B5R21B8^%1B1I1J1B1I1Z1J1B1I1J!%7^1_5B#!#%!#1B1]4^1_1B#!3R28U3R!1H1B1H1T1Z1V1H1B1H&%#5B1H!1HB#2R7B1`12a1h1a8^2R1B1i!1i!1i!1i6B1i!1i!1i!1i3&3R1*5R21B8^%1&8h8B#%*1]4^1_*3R28U3R1*%#1B#1B#6B#R2!1d7^2R4&1K3L)1B1H1B1H1B1H1B1H1B1H!3R1B1H1B1H1B1H!1W5X5^21X8^%!1C1E&1C1E&1L7^1_5B#!#%!#1B1`4a1b1B#!3R28U3R!1H1B1H&1H1B1H&%#1!#1B#2R2&1]6^2R1B1i!1i!1i!1i6B1i!1i!1i!1i1B2G1K)11B5R1!3R8B1]39^%!1I1J&1I1J&%7^1_8B#%1*3R28U3R)1&%#1B#1B#6B#R2&1]6^2R28B2G2R)10B5R1!3R)7B1]39^%1!%7^1_&#*#%)1!1K3R28U4R)11B1K%#1*#2R)2!1]6^2R1!1K2L)1!2G3R10L5R12L4R6L1B1]39^%12L%7^1_!7G2R5L!5L4R5L2U19L2U5R4L1F6L2R#1B#1B#1B#!#1B#1B#1B#3R18L*1]6^2R1!4R1!2G40R1B1]39^14R7^1_!7G7R!14R2U19R2U9R1F8R#1B#1B#1B#!#1B#1B#1B#2%*1]6^2R1!4R1!2G40R1B1]7^14R39^1_!14G!7G7R!7R12G!2G7R1F8R#1B#1B#1B#!#1B#1B#1B17G5R*1]6^2R1!4R1!2G36R1Z3R1B1]7^14R39^1_!14G!7G3R$(2R!2R1Z4R12G!2G2R$($(%1F3R$(3R#1B#1B#1B#!#1B#1B#1B17G4R$*1]6^2R28B2G%$1!(2R$1!(2R$7B1]7^%1!%39^1_6B5G&2G!7G2R$10B(2R#9B2G!2G2R*%1F3R!3R#1*3G1!2G4R5B1]6^2R1B1i!1i!1i!1i6B1i!1i!1i!1i1B2G%*1W4X1Y*2R*1W4X1Y*2R8B1]7^%!1N1P1B1N1[1P1B1N1P1B%39^1_6B5G&2G!7G($1!($#5B#&2G!2G%$*%1F3R!3R#5B#*#&2G1*#4R5B1]6^2R28B2G%!#1B1]4^1_1B#!2R!#1B1]4^1_1B#!2R!#1B#&1]7^%!1T1V1B1T1Z1V1B1T1V1B%9^30a1b6B5G19B#*#1B2G!2G%5B(1F2R$!(%$!#1B#*#B1H*1H*#3R$5B1]6^2R1B1i!1i!1i!1i6B1i!1i!1i!1i1B2G%*1]4^1_*2R*1]4^1_*2R8B1]7^%1!%8^1c37B5G1B1A30B#&#&2G!2G%21B#*#19B#2R$6B1]1h1^1h3^2R28B2G%!#1B1`4a1b1B#!2R!#1B1`4a1b1B#!2R!#1B#&1]7^%1!%7^1_38B5G19B#*#1B2G!2G%1!1K1L)!#1B#*#B#2R7B1]6^2R1B1i!1i!1i!1i6B1i!1i!1i!1i1B2G%1*2R1*2R8B1]7^%1!%7^1_!26G10B5G&2G!7G1K)1!1K)#5B#&2G!2G%)11B3R#5B#*#&2G1*#2R7B1]6^2R)27B2G%)1!1K2R)1!1K2R)7B1]7^%1!%7^1_!26G10B5G&2G!7G2R)10B1K2R#9B2G!2G2R11B3R#1*3G1!2G2R)6B1]6^3R11L1F15L2G2R5L!5L4R5L!5L4R5L!1]7^%6L1F5L%7^1_!30G!14G!7G3R)1K8L3R#1B#B#1B2G!2G2R)1K)1K5L)1K3R3G1B8G1B19G3R1L)*1]6^14R1F15R2G7R!14R!14R!1]7^7R1F6R7^1_!30G!14G!7G16R#1B#B#1B2G!2G16R3G1B8G1B19G5R*1]6^14R1F%23G!14G!14G!1]28^1_!30G!14G!24G1B#B#1B2G!2#1B8G1B3G2%*1]6^14R1F%23G!14G!14G!1]28^1_!30G!14G!24G1B#B#1B2G!2#1B8G1B3G5R$(1Z12R$*1]6^14R1F%2G10B6G28B4G7B1]28^1_40B8G!10G4!6G1B8G1B3G%$6B(2R$!(5R5B1]6^14R1F%#11B6G!14G1&3G&#&1]28^1_16B#1B#B2G1B#&#!#1B#&8G!10G2&#*13G1B6G1B8G1B3G$8B($*5R5B1]6^14R1F%#!#1B#1B#1B#10B14G*#18B1`10a4^1h13a1bB2G6&#*#B#6B13G2*#7B#!4R$5B1]6^2R1&%#19B14G8B#10B#1*1d2^1c27B#1B#1B#1B#1B#1B#1B2G1B#1B#1B#!#1B#1B#4*#*13G35B3R$6B1]1h1^1h3^2R1&%#!#1B#1B#1B#10B14G*#2&4L&2^7B5L7B#1B2G4&1W12X1Y6B#*#B#6B13G2*#7B#!3R7B1]6^2R1&%#11B6G!14G1&3GB4R&2^7B5R20B#1B#B2G1B#&#!#1B#&8G!1]12^1_19B#*13G1B6G1B8G1B3G)8B1K)*3R7B1]6^2R1&%2G10B6G28B4G1!4R&2^7B5R4*8G!1]12^1_30B7G1B6G1B8G1B3G%)6B1K2R)!1K3R)6B1]6^2R1!1L%10G!9G!2G5B6G!#B#1B5G!4G!2G1B4R&2^&1L1B1L1B5R32G1B#1B#!#1B#1B#1B8G!1]12^1_*3G1B2G1B#B#1B2G1B7G1B7G1B6G1B8G1B3G2R3L)1K1L4R2L5R1L)*1]6^2R1!2R10G!9G!2G5B6G!#B#1B5G!4G!2G1B4R&2^&%1B%1B5R32G1B#1B#!#1B#1B#1B8G!1]12^1_*3G1B2G1B#B#1B2G1B7G1B7G1B6G1B8G1B3G2%*1]6^2G1!12G!9G!2G5B6G!#B#1B2G3R!4R!2R1B4R&2^&%1B%1B36R#1B#1B#!#1B#1B#1B8G!1]12^1_*3G1B2G1B#B#1B2G1B7G1B7G1B6G1B8G1B19G5R*1]6^2G1!12G!9G!2G5B6G!#B#1B2G3R!(%1Z$!($1B(2R$&2^&%1B%1B(8R1Z26R#1B#1B#!#1B#1B#1B8G!1]12^1_*3G1B2G1B#B#1B2G1B7G1B7G1B6G1B8G1B19G(2R1Z$*1]6^2G1!12G!9GB4G1!2G2R$18B2^2&(2R$7B($&(2R$1&3G7B1]12^1_2&6G1B2G19B#!5G2&1]6^2G1&1#!9G B#6B#*#($19B2^&1A8B4A8B($!1A1B1A6B1A!($&#*#B2G*#&1]12^1_19B#*5G1B#7B5G!8G1B4G!3G19B1]6^2G38B#1B#1*2^5B1A11B3A2B#6B1`12a1b5B#5B#B#1!#7B5G!8G1*4G11B1]6^2G38B#10B#6B#1B#2*2h&1A8B4A1!1A1B1A6B1A7B#1B#!#1B#1B#7B#36B#10B#7B5G!8G7B3G1B2G16B1]6^2G38B#1B#1*2^5B1A11B3A2B#25B#5B#B#1!#7B5G!8G1*4G11B1]6^2G1&1#!10G!6G5B#6B#*#1K)19B2^&1A8B4A8B1K)!1A1B1A6B1A!1K)&#*#B2G*#36B#*7G7B5G!13G!3G19B1]6^2G1!12G!10G!10G1!2G2R)18B2^2&1K2R)7B1K)&1K2R)1&3G4*9G1&14G2&1]6^26G!10G!15GB#1B2G3R16L)1B2^20L)!4R5L!2R3L4R#1B#1B#!#1B#1B#1B44G&50G1K3L)*1]6^26G!10G!15GB#1B2G20R1B2^2%!9R!9R#1B#1B#!#1B#1B#1B44G&50G5R*1]6^26R!4R6G!15GB#1B2G20R1B2^2%!9R!9R#1B#1B#!#1B#1B#1B#43R&55R*1]6^1%1Z7R$(4R$!(3R6G!15GB#1B2G18R1Z$1B2^(19R$!6R1Z%$!9R#1B#1B#!#1B#1B#1B#(5R$(15R$(18R&55R*1]6^3R$25B(2R6G2*2G%$1!(2R$&2^2&5R$5B9R15B(4R6B(7R$($!(12R$4&19R*1]6^2R$!1C1E1B1C1E20B($23G8B#$6B1N1k1P5B2R*2^1B1A&1A11B1A5B(3R$6B8R$*#!#1B#1B#*(3R7B6R$6B1%$4*(%$(3R$(%$($($(2R$*1]6^%$&1I1J1B1I1J2*2#1&1H1B1H1T1Z1V1H1B1H!2R*2^&1A15B1A*(%$7B(6R$1B#1B#1*(2R&1A&(2R$($7B($($(2R$(%$68B1]6^%37B17GB2R!1A1B2^1B1A&1A5B1A!1A!1A29B#!#1B#1B#6B($!1A1B1A9&1f7^%)*1C1E1B1C1E27B17G1&1H1B1H&1H1B1H!2R*2^&1A15B1A*1K1L)1!2L)1B#1B#20B1A&1K2L)1K)7B1K)1K)1K2L)1K1L)!1W64X8^2R)&1I1J1B1I1J19B1K)2G*17G8B#)1*2R*2^1B1A&1A11B1A5B1K3R1!3R)*#!#1B#1B#15B6R)6B1%)1B1]72^3R)25B1K2R2G28B2G%)1!1K2R)&2^2&4R1!4R18B1K)6B1K7R)1K)!1K12R)1]72^4R25L3R32G2R12L4R2L)2^1K22L4R12L4R14G1K3L2R)1K4L1%)1K14R1]72^32R32G2%2^43R14G39R1]72^
]]

--WORLD_RLE=[[22528a]]

--a=mountain, b=forest,c=graveyard, d=beach, e=starting area, f=brown forest, g=desert, h=brown hills
--32a2c13a3c10a2b2a2c4a9bac3a11b5a11b5a5b7a
REGIONS_RLE=[[
11ad4h7a3d6hcc4a3d3gh3dccaa5dbggbbddccff5d6bda3f3deedd4bda3f5edd4bdhhff5e2h5d
]]
--23a9hcc4a3d4gdd3c2a5diggbbddccff5d6bdc3f3deedd4bd4f5edd4bd4f5e2h5d

--11ad4h
--7a3d6h
--3c3a3d3gh3d
--ccaa5dbggbbdd
--ccff5d6bd
--a3f3deedd4bd
--a3f5edd4bd
--hhff5e2h5d


function ldbuf(rx,ry,buf)
  buf=buf or room_buf
  local gx0,gy0,idx=rx*room_w,ry*room_h,1
  for ty=0,room_h-1 do
    for tx=0,room_w-1 do
      buf[idx]=world_tiles[(gy0+ty)*global_w+gx0+tx+1] or 0
      idx+=1
    end
  end
end
function blit()
  local idx=1
  for ty=0,room_h-1 do
    for tx=0,room_w-1 do
      mset(tx,ty,room_buf[idx] or 0)
      idx+=1
    end
  end
end
function drwbuf(buf,xoff,yoff)
  for ty=0,room_h-1 do
    for tx=0,room_w-1 do
      spr(buf[ty*room_w+tx+1] or 0,tx*8+xoff,ty*8+yoff)
    end
  end
end
region_pal={
  a={[3]=0,[11]=4,[10]=3},
  b={[4]=3},
  c={[15]=5,[4]=7,[11]=7,[3]=0}, -- graveyard
  e={[4]=3}, -- starting area
  f={[3]=0,[11]=4,[10]=3}, -- brown forest
}
regions={}
function region_at(rx,ry)
  return regions[ry*world_w+rx+1]
end



enemy_cache={}
function ec_save(rx,ry)
  local k=cur_world.tag..":"..rx..","..ry
  for i=#enemy_cache,1,-1 do
    if(enemy_cache[i].k==k)deli(enemy_cache,i)
  end
  local s={}
  for e in all(room_enemies) do
    local c={}
    for f,v in pairs(e) do if(f!="kb")c[f]=v end
    add(s,c)
  end
  add(enemy_cache,{k=k,e=s})
  if(#enemy_cache>10)deli(enemy_cache,1)
end
function ec_load(w,rx,ry)
  local k=w.tag..":"..rx..","..ry
  for en in all(enemy_cache) do
    if en.k==k then
      local out={}
      for e in all(en.e) do
        local c={}
        for f,v in pairs(e) do c[f]=v end
        add(out,c)
      end
      return out
    end
  end
end
RSK={}
for e in all(split("a:186,187,188,189,190,191 b:132,133,134,135,136,137 c:138,139,140,141,142,143 d:150,151,152,153,154,155 e:128,129,130,131 f:144,145,146,147,148,149 g:164,165,166,167,168,169 h:156,157,158,159 i:170,171,172,173,174,175,176,176,177,178"," ")) do
  local k=sub(e,1,1)
  local t=split(sub(e,3),",",true)
  local r={}
  for i=1,#t,2 do add(r,{t[i],t[i+1]}) end
  RSK[k]=r
end
opp={[N]=S,[S]=N,[E]=W,[W]=E}
function nxtdir(d)
  local r=rnd(1)
  if(r<0.5)return d
  if(r<0.7)return(d==N and W or d==W and S or d==S and E or E)
  if(r<0.9)return(d==N and E or d==E and S or d==S and W or N)
  return opp[d]
end

function spawn_room(w,buf,out,rx,ry,epx,epy)
  epx,epy=epx or p.x,epy or p.y
  local iscave=sub(w.tag,1,4)=="cave"
  if not iscave and (w.tag!="ow" or (rx==7 and ry==7)) then return end
  local skins=iscave and RSK.i or (RSK[region_at(rx,ry)] or RSK.i)
  local n=iscave and 1 or 4+flr(rnd(3))
  for i=1,n do
    for _=1,20 do
      local tx,ty=flr(rnd(room_w)),flr(rnd(room_h))
      local t=buf[ty*room_w+tx+1] or 0
      local ex,ey=tx*8+4,ty*8+4
      local free=not fget(t,0) and not fget(t,1) and (iscave or abs(ex-epx)+abs(ey-epy)>48)
      if free then for o in all(out) do if abs(ex-o.x)<8 and abs(ey-o.y)<8 then free=false break end end end
      if free then
        local sk=skins[flr(rnd(#skins))+1]
        local cyc=fget(sk[1],7)
        local shoots=fget(sk[1],6)
        local hp=max(1,fget(sk[1])&15)
        add(out,{
          x=ex,y=ey,dir=shl(1,flr(rnd(4))),
          hp=hp,dmg=({1,2,3,4})[(shr(fget(sk[1]),4)&3)+1],
          spd=cyc and 0.25 or 0.35,
          af=0,at=0,
          state="walk",mt=rmt(),
          spawn_t=16,iframes=0,
          sns=sk[1],ews=sk[2],
          cyc=cyc,shoots=shoots,
        })
        break
      end
    end
  end
end

function ecollide(e,ex,ey)
  for o in all(room_enemies) do
    if(o!=e and abs(ex-o.x)<6 and abs(ey-o.y)<6)return true
  end
  return false
end

function esld(e,ex,ey)
  local l,r,t,b=flr((ex-3)/8),flr((ex+3)/8),flr((ey-3)/8),flr((ey+3)/8)
  for ty=max(t,0),min(b,room_h-1) do
    for tx=max(l,0),min(r,room_w-1) do
      if(fget(mget(tx,ty),0))return true
    end
  end
  return false
end

function fire_proj(e)
  local ox,oy=dir_vec(e.dir)
  add(rprojs,{x=e.x+ox*8,y=e.y+oy*8,dir=e.dir,spd=2,dmg=e.dmg}) sfx(47)
end

function upde()
  for e in all(room_enemies) do
    if e.spawn_t>0 then e.spawn_t-=1 goto continue end
    if(e.iframes>0)e.iframes-=1
    if e.kb then
      local kx=e.x+e.kb.dx*2
      local ky=e.y+e.kb.dy*2
      if not esld(e,kx,e.y) and kx>=4 and kx<=px_w-4 and not ecollide(e,kx,e.y) then e.x=kx end
      if not esld(e,e.x,ky) and ky>=4 and ky<=px_h-4 and not ecollide(e,e.x,ky) then e.y=ky end
      e.kb.t-=1
      if(e.kb.t<=0)e.kb=nil
      goto continue
    end
    e.mt-=1
    if e.state=="walk" then
      e.at+=1
      if e.at>=8 then e.at=0 e.af=1-e.af end
      local dx,dy=dir_vec(e.dir)
      dx*=e.spd dy*=e.spd
      local hit=false
      local nx,ny=e.x+dx,e.y+dy
      if not esld(e,nx,e.y) and nx>=4 and nx<=px_w-4 and not ecollide(e,nx,e.y) then e.x=nx else hit=true end
      if not esld(e,e.x,ny) and ny>=4 and ny<=px_h-4 and not ecollide(e,e.x,ny) then e.y=ny else hit=true end
      if hit then
        e.dir=nxtdir(e.dir)
      elseif e.mt<=0 then
        if e.shoots then
          e.state="pause" e.mt=30 e.af=0 e.fired=false
        else
          e.dir=nxtdir(e.dir) e.mt=rmt()
        end
      end
    else
      e.fired=e.fired or fire_proj(e) or true
      if e.mt<=0 then
        e.dir=nxtdir(e.dir) e.state="walk"
        e.mt=rmt()
      end
    end
    ::continue::
  end
  for i=#ranims,1,-1 do
    ranims[i].t-=1
    if(ranims[i].t<=0)deli(ranims,i)
  end
  for i=#rprojs,1,-1 do
    local r=rprojs[i]
    local dx,dy=dir_vec(r.dir)
    r.x+=dx*r.spd r.y+=dy*r.spd
    if r.x<0 or r.x>=px_w or r.y<0 or r.y>=px_h then
      if(r.pl)beam=nil deli(rprojs,i)
    elseif r.pl then
      for j=#room_enemies,1,-1 do
        local e=room_enemies[j]
        if e.iframes==0 and abs(r.x-e.x)<6 and abs(r.y-e.y)<6 then
          beam=nil ehit(e,j,1) deli(rprojs,i) break
        end
      end
    end
  end
end

function drwe(list,ox,oy)
  ox,oy=ox or 0,oy or 0
  for e in all(list) do
    local sid,fx,fy
    if e.cyc then
      sid=e.sns+e.af
    elseif(e.dir&5)>0 then
      sid=e.sns fx=e.af==1 fy=e.dir==N
    else
      sid=e.ews fx=e.dir==W fy=e.af==1
    end
    local ex,ey=e.x-4+ox,e.y-4+oy
    if e.iframes>12 then for c=1,15 do pal(c,7) end end
    spr(sid,ex,ey,1,1,fx,fy)
    if(e.iframes>12)pal()
    if(e.spawn_t>0)spr(87,ex,ey)
  end
  if list==room_enemies then
    for r in all(rprojs) do
      if r.pl then spr(r.sid,r.x-4+ox,r.y-4+oy)
      else rectfill(r.x-1+ox,r.y-1+oy,r.x+1+ox,r.y+1+oy,7) end
    end
    for a in all(ranims) do
      local fi=flr((16-a.t)/2)%4
      spr(71,a.x-4+ox,a.y-4+oy,1,1,fi==1 or fi==3,fi>=2)
    end
    for d in all(room_drops) do spr(d.id,d.x-4+ox,d.y-4+oy) end
  end
end

function updb()
  for i=#bombs,1,-1 do
    local b=bombs[i]
    b.t-=1
    if b.state=="fuse" and b.t<=0 then
      b.state="expl" b.t=20 sfx(43)
      for j=#room_enemies,1,-1 do
        local e=room_enemies[j]
        if abs(b.x-e.x)<8 and abs(b.y-e.y)<8 then
          e.hp-=4
          if e.hp<=0 then ekill(e,j)
          else
            local ddx,ddy=e.x-b.x,e.y-b.y
            ekb(e,abs(ddx)>=abs(ddy) and (ddx>0 and E or W) or (ddy>0 and S or N))
          end
        end
      end
      if pnear(b.x,b.y,8) then
        local vx,vy=dir_vec(away_from(b.x,b.y))
        do_hit(vx,vy,4)
      end
      local br=1
      local btx,bty=flr(b.x/8),flr(b.y/8)
      for ty=max(0,bty-br),min(room_h-1,bty+br) do
        for tx=max(0,btx-br),min(room_w-1,btx+br) do
          if fget(mget(tx,ty),2) then
            local gi=(room_y*room_h+ty)*global_w+room_x*room_w+tx+1
            local ot=bwall_restore[gi] or 0
            mset(tx,ty,ot)
            room_buf[ty*room_w+tx+1]=ot
            world_tiles[gi]=ot
            if(bwall_slot[gi])bwset(bwall_slot[gi])
          end
        end
      end
    elseif b.state=="expl" and b.t<=0 then
      deli(bombs,i)
    end
  end
end

function drop_loot(x,y)
  local r=rnd(1)
  if r<0.2 then add(room_drops,{id=67,x=x,y=y})
  elseif r<0.3 then add(room_drops,{id=117,x=x,y=y}) end
end
function upddrops()
  for i=#room_drops,1,-1 do
    local d=room_drops[i]
    if pnear(d.x,d.y,7) then
      item_instant[d.id]() sfx(40) deli(room_drops,i)
    end
  end
end
function ekb(e,d) local vx,vy=dir_vec(d) e.kb={dx=vx,dy=vy,t=8} end
function ekill(e,i) sfx(44) add(ranims,{x=e.x,y=e.y,t=16}) drop_loot(e.x,e.y) deli(room_enemies,i) end
function ehit(e,i,d) e.hp-=d e.iframes=16 sfx(42) if e.hp<=0 then ekill(e,i) else ekb(e,opp[away_from(e.x,e.y)]) end end
function dir_vec(d)
  if d==N then return 0,-1 elseif d==S then return 0,1
  elseif d==E then return 1,0 else return -1,0 end
end

function away_from(sx,sy)
  local dx,dy=p.x-sx,p.y-sy
  if abs(dx)>=abs(dy) then return dx>0 and E or W
  else return dy>0 and S or N end
end

function do_hit(vx,vy,dmg)
  knockback={dx=vx,dy=vy,t=8}
  iframes=60
  p.hp=max(0,p.hp-dmg)
  sfx(42)
end

function chkph()
  if(iframes>0)return
  for e in all(room_enemies) do
    if e.spawn_t<=0 and pnear(e.x,e.y,6) then
      local vx,vy=dir_vec(away_from(e.x,e.y))
      do_hit(vx,vy,e.dmg) return
    end
  end
  for i=#rprojs,1,-1 do
    local r=rprojs[i]
    if not r.pl and pnear(r.x,r.y,5) then
      if p.dir==opp[r.dir] and not attack then
        deli(rprojs,i) sfx(48)
      else
        local vx,vy=dir_vec(r.dir)
        do_hit(vx,vy,r.dmg)
        deli(rprojs,i)
      end
      return
    end
  end
end

function chksh()
  local sr=swrct()
  local sdmg=inv.sword<3 and inv.sword or 4
  for i=#room_enemies,1,-1 do
    local e=room_enemies[i]
    if e.iframes==0 and sr.x<e.x+3 and sr.x+sr.w>e.x-3 and
       sr.y<e.y+3 and sr.y+sr.h>e.y-3 then
      ehit(e,i,sdmg)
    end
  end
  for i=#rprojs,1,-1 do
    local r=rprojs[i]
    if not r.pl and sr.x<r.x+2 and sr.x+sr.w>r.x-2 and
       sr.y<r.y+2 and sr.y+sr.h>r.y-2 then
      deli(rprojs,i)
    end
  end
end



function clrt(t) for i=1,room_area do if(room_buf[i]==t)room_buf[i]=0 end end
function mk_ow(items)
  return {
    tag     = "ow",
    rooms_w = world_w,
    rooms_h = world_h,
    items   = items  or {},
    build_into = function(self,rx,ry,buf,items_out)
      ldbuf(rx,ry,buf)
      if items_out then
        for item in all(self.items) do
          if item.rx==rx and item.ry==ry then
            local key=_pkey(self.tag,rx,ry,item.x,item.y)
            if not picked_items[key] then add(items_out,item) end
          end
        end
      end
    end,
    palette = function(self,rx,ry)
      return region_pal[region_at(rx,ry)]
    end
  }
end

function mk_int(mx,my,tag,palmap,items,entry_msg,msg_nb,tm,shop)
  return {
    tag       = tag or "int",
    rooms_w   = 1,
    rooms_h   = 1,
    items     = items or {},
    entry_msg = entry_msg,
    msg_nb    = msg_nb,
    tm        = tm,
    shop      = shop,
    build_into = function(self,rx,ry,buf,items_out)
      local i=1
      for r=0,room_h-1 do
        for c=0,room_w-1 do
          buf[i]=mget(mx+c,my+r)
          i+=1
        end
      end
      if items_out then
        for item in all(self.items) do
          if not item.x then
            for j=1,room_area do
              if buf[j]==item.id then
                item.x=((j-1)%room_w)*8
                item.y=((j-1)\room_w)*8
                break
              end
            end
          end
          if item.x then
            if not picked_items[self.tag] then add(items_out,item)
            else buf[item.y\8*room_w+item.x\8+1]=0 end
          end
        end
      end
    end,
    palette = function(self,rx,ry)
      return palmap
    end
  }
end


function set_world(w,rx,ry)
  cur_world=w
  room_x=rx or 0
  room_y=ry or 0
  room_items   ={}
  room_enemies ={}
  room_drops   ={}
  w:build_into(room_x,room_y,room_buf,room_items)
  local cached=ec_load(w,room_x,room_y)
  if cached then room_enemies=cached
  else spawn_room(w,room_buf,room_enemies,room_x,room_y,p.x,p.y) end
  local cl=w.heart_bit and dget(11)&shl(1,w.heart_bit)!=0
  if w.heart_bit then
    if cl or w!=nxths() then
      if(w.npc_spr)clrt(w.npc_spr)
      if(not cl)clrt(85)
    end
  end
  if w.shop and w.shop.mi then
    for si in all(w.shop.items) do si.x=nil si.y=nil end
    for i=1,room_area do
      local t=room_buf[i]
      for si in all(w.shop.items) do
        if si.spr==t and not si.x then
          si.x=((i-1)%room_w)*8
          si.y=((i-1)\room_w)*8
          if si.cond and not si.cond() then room_buf[i]=0 end
        end
      end
    end
  end
  if(w.top_exit and p.hp_max>=32)clrt(59)
  blit()
  msg=nil
  if w.shop then for si in all(w.shop.items) do si.sold=false end end
  local em=w.entry_msg
  if(type(em)=="function")em=em()
  if not(w.heart_bit and(cl or w!=nxths())) and em then
    show_msg({em},nil,w.msg_nb)
  end
  if(w.tag=="wedding")music(18)
end



portals={}
function addpr(src_tag,src_rx,src_ry,tx,ty,tw,dest_def)
  for dx=0,tw-1 do
    portals[_pkey(src_tag,src_rx,src_ry,tx+dx,ty)]=dest_def
  end
end
function register_portals()
  local pds="shop1,7,7,4,1,2 cave1,6,6,7,1,3 shop3,5,7,2,1,4 shop12,4,6,7,1,5 cave2,7,6,7,1,6 cave3,6,7,6,1,7 hs1,4,7,8,4,8 hs2,5,4,8,4,9 hs3,7,3,7,4,10 hs4,2,2,7,4,11,2 hs5,11,0,7,4,12 hs6,15,1,8,1,13 hs7,15,1,6,4,14 hs8,15,2,6,4,15 hs9,12,3,7,4,16 cave4,8,7,4,6,17 cave5,9,7,8,5,18 cave6,11,7,9,1,19 cave7,12,7,6,1,20 cave8,13,7,6,1,21 cave9,11,6,8,6,22 cave10,10,6,12,6,23 cave11,8,6,2,6,24 cave12,3,6,6,6,25 cave13,2,6,8,2,26 cave14,1,7,5,1,27 cave15,1,5,9,6,28 cave16,8,2,13,6,29 cave17,8,4,13,2,30 cave18,9,4,5,3,31 cave19,7,4,11,7,32 cave20,6,4,9,7,33 cave21,6,5,10,6,34 cave22,11,5,2,6,35 cave23,13,4,13,6,36 cave24,11,4,11,2,37 cave25,0,1,9,1,38 cave26,1,0,9,1,39 cave27,2,1,8,1,40 cave28,3,1,2,1,41 cave29,4,1,12,1,42 cave30,6,1,6,1,43 cave31,7,0,10,4,44 cave32,7,2,14,1,45 cave33,13,2,5,1,46 cave34,13,1,5,3,47 cave35,14,1,13,1,48 cave36,13,0,9,1,49 hs13,1,3,9,5,50 bshop2,15,6,3,1,51 mshop2,0,7,11,1,52 hs10,13,6,10,2,53 hs11,14,5,7,1,54 hs12,5,0,5,6,55 bshop3,4,0,12,1,56 mshop3,10,0,2,1,57 cave38,10,1,6,4,58 cave39,12,1,11,4,59 bshop4,12,0,8,1,60 mshop4,14,0,5,4,61 cave40,13,3,9,4,62 cave41,14,4,10,4,63 bshop5,10,4,11,1,64 cave42,4,3,4,4,66 mshop5,4,4,4,1,65 cave43,3,3,10,1,67 cave44,3,2,3,5,68 mshop6,5,2,10,1,69"
  for e in all(split(pds," ")) do
    local d=split(e,",",true)
    addpr("ow",d[2],d[3],d[4],d[5],d[7] or 1,{wi=d[6],rx=0,ry=0,stx=8,sty=10})
    addpr(d[1],0,0,8,10,1,{wi=1,rx=d[2],ry=d[3],stx=d[4],sty=d[5]})
    WL[d[6]].src_rx=d[2] WL[d[6]].src_ry=d[3]
  end
end
function _tpat(rx,ry,tx,ty)
  local k=_pkey(cur_world.tag,rx,ry,tx,ty)
  local pdef=portals[k]
  if(not pdef)return
  ec_save(room_x,room_y)
  bombs={} room_drops={}
  local tm=WL[pdef.wi].tm
  if tm then portal_msg=tm portal_t=120 end
  set_world(WL[pdef.wi],pdef.rx,pdef.ry)
  if(pdef.stx)p.x=(pdef.stx*8)+4
  if(pdef.sty)p.y=(pdef.sty*8)+4
  just_ported=true
  port_lock=true
  save_pos()
end
function chkp()
  if(scrolling)return
  if cur_world.tag!="ow" then
    if p.y+p.h/2>=px_h and not(cur_world.top_world and p.hp_max>=32) then _tpat(0,0,8,10) end
    if cur_world.top_world and p.hp_max>=32 and p.y<8 then
      local tw=cur_world.top_world
      ec_save(room_x,room_y) bombs={}
      if tw.tm then portal_msg=tw.tm portal_t=120 end
      set_world(tw,0,0)
      just_ported=true port_lock=true
      save_pos()
    end
    return
  end
  local l,r,t,b=flr((p.x-p.w/2)/8),flr((p.x+p.w/2)/8),flr((p.y-p.h/2)/8),flr((p.y+p.h/2)/8)
  for ty=max(t,0),min(b,room_h-1) do
    for tx=max(l,0),min(r,room_w-1) do
      if fget(mget(tx,ty),1) then
        if(just_ported)return
        _tpat(room_x,room_y,tx,ty)
        return
      end
    end
  end
  just_ported=false
end



function solid_at(px,py)
  local l,r,t,b=flr((px-p.w/2)/8),flr((px+p.w/2)/8),flr((py-p.h/2)/8),flr((py+p.h/2)/8)
  for ty=max(t,0),min(b,room_h-1) do
    for tx=max(l,0),min(r,room_w-1) do
      if(fget(mget(tx,ty),0))return true
    end
  end
  return false
end

function unstuck()
  if(not solid_at(p.x,p.y))return
  for r=1,8 do
    if p.x+r<=maxx and not solid_at(p.x+r,p.y) then p.x+=r return end
    if p.x-r>=0    and not solid_at(p.x-r,p.y) then p.x-=r return end
    if p.y+r<=maxy and not solid_at(p.x,p.y+r) then p.y+=r return end
    if p.y-r>=0    and not solid_at(p.x,p.y-r) then p.y-=r return end
  end
end

function try_move(dx,dy)
  local nx,ny=p.x+dx,p.y+dy
  if(not solid_at(nx,p.y))p.x=nx
  if(not solid_at(p.x,ny))p.y=ny
end

function swrct()
  local d=attack and attack.dir or p.dir
  local sw=inv.sword+5
  local sx=d==E and 4 or d==W and -(4+sw) or -2
  local sy=d==N and -(4+sw) or d==S and 4 or -2
  return {x=p.x+sx,y=p.y+sy,w=sw,h=sw}
end

function bscr(dir)
  ec_save(room_x,room_y)
  scrolling,scroll_dir,scroll_px,nrrx,nrry=true,dir,0,room_x,room_y
  local dx,dy=dir_vec(dir) nrrx+=dx nrry+=dy
  nritems,nrenem={},{}
  cur_world.build_into(cur_world,nrrx,nrry,nrbuf,nritems)
  local epx=dir==W and maxx or dir==E and 0 or p.x
  local epy=dir==N and maxy or dir==S and 0 or p.y
  local cached=ec_load(cur_world,nrrx,nrry)
  if cached then nrenem=cached
  else spawn_room(cur_world,nrbuf,nrenem,nrrx,nrry,epx,epy) end
end

function hedg()
  if(scrolling)return
  if p.x<0 then
    p.x=0
    if(room_x>0)bscr(W)
  elseif p.x>maxx then
    p.x=maxx
    if(room_x<cur_world.rooms_w-1)bscr(E)
  end
  if p.y<0 then
    p.y=0
    if(room_y>0)bscr(N)
  elseif p.y>maxy then
    p.y=maxy
    if(room_y<cur_world.rooms_h-1)bscr(S)
  end
end



cartdata("zelda3")

function bwset(b)
  local s=20+b\16
  dset(s,dget(s)|shl(1,b%16))
end
function mk_bwall(gi,restore,bit,init)
  bwall_restore[gi]=restore
  bwall_slot[gi]=bit
  world_tiles[gi]=(dget(20+bit\16)&shl(1,bit%16)!=0) and restore or (init or 72)
end

HM={
  {"think you can buy my heart?","hi there handsome!"},
  [13]={"finally!","see you inside!"},
}
function gethm()return HM[min((p.hp_max-4)\2,13)]or HM[1]end
function heart_cb()
  p.hp_max+=2 p.hp=p.hp_max
  dset(11,dget(11)|shl(1,cur_world.heart_bit))
  show_msg({p.hp_max>=32 and HM[13][2] or HM[1][2]},nil,true)
  if p.hp_max>=32 then
    for i=1,room_area do
      if room_buf[i]==59 then room_buf[i]=0
      elseif room_buf[i]==194 then
        princess_anim={x=(i-1)%room_w*8,y=(i-1)\room_w*8}
        room_buf[i]=0
      end
    end
    blit()
  end
end

function mk_heart_shop(tag,bit)
  local w=mk_int(16,16,tag,nil,{},
    function()return gethm()[1]end,true,"dungeon [under new management]",{
    mi=true,
    items={{spr=85,cost=function()return 17*(p.hp_max\2)end,cb=heart_cb,cond=function()return dget(11)&shl(1,cur_world.heart_bit)==0 end}}
  })
  w.heart_bit=bit
  w.npc_spr=194
  w.top_exit=true
  return w
end

function mk_wedding()
  local w=mk_int(64,0,"wedding",nil,{},nil,nil,"the wedding")
  w.no_player=true
  return w
end
function mk_cave(t)
  return mk_int(64+((tonum(sub(t,5))-1)%4)*16,16,t,nil,{{id=100}},"hidden treasure!",true,"hidden treasure room")
end
function mk_bshop(t)
  return mk_int(48,16,t,nil,{},"pustule: guaranteed boom!",true,"hobgobs and boom sticks",{
    mi=true,
    items={{spr=69,cost=30,cb=function()inv.bombs+=5 end}}
  })
end
function mk_mshop(t)
  return mk_int(32,16,t,nil,{},"mike: it's meat!",true,"mike's mystery meat bistro",{
    mi=true,
    items={{spr=86,cost=10,cb=function()p.hp=min(p.hp+6,p.hp_max) end}}
  })
end
function bwgi(sy,ty,sx,tx)
  return (sy*room_h+ty)*global_w+sx*room_w+tx+1
end

function _init()
  menuitem(1,"reset save",function() rsv=true end)
  initrep()
  enemy_cache={}
  knockback=nil iframes=0 attack=nil beam=nil
  portal_t=0 scrolling=false princess_anim=nil
  rprojs={} ranims={} bombs={}

  local syms  = rledec(repmk(WORLD_RLE))
  world_tiles = sym2t(syms)
  for ty=9,10 do world_tiles[bwgi(1,ty,11,7)]=18 end
  regions     = rledec(REGIONS_RLE)
  local bwi=bwgi(6,1,6,7)
  mk_bwall(bwi,world_tiles[bwi],0)
  local sl=0
  for e in all(split("1,1,15,8,26 6,2,13,10,54,73 6,1,7,7,26 7,1,6,6,26 7,6,8,4,54,73 7,5,9,8,54,74 7,1,11,9,26 7,1,12,6,26 7,1,13,6,26 6,6,11,8,54,73 6,6,10,12,54,73 6,6,8,2,54,73 6,6,3,6,54,73 6,2,2,8,54,73 7,1,1,5,26 5,6,1,9,54,73 2,6,8,13,54,73 4,2,8,13,54,73 4,3,9,5,54,73 4,7,7,11,54,73 4,7,6,9,54,73 5,6,6,10,54,73 5,6,11,2,54,73 4,6,13,13,54,73 4,2,11,11,54,73 1,1,0,9,26 0,1,1,9,26 1,1,2,8,26 1,1,3,2,26 1,1,4,12,26 1,1,6,6,26 0,4,7,10,26 2,1,7,14,26 2,1,13,5,26 1,3,13,5,26 1,1,14,13,26 0,1,13,9,26 3,5,1,9,54,75 0,6,5,5,26 1,4,12,11,54,76 3,4,13,9,54,76 4,4,14,10,54,76 3,1,3,10,26 2,5,3,3,54,74"," ")) do
    local d=split(e,",",true)
    sl+=1
    mk_bwall(bwgi(d[1],d[2],d[3],d[4]),d[5],sl,d[6])
  end
  sl+=1
  mk_bwall(bwgi(3,4,4,4),54,sl,76)
  for ty=0,4 do
    world_tiles[bwgi(5,ty,5,8)]=58
    world_tiles[bwgi(3,ty,15,6)]=58
  end

  item_instant[69] = function() inv.bombs+=1 end
  item_instant[67] = function() inv.coins+=1 end
  item_instant[68] = function() inv.coins+=5 end
  item_instant[117]= item_instant[68]
  item_cb[100]     = function() inv.coins+=100 end

  WL={
    mk_ow(),
    mk_int(0,16,"shop1",nil,{},"andy's sword shop",true,"andy's sword shop",{
      mi=true,
      items={
        mksword(99,40,1,6),
        mksword(112,120,2,14),
        mksword(113,255,3,22)
      }
    }),
    mk_cave("cave1"),
    mk_mshop("shop3"),
    mk_bshop("shop12"),
    mk_cave("cave2"),
    mk_cave("cave3"),
  }
  for i=1,9 do add(WL,mk_heart_shop("hs"..i,i-1)) end
  for i=4,36 do add(WL,mk_cave("cave"..i)) end
  for e in all(split("h13,12 b2 m2 h10,9 h11,10 h12,11 b3 m3 c38 c39 b4 m4 c40 c41 b5 m5 c42 c43 c44 m6 w"," ")) do
    local t,r=sub(e,1,1),sub(e,2)
    if t=="h" then local d=split(r,",",true) add(WL,mk_heart_shop("hs"..d[1],d[2]))
    elseif t=="b" then add(WL,mk_bshop("bshop"..r))
    elseif t=="m" then add(WL,mk_mshop("mshop"..r))
    elseif t=="c" then add(WL,mk_cave("cave"..r))
    else add(WL,mk_wedding()) end
  end
  for i,w in ipairs(WL) do w.idx=i if(w.top_exit)w.top_world=WL[#WL] end
  persist_items={}
  for i=1,44 do if(i!=37)add(persist_items,"cave"..i) end
  register_portals()

  set_world(WL[1],7,7)

  inv={coins=40,bombs=0} picked_items={}
  p.x=60
  p.y=64
  p.hp=6 p.hp_max=6
  intro=dget(1)==0
  load_game()
  if(cur_world.tag!="wedding")music(0)
end


function _update60()
  if rsv then for i=0,63 do dset(i,0) end rsv=false game_over=false _init() return end
  if(p.hp<=0)game_over=true
  if game_over then
    if btnp(4) then
      game_over=false
      _init()
      p.hp=6
      set_world(WL[1],7,7)
      p.x=60 p.y=64
      save_pos()
    end
    return
  end
  if intro then
    if(abtn())intro=false
    return
  end
  if portal_t>0 then
    portal_t-=1
    if(abtn())portal_t=0
    return
  end
  if(cur_world.no_player)return
  if princess_anim then
    princess_anim.y-=1
    if(princess_anim.y<-8)princess_anim=nil
  end
  anim_t+=1
  if msg then
    msg.t+=1
    if not msg.nb and msg.t>30 and abtn() then
      if msg.idx<#msg.pages then
        msg.idx+=1
        msg.t=0
      else
        local cb=msg.cb
        msg=nil
        if(cb)cb()
      end
    end
    if msg and not msg.nb then return end
  end

  if pickup then
    pickup.t-=1
    if pickup.t<=0 then
      local cb=pickup.cb or item_cb[pickup.id]
      pickup=nil
      if(cb)cb()
    end
    return
  end

  if attack then
    chksh()
    attack.t-=1
    if attack.t<=0 then attack=nil end
  end

  if scrolling then
    local target=(scroll_dir==W or scroll_dir==E) and px_w or px_h
    scroll_px+=2

    if scroll_px>=target then
      scrolling=false
      room_x,room_y=nrrx,nrry

      room_buf,     nrbuf   = nrbuf,   {}
      room_items,   nritems = nritems, {}
      room_enemies, nrenem  = nrenem,  {}
      rprojs={} beam=nil
      ranims={}
      bombs={}
      room_drops={}
      blit()

      if     scroll_dir==W then p.x=maxx
      elseif scroll_dir==E then p.x=0
      elseif scroll_dir==N then p.y=maxy
      else                      p.y=0
      end
      unstuck()
      save_pos()
    end
    return
  end

  if iframes>0 then iframes-=1 end

  if knockback then
    local nx=mid(4,p.x+knockback.dx*2,px_w-4)
    local ny=mid(4,p.y+knockback.dy*2,px_h-4)
    if not solid_at(nx,p.y) then p.x=nx end
    if not solid_at(p.x,ny) then p.y=ny end
    knockback.t-=1
    if knockback.t<=0 then knockback=nil end
  end

  if(port_lock and(btn()&15)==0)port_lock=false
  local ak=attack or knockback or port_lock
  local lr=ak and 0 or p1(1)-p1(0)
  local ud=ak and 0 or p1(3)-p1(2)
  local dx,dy=0,0

  if lr!=0 and ud!=0 then
    if p.dir==E or p.dir==W then ud=0 else lr=0 end
  end

  if lr!=0 then
    p.dir=lr>0 and E or W
    dx=lr*p.spd
    local rem=(p.y-4)%8
    if rem!=0 then
      dy=mid(-p.spd,rem<=4 and -rem or 8-rem,p.spd)
    end
  elseif ud!=0 then
    p.dir=ud>0 and S or N
    dy=ud*p.spd
    local rem=(p.x-4)%8
    if rem!=0 then
      dx=mid(-p.spd,rem<=4 and -rem or 8-rem,p.spd)
    end
  end

  local px0,py0=p.x,p.y
  try_move(dx,dy)
  hedg()
  chkp()
  upde()
  updb()
  upddrops()
  chkph()

  local sb=btn(5)
  if inv.sword and sb and not sword_btn and not attack then
    attack={dir=p.dir,t=16} sfx(46)
    if p.hp>=p.hp_max and not beam then
      beam=true sfx(50)
      local dx,dy=dir_vec(p.dir)
      add(rprojs,{x=p.x+abs(dy)*2,y=p.y+abs(dx)*2,dir=p.dir,spd=3,pl=true,sid=201+abs(dx)})
    end
  end
  sword_btn=sb

  local bb=btn(4)
  if inv.bombs>0 and bb and not bomb_btn and not attack and not knockback then
    local vx,vy=dir_vec(p.dir)
    local bx,by=p.x\8*8+4+vx*8,p.y\8*8+4+vy*8
    add(bombs,{x=bx,y=by,t=90,state="fuse"})
    inv.bombs-=1 sfx(45)
  end
  bomb_btn=bb

  for i=#room_items,1,-1 do
    local it=room_items[i]
    if pnear(it.x+4,it.y+4,6) then
      picked_items[cur_world.tag]=true
      deli(room_items,i)
      clrtile(it.x\8,it.y\8)
      (item_instant[it.id] or function()pickup={id=it.id,t=120}sfx(41)end)()
      break
    end
  end

  if cur_world.shop and not pickup and not attack then
    for si in all(cur_world.shop.items) do
      if not(si.cond and not si.cond()) and not(si.req and p.hp_max<si.req) and not si.sold and si.x and pnear(si.x+4,si.y+4,6) then
        local c=si.cost if(type(c)=="function")c=c()
        if inv.coins>=c then
          inv.coins-=c si.sold=true pickup={id=si.spr,t=120,cb=si.cb} sfx(41)
          if(cur_world.shop.mi)clrtile(si.x\8,si.y\8)
        end
        break
      end
    end
  end

  if lr!=0 or ud!=0 then
    if p.anim_dist<0 then
      p.anim_f    =1
      p.anim_dist =0
    end
    p.anim_dist+=abs(p.x-px0)+abs(p.y-py0)
    if p.anim_dist>=8 then
      p.anim_dist-=8
      p.anim_f=1-p.anim_f
    end
  else
    p.anim_dist=-1
    p.anim_f   =0
  end
  save_game()
end

function save_game()
  dset(0,p.hp)
  dset(1,p.hp_max)
  dset(2,inv.coins)
  dset(3,inv.bombs)
  dset(5,inv.sword or 0)
  local bt={0,0,0}
  for i=1,#persist_items do
    if(picked_items[persist_items[i]])bt[(i-1)\16+1]|=shl(1,(i-1)%16)
  end
  dset(23,bt[1]) dset(61,bt[2]) dset(62,bt[3])
end

function save_pos()
  dset(6,cur_world.idx or 0)
  dset(7,room_x) dset(8,room_y)
  dset(9,p.x\8) dset(10,p.y\8)
end

function load_game()
  if dget(1)>0 then
    p.hp=dget(0) p.hp_max=dget(1)
    inv.coins=dget(2)
    inv.bombs=dget(3)
    local s=dget(5) if(s>0)inv.sword=s
  end
  local bt={dget(23),dget(61),dget(62)}
  for i=1,#persist_items do
    if(bt[(i-1)\16+1]&shl(1,(i-1)%16)!=0)picked_items[persist_items[i]]=true
  end
  if dget(6)>0 then
    set_world(WL[dget(6)],dget(7),dget(8))
    p.x=dget(9)*8+4 p.y=dget(10)*8+4
  end
end


function draw_flames(buf,ox,oy)
  local ff=anim_t%20<10
  palt(0,false)
  for i=1,room_area do
    if buf[i]==197 then
      spr(197,(i-1)%room_w*8+ox,(i-1)\room_w*8+oy,1,1,ff)
    end
  end
  palt(0,true)
end

function draw_item(it,ox,oy)
  spr(it.id==68 and 100 or it.id,it.x+ox,it.y+oy)
end
function draw_bombs(ox,oy)
  for b in all(bombs) do spr(b.state=="fuse" and 69 or 87,b.x-4+ox,b.y-4+oy) end
end

function draw_hearts()
  local n=p.hp_max\2
  for i=0,15 do
    local v=p.hp-i*2
    spr(i<n and(v>=2 and 85 or v==1 and 102 or 103)or 101,(i%8)*8,(i\8)*8)
  end
end

function draw_player(ox,oy)
  if iframes>0 and iframes%4<2 then return end
  local px,py=p.x-4+ox,p.y-4+oy
  if pickup then
    spr(96,px,py)
    spr(pickup.id,px,py-8)
  elseif attack then
    spr(attack.dir==S and 84 or attack.dir!=N and 83 or player_spr[N][1],px,py,1,1,attack.dir==W)
    local sr=swrct()
    local sc=inv.sword*3+1
    if(attack.dir&5)>0 then
      rectfill(sr.x+3+ox,sr.y+oy,sr.x+4+ox,sr.y+sr.h-1+oy,sc)
    else
      rectfill(sr.x+ox,sr.y+3+oy,sr.x+sr.w-1+ox,sr.y+4+oy,sc)
    end
  else
    spr(player_spr[p.dir==W and E or p.dir][p.anim_f+1],px,py,1,1,p.dir==W)
  end
end


function _draw()
  if game_over then
    cls(0) spr(160,60,16)
    cprint("fairy imelda has saved",36,7)
    cprint("you from death and sent",44,7)
    cprint("you to safety!",52,7)
    cprint("press \142 to continue",64,7)
    return
  end
  if intro then
    cls() map(32,0,0,0,16,16)
    cprint("-- a rumor of hearts  --",32,0)
    local by=48
    for l in all(split("the great evil has been|defeated, but the hero's|most important quest|remains.","|")) do cprint(l,by,0) by+=8 end
    return
  end
  if portal_t>0 then
    cls(0)
    cprint("entering",56,7)
    cprint(portal_msg,64,7)
    return
  end
  if cur_world.no_player then
    setpal(cur_world.palette(cur_world,0,0))
    cls() map(64,0,0,0,16,16)
    setpal()
    cprint("you may kiss the bride!",76,7)
    return
  end
  cls()

  pal(11,131)

  clip(0,24,128,px_h)
  camera(0,-24)

  if scrolling then
    local cur_pal=cur_world.palette(cur_world,room_x,room_y)
    local nxt_pal=cur_world.palette(cur_world,nrrx,nrry)

    local s=scroll_px
    local ox,oy,nx,ny=0,0,0,0

    if     scroll_dir==E then ox=-s; nx=px_w-s
    elseif scroll_dir==W then ox= s; nx=-px_w+s
    elseif scroll_dir==S then oy=-s; ny=px_h-s
    else                      oy= s; ny=-px_h+s
    end

    setpal(cur_pal)
    drwbuf(room_buf,ox,oy)
    draw_flames(room_buf,ox,oy)
    for it in all(room_items)  do draw_item(it,ox,oy) end
    draw_bombs(ox,oy)
    drwe(room_enemies,ox,oy)

    setpal(nxt_pal)
    drwbuf(nrbuf,nx,ny)
    draw_flames(nrbuf,nx,ny)
    for it in all(nritems) do draw_item(it,nx,ny) end
    drwe(nrenem,nx,ny)

    setpal()
    draw_player(ox,oy)

  else
    setpal(cur_world.palette(cur_world,room_x,room_y))

    map(0,0,0,0,room_w,room_h)
    draw_flames(room_buf,0,0)
    for it in all(room_items) do draw_item(it,0,0) end
    draw_bombs(0,0)
    drwe(room_enemies)
    if princess_anim then spr(194,princess_anim.x,princess_anim.y) end
    if #room_enemies==0 and anim_t%30<15 then
      for i=1,room_area do
        if fget(room_buf[i],2) then
          spr(203,(i-1)%room_w*8,(i-1)\room_w*8)
        end
      end
    end

    setpal()
    if cur_world.shop then
      for si in all(cur_world.shop.items) do
        if not(pickup and pickup.id==si.spr) and not(si.cond and not si.cond()) and not si.sold and si.x then
          local c=si.cost if(type(c)=="function")c=c()
          spr(si.spr,si.x,si.y)
          print(c,si.x,si.y+9,inv.coins>=c and 7 or 5)
          if(si.req)print(si.req\2,si.x,si.y+17,p.hp_max>=si.req and 7 or 5)
        end
      end
    end
    draw_player(0,0)

  end

  camera()
  clip()

  map(16,0,0,0,16,3)

  draw_hearts()

  print(inv.coins,81,2,7)
  print(inv.bombs,81,10,7)
  if(inv.sword)spr(({99,112,113})[inv.sword],103,8)
  local nh=cur_world.tag=="ow" and nxths()
  if nh and(room_x!=nh.src_rx or room_y!=nh.src_ry) then
    local dx,dy=nh.src_rx-room_x,nh.src_ry-room_y
    cprint("there's a rumor in the "..(abs(dx)>=abs(dy) and(dx>0 and"east"or"west")or(dy>0 and"south"or"north")),120,7)
  end
  if msg then
    local m=msg.pages[msg.idx] cprint(m,116,7)
  end
end



