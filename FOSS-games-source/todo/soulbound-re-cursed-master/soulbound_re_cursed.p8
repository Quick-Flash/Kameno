
--soulbound by benjamin
--re-cursed by lorraine

--#include spritesheet.lua
--#include map.lua


-- counts orbs
--n=1 for i=0,128*48-1 do tl=mget(i%128,i\128) if tl==2 or tl==226 or tl==210 then n+=1 end end print(n)

--plt=split"0x82,0x8d,0x05,0x03,0x8f,0x82,0x82,0x80,0x02,0x04,0x86,0x0b,0x0f,0x01,0x01"
plt=split"0x01,0x85,0x05,0x03,0x8f,0x00,0x01,0x80,0x8d,0x04,0x86,0x0b,0x0f,0x80,0x01"
plt[0]=0x00
pal(plt,1)
poke(0x5f2e,1)
sfx(42)
for i=0x6000,0x7fff,0x40 do
 memcpy(i,i+rnd(8)-4,64)
end
flip()


cartdata("soulbound_recursed")
diff=dget(0)-1
if diff==-1 then diff=1 end

function change_diff(b)
 if b&0x2>0 then
  diff=min(diff+1,3)
 elseif b&1>0 then
  diff=max(diff-1,1)
 else
  diff=diff%3+1
 end
 menuitem(2,split"mode:⬅️student➡️,mode: ⬅️savvy➡️,mode: ⬅️master➡️"[diff],change_diff)
 menuitem(3,split">altar full heal,>altar 1♥ heal,>permadeath"[diff],change_diff)
 --if not hero.dead then
    --local omhp=hero.mhp
 --if hero then
 -- hero.updhp=hero.mhp
 -- hero.mhp=split"5,5,3"[diff]
 --end
 dset(0,diff)
    --hero.hhp=max(hero.mhp-omhp+hero.hhp,1)
 --end

 return true
end
change_diff(0)


--function p8_export()
--    local str=""
--    for y=0,63 do
--    for x=0,127 do
--        str=str..sub(tostr(mget(x,y),true),5,6)
--    end
--    end
--    printh(str, "@clip")
--end



function key_map(str)
    local tbl={}
    for pr in all(split(str,'\n')) do
        local d=split(pr,'|')
        tbl[d[1]]=split(d[2])
        tbl[d[2]]={d[1]}
    end
    return tbl
end


ddd=key_map[[
1|1,0
2|0,1
3|-1,0
4|0,-1]]

local bgfg=key_map[[
208|5
209|27
210|2
224|90
225|27
226|2
52|90
21|90
64|80
65|81
66|82
67|83
68|84
69|85
70|86
71|87
59|1
48|5
16|5
54|0
206|73
207|6
73|89
6|27
6|26
43|44
31|18
47|126]]

-- id=type,id_a,id_b
-- ids are y*128+x
local switches=key_map[[
318|6,1082
1090|1,1345,1603,958,1086,956,1084,954,1082
4051|1,3801,3929
4071|2,4072
4075|2,4074
3557|1,3304,3306,4844,4846
3561|1,4840,4842,4844,4846
4585|1,3300,3302,3304,3306
4589|1,3300,3302,4840,4842
4563|6,5838
4836|9,4328,3816
3182|9,4330,3818
5732|3,5733,5605
5735|4,5734,5605
5866|5,5605,5605
5181|3,4928,4800
5183|4,4929,4800
5189|3,4931,4800
5191|4,4932,4800
4417|5,4800,4800,4803
5955|2,5954
4402|1,3763,3891
3370|1,4775,4903,4521,4522
3719|1,4101,4101,5007,5007,4113,4113
4614|1,4745,4745,5270,5270,4112,4112
5267|1,4111,4111
4368|1,3599,3599,5003,5003,5265,5265,4103,4103
4621|12,4621,4621,3719,3719,4614,4614,4368,4368,5267,5267
849|3,593,465
850|4,594,465
852|3,596,465
853|4,597,465
855|3,599,465
856|4,600,465
217|5,465,465,468,471
5955|2,5954,5954,1272,1272
5754|2,5625,5625,1145,1145
3237|2,3238,3238,1143,1143
2139|2,2140,2140,1016,1016
4637|1,4893,4893,4641,4641,4502,4758]]

local code_ref=key_map[[
5605|6,97,112,6,5605,5859
4800|6,97,112,113,4803,4161,4163
4803|96,6,112,113,4800
465|6,6,112,6,468,207
468|96,6,6,6,471
471|6,6,112,113,465]]

local cool_door=key_map[[
1082|16,52,0,1,-2,0,0,1084
1084|16,52,0,1,-2,0,0,1086
3680|12,95,23,2,3,0,0,4448
4448|12,95,23,2,3,0,0,3696
3696|12,99,23,2,3,0,0,4464
4464|12,99,23,2,3,0,0,reveal_gem
3936|12,97,23,2,-3,0,0
4704|12,97,23,2,-3,0,0
3952|12,97,23,2,-3,0,0
4720|12,97,23,2,-3,0,0
1086|16,52,0,1,-2,0,0
4200|12,97,23,1,-3,0,0
4202|12,97,23,1,-3,0,0
5859|12,93,32,1,-3,0,1
5838|12,72,32,2,-3,0,0,skele_room
4161|12,58.5,25,-6,2,1,0
4163|12,58.5,25,6,2,1,0,4162
4162|6,58.5,25,1,4,0,0,4802
4802|6,58.5,25,1,7,0,0
207|6,65,0,-15,1,1,0
4508|6,18,27,-6,1,1,0,4502
4502|6,18,27,1,3,0,0,snake_room
4620|6,5,22,1,-14,0,0
4622|6,5,22,1,-14,0,0,leave_snake_room]]

local rearm=key_map[[
3549|1
4308|1]]

function hit_switch(x,y)
    local dat=switches[y*128+x]
    if not dat then
     y-=1
     dat=switches[y*128+x]
    end

    local typ,a,b,c,d=unpack(dat)

    if typ==2 then -- remove switch
        mset(x,y,6)
    else -- toggle switch
        mset(x,y,27-mget(x,y)%2)
    end

    sfx(1)
    shk=3
    smoke(x*8+4,y*8+4,3)

    if typ==9 then -- unlocking gem
        while a do
            local xa,ya=a%128,a\128
            mset(xa,ya,67-mget(xa,ya)\65*3)
            smoke(xa*8+4,ya+8+4,2)
            a,b=b
        end

        -- check completion

        if mget(104,29)+mget(106,29)==67*2 then
            --free_gem()
            sfx(7)
            drama_open(4200)
            drama_open(4202)
            mset(110,24,6)
            mset(100,37,6)

            foreach(split"4704,3952,4720",drama_open)
        end

    elseif typ==3 or typ==4 then -- circle code toggle
        local xa,ya=a%128,a\128
        mset(xa,ya,mget(xa,ya)==6 and 109+typ or 6)
        check_code(b)

    elseif typ==5 then -- code flip
        change(x-1,y)

        while a do
            local xa,ya=a%128,a\128
            local e,f=mget(xa,ya),mget(xa+1,ya)
            mset(xa,ya,mget(xa,ya+1)==6 and 6 or 96)
            mset(xa+1,ya,mget(xa+1,ya+1)==6 and 6 or 97)
            mset(xa,ya+1,e==6 and 6 or 112)
            mset(xa+1,ya+1,f==6 and 6 or 113)
            a,c,d=c,d
        end
        check_code(b)

    else
        if typ==6 then
            drama_open(deli(dat,2))
        end

        local i=2
        while dat[i] do
            a,b=dat[i],dat[i+1] or dat[i]
            i+=2

            local xa,ya=a%128,a\128
            local xb,yb=b%128,b\128

            for yy=ya,yb do
            for xx=xa,xb do
                change(xx,yy)
            end
            end

            --a,b,c=c,d
        end

        if typ==12 then -- snake room

            drama_open(4508)


        elseif typ==2 then
            -- check keylock completions
            if not gem and mget(104,31)+mget(106,31)==89*2 then
                --reveal_gem()
                drama_open(3680)
            end

            if not extra_orb and mget(120,7)+mget(119,8)+mget(121,8)+mget(120,9)+mget(120,8)==24 then
             mset(120,8,207)
             mk_obj(2,120,8)
            end
        end

        chk_snakes()
    end
end

function check_code(i,first)
    local ref=code_ref[i]
    if i==first or not ref then return true end

    local x,y=i%128,i\128
    for i=0,3 do
        local xx,yy=x+i%2,y+i\2
        glow_tile(xx,yy,12)
        if mget(xx,yy)~=ref[i+1] then
            gtl={}
            return
        end
    end

    if first then
        return check_code(ref[5], first)
    elseif check_code(ref[5], i) then
        -- open
        sfx(7)
        for i=6,8 do drama_open(ref[i]) end
        --drama_open(ref[6])
        --drama_open(ref[7])
        code_ref[i]=nil
    end
end

function drama_open(i,sf)
    if not i then return end
    local glow=gtl
    local tm,cx,cy,w,h,hor,pull,nxt=unpack(cool_door[i])
    local x,y=i%128,i\128

    force_cam(cx,cy)

    local k=0
    local m2=meca
    meca=mke()
    meca.upd=function(e)
        if m2 then upe(m2) end

        if glow[1] and e.t<32 then
            gtl=glow
            return
        end
        if e.t%tm==0 then
            local xx,yy,n,nx,ny=x,y
            if hor>0 then
                xx=x+k*sgn(w)
                n,m,nx,ny=h,w,0,1
            else
                yy=y+k*sgn(h)
                n,m,nx,ny=w,h,1,0
            end

            if k>=abs(m) then -- done
                meca,fcam=kl(e)
                if nxt then ((_ENV[nxt] or drama_open)(nxt) or {}).t=tm-1 end
                --print(meca.t)
                --stop()
                return
            end

            if pull>0 then
                mset(xx,yy,0)
                mset(xx,yy+h,69)
            else
                for i=0,n-1 do
                    change(xx+i*nx,yy+i*ny,true)
                end
            end

            if meca==e then sfx(sf or pull>0 and 1 or 13) end
            shk=tm/6

            k+=1
        end

    end

    return meca
end

function change(x,y,nodust)
    local m=mget(x,y)
    local n=bgfg[m][1]

    if n==2 then -- crystal eye
        mk_obj(2,x,y)
        n=5
    end

    mset(x,y,n)
    if not nodust then
        if not fget(n,0) then
            dust(x,y,2)
        else
            smoke(x*8+4,y*8+4,3)
        end

    end
end

function _init()
 ents={}
 fd=4
 t=0

 init_intro()
 --init_game()
 --epilogue()
end

function init_intro()
 cmx,cmy,intro,preintro=unpack2"0,-28,1,1"
 init_game()
 hero.upd=function()
  if not hero.⧗start and btnp(5) or btnp(4) then
   hero.⧗start=16
   sfx(53)
   music(-1,1500)
         local f=function()
          intro=false
         timer=0
          hero.upd=upd_hero
         end
   wt(16,f)

  end
 end

 music(0)
end

function dr_intro()

 set_camera()

 local v=(hero.⧗start or 16)*2

 camera(0,-v*2+32)
 rrectfill(unpack2"0,-4,127,32,0,0")

 local function drw_title(x,y,str)
  local c,ox=0,0
  for v in all(split(str,'|')) do
     if v=="ln" then
    c,ox=0,0
    y+=1
   elseif c then
    rectfill(x+ox,y,x+v-1,y,c)
    ox,c=v
   else
    c=v
   end
  end
 end
 -- title

 if t>20 or hero.⧗start then
  if t==21 then sfx(41) end
  if t<23 and not hero.⧗start then
     apal(13)
     pal(0,0)
    else
     pal(4,12)
    end

  drw_title(unpack2"8,-4,3|4|13|0|41|4|49|0|108|4|115|0|ln|4|4|14|0|40|4|50|0|108|4|113|0|ln|4|4|8|0|10|4|14|0|40|4|44|0|46|4|50|0|108|4|112|0|ln|4|12|8|0|10|12|14|0|39|12|44|0|47|12|50|0|107|12|112|0|ln|3|12|7|0|9|12|14|0|39|12|43|0|107|12|111|0|ln|3|12|7|0|9|12|13|0|16|12|24|0|39|12|43|0|50|12|56|0|58|12|63|0|65|12|74|0|77|12|86|0|88|12|96|0|101|12|111|0|ln|3|13|13|0|15|13|25|0|38|13|43|0|51|13|56|0|58|13|63|0|65|13|75|0|76|13|85|0|87|13|97|0|100|13|111|0|ln|2|13|12|0|15|13|19|0|21|13|25|0|38|13|42|0|51|13|55|0|58|13|62|0|64|13|69|0|71|13|75|0|76|13|80|0|87|13|91|0|93|13|97|0|99|13|104|0|106|13|110|0|ln|2|12|11|0|14|12|25|0|27|12|35|0|38|12|42|0|51|12|55|0|58|12|62|0|64|12|68|0|71|12|74|0|76|12|83|0|86|12|97|0|99|12|103|0|106|12|110|0|ln|2|12|6|0|7|12|11|0|14|12|24|0|27|12|35|0|37|12|42|0|45|12|48|0|50|12|55|0|57|12|62|0|64|12|68|0|77|12|84|0|86|12|96|0|98|12|103|0|105|12|110|0|ln|1|4|6|0|7|4|12|0|14|4|18|0|37|4|41|0|44|4|48|0|50|4|54|0|57|4|61|0|63|4|68|0|80|4|84|0|86|4|90|0|98|4|102|0|105|4|109|0|ln|1|4|5|0|8|4|12|0|14|4|23|0|37|4|48|0|50|4|61|0|63|4|67|0|75|4|84|0|86|4|95|0|98|4|109|0|ln|0|4|5|0|8|4|13|0|15|4|22|0|38|4|47|0|51|4|60|0|63|4|67|0|74|4|83|0|87|4|94|0|99|4|108|0|ln")

  print(unpack2"benjamin + lorraine,26,16,9")

  pal(split"1,10,11,12,13")
 end

 drw_title(unpack2"1,-28,6|4|12|0|ln|4|4|13|0|ln|2|3|3|4|13|0|ln|1|3|2|4|4|0|10|4|13|0|ln|1|4|4|0|10|4|12|0|112|4|113|0|ln|1|4|5|0|111|4|117|0|ln|2|4|8|0|18|3|21|4|24|0|29|4|34|0|37|5|41|0|45|5|49|0|56|4|66|0|72|3|73|5|77|4|78|0|83|5|88|0|91|4|95|0|96|5|101|0|102|5|107|0|110|4|121|0|ln|3|4|10|0|16|3|17|5|20|3|22|4|26|0|29|4|33|0|36|5|37|3|38|5|41|0|44|5|45|3|46|5|49|0|56|4|57|2|58|4|67|0|70|3|71|5|78|4|80|0|83|5|84|3|85|5|87|0|90|4|95|0|96|5|97|2|98|5|108|0|115|4|122|0|ln|4|4|10|5|12|0|15|5|18|0|22|3|23|4|27|0|31|4|33|0|38|5|41|0|46|5|49|0|58|4|60|0|64|4|67|0|69|5|72|0|76|5|79|4|81|0|85|5|87|0|92|4|95|0|98|5|101|0|105|5|109|0|112|4|115|0|119|4|124|0|ln|6|4|9|5|13|0|14|3|15|5|17|0|24|4|27|0|30|4|32|0|38|5|41|0|46|5|49|0|58|4|60|0|64|4|66|0|69|5|71|0|78|5|79|4|81|0|84|4|85|5|86|0|92|4|95|0|98|5|101|0|106|5|110|0|112|4|114|0|121|4|124|0|ln|7|2|8|4|9|5|13|0|14|5|17|0|24|4|28|0|29|4|32|0|38|5|41|0|46|5|49|0|58|4|61|0|63|4|65|0|68|3|69|5|71|0|78|5|79|4|82|0|83|4|85|3|86|0|92|4|95|0|98|5|101|0|107|5|110|0|111|4|114|0|122|4|125|0|ln|8|2|9|5|13|0|14|5|17|0|25|4|28|0|29|4|31|3|32|0|38|5|41|0|46|5|49|0|58|4|66|0|68|5|71|0|79|4|82|0|83|4|85|3|86|0|92|4|95|0|98|5|101|0|107|5|110|0|111|4|114|0|122|4|125|0|ln|9|5|13|0|14|5|17|0|25|4|28|0|29|4|31|3|32|0|38|5|41|0|46|5|49|0|58|4|60|0|62|4|67|0|68|5|71|0|79|4|82|0|83|4|85|3|86|0|92|4|93|5|95|0|98|5|101|0|107|5|109|4|110|0|111|4|114|0|122|4|125|0|ln|1|2|2|0|9|3|10|5|13|0|14|5|17|0|25|4|27|0|29|4|31|3|33|0|38|5|41|0|46|5|49|0|58|4|60|0|64|4|67|3|68|4|69|5|71|0|79|4|81|0|83|4|85|3|87|0|92|5|95|0|98|5|101|0|107|5|109|4|110|0|111|2|115|0|121|2|124|0|ln|1|2|3|0|9|3|11|5|13|0|14|3|18|0|25|2|27|0|30|2|33|3|34|0|38|5|41|0|46|2|47|5|49|0|58|2|60|0|65|2|67|3|68|2|70|5|72|0|79|2|81|0|84|2|86|3|88|0|92|2|93|5|95|0|98|2|99|5|101|0|107|2|108|4|109|0|112|2|113|4|115|0|121|2|124|0|ln|0|2|9|3|12|5|13|0|15|3|18|2|20|0|24|2|26|0|30|2|34|3|35|0|38|2|41|0|46|2|49|0|55|4|56|0|58|2|60|0|65|2|67|0|69|2|74|0|78|2|80|0|84|2|88|3|89|0|92|2|95|0|98|2|101|0|106|2|108|4|109|0|112|2|113|4|115|2|117|0|121|2|123|0|ln|0|2|9|3|12|0|16|3|17|2|20|4|22|2|25|0|31|2|42|0|46|2|51|0|54|4|56|0|58|2|61|0|64|2|66|0|70|2|79|0|85|2|96|0|98|2|101|0|106|2|107|4|108|0|113|2|116|4|117|2|122|0|ln|1|2|8|3|11|0|17|2|20|4|22|2|23|0|32|2|43|0|46|2|50|4|55|0|58|2|64|0|71|2|77|0|86|2|97|0|98|2|100|0|105|2|106|4|107|0|114|2|120|0|ln|104|2|105|4|106|0|ln|103|2|105|0|ln|102|2|104|0|ln|102|2|103|0")
 apal()

 camera(0,v*2)
 rrectfill(unpack2"0,180,127,32,0,0")

 if t>32 and t%16>4 and not hero.⧗start then
  camera()
  print(unpack2"press ❎ to start,30,118,13")
 end

end




function init_game()
 ents={}
 t,gem,obj=0
 snakes={}
 shk=0
 chkpnts={}

 --
 upd=function()
     gtl={}
     if meca then
      upe(meca)
      return
     end
     foreach(ents,upe)
     foreach(chkpnts,upd_chkpnt)
     --chk_trigs()
 end
 mdr=dr_game


 -- scan
 for x=0,127 do for y=0,47 do
  local tl=mget(x,y)
  if tl==23 then
   mk_hero(x,y)
   mset(x,y,0)
  end
  if fget(tl,3) then
   mk_obj(tl,x,y)
   mset(x,y,0)
  end
  if fget(tl,5) then
   mk_mon(tl,x,y)
   mset(x,y,0)
  end
 end end



 --
 --fd=4
 fad(0,16)

end


function mk_mon(n,x,y)
 local e=mke(n,x*8,y*8)
 maptbl("hp,hurt,s,frict,brd",{
    2,function()end,1,.85,0
 },e)

 -- cobra
 if n==194 then

  e.phys=true
  e.mon=true
  e.hurt=function(src)
   e.vx=sgn(e.x-src.x)*4
  end
  e.upd=function()
   e.fr=194+(t/8)%2
            wander(e,.5)
  end
  --e.brd=0
 end

 -- skeleton
 if n==196 then
     e.fr=0
  e.phys=true
  e.mon=true
  e.hurt=function(src)
   e.vx,e.⧗prep=sgn(e.x-src.x)*4
   e.⧗cd=60+rand(60)
  end
  e.upd=function()
   if e.⧗prep then
    if e.⧗prep==1 then
     ske_shoot(e)
     e.vy-=3
    end
   else
    wander(e,.5)
    if is_in_cam(e)
       and not e.⧗cd
       and e.flx==(e.x>hero.x) then
        maptbl("aim,⧗prep,⧗cd",{
         atan2(hero.x-e.x,hero.y-e.y),
         25,
         80+rand(80)
        },e)
        -- e.aim=atan2(hero.x-e.x,hero.y-e.y)
    -- e.⧗prep=25
    -- e.⧗cd=80+rand(80)
    end
   end
  end

  e.dr=function(e,x,y)
   local wfr=flr((e.x/2)%4)
   if not ecol(e,0,1) then
    wfr=1
   end
   if e.⧗prep then
    wfr=0
   end
   if wfr>=1 and wfr<3 then
    y-=1
   end
   spr(197+wfr,x,y,1,1,e.flx)
   spr(196,x+flr(wfr/2)*e.s,y-4,1,1,e.flx)
  end
 end

 -- clarence hilford
 if n==24 then
  cla=maptbl("fr,flx,dr,cla,upd,brd",{
        0,true,dr_hero,true,
        function(e) -- upd
     e.wfr=(2-e.x/4)%4
     if not hero.dead then
        e.wfr=0
        local hdx=hero.x-e.x
        local hgem=obj==32
        e.flx=not gem and not hgem and hdx<0 and hdx>=-24
        if hgem and hdx>0 and hdx<24 and hero.y<80 then
         cla_shoot()
        end
       end
    end
    },e)
 end

 -- car
 if n==123 then
  car=maptbl("fr,dp,dr,hp",{
     0,0,function(e,x,y)
      spr(102,x,y-8,6,2)
      add(lights,{x-(epi and 16 or 3),y+1,epi and 24 or 8})
     end
    },e)
 end
end

function is_in_cam(e,ma)
 ma=ma or 0
 local dx=e.x-cmx
 local dy=e.y-cmy
 return dx>ma and dx<120-ma and dy>ma and dy<120-ma
end

function ske_shoot(sk)
 sfx(30)
 local e=mke(201,sk.x,sk.y)
 --local dx=hero.x-sk.x
 --local dy=hero.y-sk.y
 --local an=atan2(dx,dy)
 maptbl("vx,vy,alp,brd,shot,life,blk",
  {cos(sk.aim),sin(sk.aim),unpack2"4,0,1,160,16"}
    ,e)
end


function wander(e,spd)
 if not ecol(e,0,1) then
  e.y+=1
  return
 end
 e.x+=e.s*spd
 local npx=(e.x+4+e.s*4)\8
 local py=e.y\8
 if fg(npx,py) or not fg(npx,py+1) then
  e.s*=-1
  e.flx=e.s<0
 end
end


function epilogue()
    if obj~=32 then retry() return end

    music(10)
    epi=true

    fad(0,16)

    t=0

    mdr=function()


        for i,v in pairs(split"0,0,77,0,94,0,0,0,0,0,0,93,0,0,109,0,0,93,0,93,0,77,0,94,0,0,0,0,0,94,0,94,0,0,0,0,78,0,0,0,0,0,94,0,93,0,0,0,0,0,0,94,0,0,0,0,93,0,0,0,0,0,77,109,0,0,93,0,0,93,0,0,0,94,0,0,0,0,0,0,94,0,0,0,0,0,0,109,0,0,0,0,77,0,94") do
            spr(v-1,i%16*8,i\16*8)
        end

        dr_game()

        camera()

        --set_camera()
        --dr_lights()
        --camera()

        --camera(-128,16)
        --dre(car)

        for i,s in ipairs(split"0 the gem is now yours! ,0 soulbound you may be ,0 but that won't stop you from ,0 robbing the ultra-rich... ,,0 congratulations! ") do
            local t=min(t,440)-i*64
            if t>=0 and t<60 then
                print(s,66-#s*2,28,(t<2 or t>=58) and 12 or 13)
            end
        end

        if t>=400 then
            print("0    "..hero.orbs.."/15 ",unpack2"42,88,13")
            spr(unpack2"2,46,87")
            print("0 ⧗ "..get_timer().." ",unpack2"42,96,13")
            print("0    "..hero.deaths.." ",unpack2"42,104,13")
            pal(5,13)
            spr(unpack2"196,45,103")
            apal()
        end
    end
end




function cla_shoot()
 --meca=mke()
 cla.⧗shoot=16
 sfx(18)
 hero.vx,meca=4
 drop()


 local grab=function()
  cla.obj=32
  gem=kl(gem)
    mvt(cla,0,72,-1,black)
  cla.flx=true
 end
 local f=function()
  mvt(cla,gem.x,gem.y,-1,grab)
 end

 hero_die()
 wt(32,f)


end

function drive()

 hero.dr,hero.upd=nil
 if hero.rod and cla.upd then
  if gem then return use_rod(drive) end
    mvt(car,10,72,4,function()
        sfx(40) kill_cla() wt(16,drive) end)
 else
    mvt(car,-80,72,24,black)
 end
 sfx"39"
end


function mk_hat(fr,from)
 local e=mke(fr)
 maptbl("x,y,vx,vy,we,life,blk,frict",{
  from.x,from.y,from.vx*1.4,unpack2"-3,.1,24,8,.85"
 },e)
end



function retry()
 if lchkpnt and (not hero.dead or diff<=2) then
  if cla.obj then
     kl(cla)
     mk_mon(unpack2"24,6,9")
     mk_obj(unpack2"32,0,0")
    end
    --local rod,orbs=hero.rod,hero.orbs

  maptbl("x,y,dr,hhp,fr,dead",{
     lchkpnt.til%128*8,lchkpnt.til\128*8-8,dr_hero,hero.mhp,0
    },hero)

  --kl(hero)
    --mk_hero(lchkpnt.til%128,lchkpnt.til\128-1)
    --hero.rod,hero.orbs=rod,orbs

    if gem then gem.x,gem.y=hero.x,hero.y end
    fd=6
  fad(0,16)
 else
  run()
 end

end

function wt(t,f)
 local e=mke()
 e.nxt=f
 e.life=t
end

function fad(n,tempo,nxt)
 local sn=fd
 local f=function(e)
  fd=sn+(n-sn)*e.t/tempo
 end
 loop(f,tempo,nxt)
end


function mk_hero(px,py)
 hero=mke(0,px*8,py*8)

 maptbl("upd,dr,bncx,bncy,mhp,brd,orbs,phys,we,lp,wfr,deaths",{
    upd_hero,
    dr_hero,
    function(e)
   e.vx=0
   if e.vy>0 and not obj then
    e.vy=0
    if t%8==0 and not hg then
     sfx(50)
     dust(cpx,cpy,1)
    end
   end
  end,
  function(e)
   if e.vy<-1 then
    head_bump(cpx,cpy)
   end
   if e.vy>=1 then
    sfx_step()
   end
   e.vy=0
  end,
  --split"5,5,3,2"[diff],
    unpack2"5,0,0,1,.25,1,0,0"
 },hero)

 hero.hhp=hero.mhp
end



function sfx_step()
 local n=10
 local px=hero.x\8
 local py=hero.y\8
 if fget(mget(px,py),4) or fget(mget(px,py+1),4) then
  n=11
 elseif fget(mget(px,py+1),6) then
  n=12
 end


 sfx(n)
end



function trap_shoot(x,y,d)

 local e=mke(248+d,x,y)
 local spd=4
 e.vx=ddd[d+1][1]*spd
 e.vy=ddd[d+1][2]*spd
 e.shot=true
 local ghost=true
 e.upd=function()
    local x,y=(e.x+4)\8,(e.y+4)\8
  local tl =mget(x,y)

    if atk_mons(e.x+4,e.y+4,e) then
        kl(e)
  elseif fget(tl,0) then
   if not ghost then
      maptbl("life,vy,we,vx,frict,alp,fr,upd,shot",
         split"16,-4,.25,-.5,.9,4,248",
         e)

       sfx"52"

         slash(x,y)
   end
  else
   ghost=false
  end
 end

end


function upd_hero(h)
 timer+=0x.0001
 menuitem(4,"⧗ "..get_timer())

 if h.⧗frz then
  return
 end
 h.vx*=.85
 if hero.dead then
  return
 end

 --if h.updhp then
 -- hero.hhp,h.updhp=max(hero.mhp-h.updhp+hero.hhp,1)
 -- hero.⧗show_hearts=80
 --end

 hg=ecol(h,0,1)
 if hg then
    h.⧗coy=1
 else
    hg=h.⧗coy
 end


 hr=not obj and ecol(h,1,0)
 hl=not obj and ecol(h,-1,0)

 local x,y=h.x,h.y

 -- run
 function hmov(n)
  local k=n*2
  if h.⧗lock then
   k*=1-h.⧗lock/24
  end
  pmov(h,mid(-2,k,2),0)
  h.flx=n<0
  if hg and flr(h.wfr*4)%8==0 then
   sfx_step()
     smoke(x+4,y+7)
  end
  h.wfr=(h.wfr+1/4)%4
 end

 if btn(0) then hmov(-1)
 elseif btn(1) then hmov(1)
 else
  h.wfr=0
 end
 if not hg then
  h.wfr=h.vy>0 and 3 or 2
 end

 -- jump
 if btnp(4) then
     if hg then
      sfx(5)
      h.vy,h.⧗coy=-4.25
        smoke(x+4,y+7,3)
     elseif hr or hl then
      sfx(5)
      h.vy,h.⧗coy=-3
      h.vx=2*(hr and -1 or 1)
      h.⧗lock=24
        smoke(x+(hr and 7.5 or 0),y+4,3)
     end
 elseif (hr or hl) and h.vy>1 then
  h.vy*=.75
  if rnd()<.2 then
        smoke(x+(hr and 7.5 or 0),y+4)
    end
 end


 -- hpx
    hpx=(h.x+4)\8
    hpy=(h.y+4)\8

 -- traps
 for i=0,3 do
  for k=1,16 do
   local nx=hpx+ddd[i+1][1]*k
   local ny=hpy+ddd[i+1][2]*k
   local tl=mget(nx,ny)

   if not is_in_cam({x=nx*8,y=ny*8},0) then
    break
   end


   if tl==246 then

    local dx=nx*8-cmx
    local dy=ny*8-cmy
    --glow_til(nx,ny,8,15)
    sfx(51)
    mset(nx,ny,247)
    trap_shoot(nx*8,ny*8,(i+2)%4)

        if rearm[ny*128+nx] then
            mke().upd=function(e) if e.t>=192 then sfx(49) mset(nx,ny,246) kl(e) end end
        end

   elseif fget(tl,0) then
    break
   end
  end
 end


 -- orbs
 for e in all(ents) do
    if e.orb and ecole(e,h,6) then
        h.orbs+=1
      h.⧗show_orbs=80
        sfx(48)
        smoke(e.x+4,e.y+4,4)
        sparkle(e.x,e.y)
        kl(e)

        emote_sp(0x02)
    end
 end

 -- scan action
 action,danger=nil
 if hg then
   local res
     for e in all(ents) do
      if e.obj and ecole(e,h,0x08.0001) then
         res=e
        elseif e.mon and ecole(e,h,16) then
         danger=not h.rod
        end
     end

     if not danger then
        if res then
            action=maptbl("name,f",{"take",function() grab(res) end})
        end

        if not res or (res.x+4)\8~=hpx then
            local acts={
             [101]={"read",read_tablet},
             [26]={"push",hit_switch},
             [27]={"pull",hit_switch}
            }

            local act=maptbl("name,f", acts[mget(hpx,hpy)] or acts[mget(hpx,hpy-1)] or ecole(hero,car,24) and {"drive",drive} or ecole(hero,cla,16) and (hero.x<cla.x)==cla.flx and not cla.dead and {"talk",talk_cla} or {})

            if act.name then action=act end
        end
     end

    -- htl=mget(hpx,hpy)
    -- if htl==101 and hg then
    --  action={name="read",f=function() read_tablet(hpx) end }
    -- end
    -- for i=0,1 do
    --  local tl=mget(hpx,hpy-i)
    --  if tl==26 or tl==27 then
    --   local n=tl==26 and "push" or "pull"
    --   action={name=n,f=function() hit_switch(hpx,hpy-i) end}
    --  end
    -- end
  --if ecole(hero,cla,16) and (hero.x<cla.x)==cla.flx and not cla.dead then
  -- action={name="talk",f=talk_cla}
    --elseif ecole(hero,car,24) then
  -- action={name="drive",f=drive}
  --end
    --
    --
  --local res=nil
    --for e in all(ents) do
    -- if e.obj and ecole(e,h,9) then
    -- res=e
    -- elseif e.mon and ecole(e,h,16) then
    --  h.danger=not h.rod
    --    action=nil
    -- end
    --end
    --if res and not h.danger then
    -- action={name="take",f=function()grab(res)end}
    --end

 end


 -- use
 if btnp(5) and not h.⧗sword then
  if action then
   action.f(hpx,hpy)
   action=nil
    elseif h.rod then
   if hg then
    use_rod()
   end
  elseif obj and hg then
   use_obj()
  else
      use_machete()
  end

 end

 -- col monster
    chk_hero_col()

 -- grab/drop
 if hg and obj and btnp(3) then
  drop()
 end


 -- chkpnts
 for d in all(ddd) do
  local x,y=(x+4)\8+d[1],(y+4)\8+d[2]
    if mget(x,y)==9 and (not gem or h.rod) then
     chkpnt(x,y)
    end
 end

end

function upd_chkpnt(s)
 s.t+=1

 if t%2==1 then
     add(s.tbl,{s.t,rnd(2.5)-rnd(2.5),.5+rnd()})
     if s.tbl[12] then deli(s.tbl,1) end
    end
end

function dr_chkpnt(s)
    local x,y=s.til%128*8,s.til\128*8
    local fx,fy=x+3,y-3
    circfill(fx,fy,2,12)

  for d in all(s.tbl) do
        local a,b,c=unpack(d)
        a-=s.t
        circfill(fx+b,fy+c*a,0x2.ffff+a*.4)
    end

    circfill(fx,fy,1,13)

  for d in all(s.tbl) do
        local a,b,c=unpack(d)
        a-=s.t
        circfill(fx+b,fy+c*a,0x1.ffff+a*.4)
    end

    add(lights,{fx,fy,32+4*cos(t*0.01)})
end

function chkpnt_til(s)
  pal(1,12)
    spr(9,s.til%128*8,s.til\128*8)
    apal()
end

function chkpnt(x,y)
    local til=y*128+x
    if chkpnts[til] then return end

    sfx(43)

    lchkpnt={
        t=0,
        tbl={},
        til=til
    }
    chkpnts[til]=add(chkpnts,lchkpnt)

  if hero.hhp<hero.mhp then
        if diff==1 then
            hero.hhp=hero.mhp
        else
            hero.hhp+=1
        end

        hero.⧗heal=40
        emote_sp(0xf1)
    end
  hero.⧗show_hearts=80
end

function hit_hero(from)
 maptbl("⧗hurt,⧗show_hearts,⧗lock",split"40,80,16",hero)
 hero.hhp-=1
 hero.vx+=sgn(hero.x-from.x)*4
 hero.vy-=3

 if hero.hhp==0 or false then
  hero.⧗hurt=hero_die()
    wt(60,black)
 else
  sfx(27)
 end

end

function chk_hero_col()
 if hero.⧗hurt then
  return
 end

 for e in all(ents) do
  if (e.mon or e.shot) and ecole(e,hero,6) then
     hit_hero(e)
     kl(e.shot and e or {})
    end
 end
end

function black()
 fad(4,16,cla.dead and epilogue or retry)
end

function hero_die(w,nxt)

 sfx(31)
 hero.dead=true
 hero.deaths+=1
 local f=function()
  hero.dr=function(e,x,y)
   spr(30,x+4,y+1)
  end
  hero.fr=62
 end
 wt(14,f)
 mk_hat(46,hero)

end

function read_tablet(px)

 adv_talk(hero,key_map[[
35|0 "fre of its p_.er ,0 hman!ty ma" re_t agan ,0 for 1.0 yars"
52|0 "begone ye who come here ,0 ware of the curse ,0 of the soulbound"
73|0 "the wise will adjust ,0 their life's hardship ,0 in the choice of pausing"
68|0 "with a vision unimpeded ,0 one only need look"
59|0 "in the scepter a vision ,0 to be found in the guts ,0 which held it first"
86|0 "immured souls musn't waste ,0 the altar beckons ,0 if one would pause and see"
8|0 "starry-eyed guardians ,0 make no obstacle"
114|0 "bow down ,0 free yourself ,0 of any burdens"
107|0 "a symbol to be attained ,0 but changing the base ,0 makes no great difference ,0 without subversion" ]][px] or {" i can't read this "})
end


function adv_talk(e,a,tcl)

 local i,hold=1
 local h={""}
 meca=mke()
 meca.upd=function()
  local p=a[1]
    if btn(5) then t=t\2*2+2 end
    hold=(hold or i<#p) and btn(5)

  if i<#p and t%2==0 then
   i+=1
   if t%4==0 then
    local n=rand(8)
    if tcl==11 then
     n+=8
    end
    sfx(17,nil,n,1)
   end
   e.⧗talk=4
  end
  h[#h]=sub(p,1,i)
  --log(i)
  if i==#p then
   if #a>1 then
       i=0
       del(a,p)
       add(h,"")
   else
    e.⧗talk=nil
    if not hold and (btn(4) or btn(5)) then
        kl(meca)
        meca=nil
    end
   end
  end
 end
 meca.dr=function()
    for i=1,#h do
      local s=h[i]
      print(s,cmx+66-#s*2,cmy+60-#h*4+i*8,tcl or 13)
    end
 end

end

function brd_b(f,x,y)
 apal(0)
 f(x+1,y)
 f(x-1,y)
 f(x,y+1)
 f(x,y-1)
 apal()
 f(x,y)
end


function talk_cla()

 adv_talk(cla,split(gem and "0 bring the gem! ,0 quick! " or "0 the gem is in the temple ,0 the entry is hidden ,0 in the jungle to the east ,0 mind the snakes! "),5)

end

function loop(f,n,nxt)
 local e=mke()
 e.upd=f
 e.life=n
 e.nxt=nxt
 return e
end



function drop()
 sfx(8)
 local hpx=flr(hero.x/8+.5)
 local hpy=flr(hero.y/8+.5)
 local ob=mk_obj(obj,hpx,hpy)
 hero.busy,obj=true


end



function atk_mons(x,y,src)
 for e in all(ents) do
  if e.hp then
   local dx=e.x+4-x
   local dy=e.y+4-y
   if abs(dx)<8 and abs(dy)<8 then

    e.⧗hit=10
    e.hp-=1
    if e==cla then
     kill_cla()
     return
    end

    if e.hp<=0 then
     sfx(29)
     destroy_mon(e)
    else
     sfx(28)
     e.hurt(src)
    end

        frz=true

    return e
   end
  end
 end
end

function use_machete()

 hero.⧗sword=8
 hero.⧗frz=8
 local s=hero.flx and -1 or 1

 local hx,hy=hero.x+4+s*8,hero.y+4
 local px,py=gemify(hx,hy)

 hero.vy=0

 local mon=atk_mons(px,py,hero)

 if hx~=px then
     mon=mon or atk_mons(hx,hy,hero)
 end

 px\=8
 py\=8
 slash(px,py)

 -- push back and sound
 if not mon then
     if fg(px,py) then
      sfx(14)
      glow_til(px,py)
      hero.⧗lock=4
      hero.vx=-s*.5
     else
      sfx(9)
     end
 end

 --show(px,py)

 --


end

function destroy_mon(e)
 kl(e)
 local s=mke(242,e.x,e.y)
 s.upd=function()
  s.fr=242+s.t/2
  s.we=-.2
  if s.t==8 then
   kl(s)
  end
 end

 for i=0,3 do
  local p=mke()
  p.dr=function(e,x,y)
   pset(x,y,5)
  end
  p.life=16+rand(8)
  --p.blk=8
  p.we-=.05+rnd(.15)
  p.x=e.x+rnd(8)
  p.y=e.y+rnd(8)
  p.frict=.95

 end

end



function kill_cla()
 sfx(27)
 maptbl("dead,vx,frict,t,upd",split"1,2,.8,0",cla)

 cla.dr=function(e,x,y)
  if cla.t>16 then
   spr(61,x,y)
   spr(3,x-4,y+1)
  else
      spr(56,x,y)
      spr(3,x-1,y+e.t/8-5)
  end
 end
 mk_hat(116,cla)
end


function fg(px,py,fl)
 return fget(mget(px,py),fl or 0)
end


function use_obj()

 if obj==33 then -- flute
  sfx(3)

    local cx,cy=13,36
    local dx,dy=hero.x/8-cx,hero.y/8-cy

    for s in all(snakes) do
        --if s.x
        local sdx,sdy=s.x-cx,s.y-cy
        if sgn(sdx)==sgn(dx) and abs(dx)>=abs(dy) or sgn(sdy)==sgn(dy) and abs(dy)>abs(dx) then
            move_snake(s)
        end
    end

  chk_snakes()

  local e=mke(74+rand(2),hero.x,hero.y)
  e.brd=0
  e.life=24
  e.blk=8
  e.we=-.12
  e.frict=.85
  e.vx=(rand(2)+1)*(hero.flx and -1 or 1)
 end
end

function use_rod(nxt)
    if gem then
      sfx(46)
        gem.obj = mvt(gem,hero.x,hero.y,-4,function()
            gem=kl(gem)
            obj=32
            hero.busy=true
            if nxt then nxt() end
        end)
    end
end

function grab(e)

 if obj then
  e.fr,obj=obj,e.fr
  if e.fr==32 then
   gem=e
  end

 else
  obj=e.fr
  kl(e)
 end

 if obj==32 then
  gem=nil
 elseif obj==34 then
     hero.rod,obj=true
     plt[14]=0x03
    menuitem(1,"rejoin altar",black)
    sfx"55"
 else
  sfx"4"
 end
end


function ecole(a,b,ma)
 local dx=a.x-b.x
 local dy=a.y-b.y
 return abs(dx)<ma and abs(dy)<ma
end


function dr_hero(e,x,y)
 if not e.wfr then
  e.wfr=0
 end
 local s=e.flx and -1 or 1
 local dy=e.wfr>=2 and -1 or 0

 -- swords
 if e.⧗sword then
  local c=(e.⧗sword/8)^3
  clip(x+s*10-4-cmx,y-cmy,16,8)
  spr(58,x-sin(c/2)*8*s,y,1,1,e.flx)
  clip()
 end

 -- hands
 local ob=obj or e.rod and 34
 if e.cla then ob =e.obj end
 if ob then
  local a={0,0,-3,-2}
  local b={0,1,1,1}
  local ddx=b[1+flr(e.wfr)]
  local ddy=a[1+flr(e.wfr)]
  spr(ob,x+s*(3+ddx),y+ddy,1,1,e.flx)
 end

 -- body
 local hx=0
 local bfr=39
  bfr+=e.wfr
 if not hg and (hl or hr) and e.vy>0 then
  bfr=55
 end
 if e.cla then
  if e.⧗shoot then
   bfr=57
   hx+=2
  else
      pal(10,7)
      pal(9,7)
     end
 end
 spr(bfr,x,y+dy,1,1,e.flx)

 if e.cla then
  apal()
 end

 -- head
 local hy=0
 for i=1,4 do
  if not ecol(e,0,hy-1) then
   hy-=1
  else
   break
  end
 end
 local hfr=e.dead and 30 or 23
 if e.cla then
  hfr=24
 end
 if e.⧗talk then
  hy+=(t/4)%2
 end
 spr(hfr,x+hx+s,y+dy+hy,1,1,e.flx)

 -- act
 if action and not e.cla then
  local s="❎:"..action.name
  print(s,x+3-#s*2,flr(y)+sin(t/32)-10.5,13)
 end

end

function emote_sp(sp)
    loop(nil,40).dr=function(e,xx,yy)
        e.brd=0
        if e.t<30 or t%2==0 then
        local y=hero.y-8-e.t*.25
        print('+',hero.x+xx-2,y+yy,13)
        spr(sp,hero.x+xx+2,y+yy-2)
        end
    end
end



function mke(fr,x,y)
 local e={
  fr=fr or 0,
  x=x or 0,
  y=y or 0,
  ww=6,hh=8,
  vx=0,vy=0,we=0,t=0,
  frict=1,dp=1,
 }

 e.bncx=function()
  e.vx*=-.75
 end
 e.bncy=function()
  e.vy*=-.75
 end

 add(ents,e)
 return e
end

function upe(e)
 e.t+=1
 if e.upd then e.upd(e) end

 -- fall
 if e.fall then
  if not ecol(e,0,1) then
   e.y+=1
  end
 end


 -- phys
 e.vx*=e.frict
 e.vy*=e.frict
 e.vy+=e.⧗coy and 0 or e.we
 if e.phys then
  pmov(e,e.vx,e.vy)
 else
  e.x+=e.vx
  e.y+=e.vy
 end

 -- counters
 for v,n in pairs(e) do
  if sub(v,1,1)=="⧗" then
   n-=1
   e[v]= n>0 and n or nil
  end
 end

 -- loop
 if e.lp and gem_active() then
    e.x,e.y=gemify(e.x+4,e.y+4)
    e.x=e.x-4
    e.y=e.y-4
 end

 --  tweens
 if e.twc then
  local c,f=min(e.twc+1/e.tws,1)
  cc=e.twcv and e.twcv(c) or c
  e.x=e.sx+(e.ex-e.sx)*cc
  e.y=e.sy+(e.ey-e.sy)*cc
  if e.jmp then
   e.y+=sin(c/2)*e.jmp
  end
  e.twc=c
  if c==1 then
   f,e.twf,e.twc,e.jmp,e.twcv=e.twf
   if f then
    f()
   end
  end
 end

 if e.sparkle and rnd(40)<1 then
    sparkle(e.x,e.y)
 end

 -- life
 if e.life then
  e.life-=1
  if e.blk and e.life<=e.blk then
   e.invis=e.life%4<2
  end
  if e.life<=0 then kl(e) end
 end
end


function mvt(e,tx,ty,n,f)
 e.sx=e.x
 e.sy=e.y
 e.ex=tx
 e.ey=ty
 e.twc=0
 e.tws=n
 e.twf=f
 if n<0 then
  dx=e.ex-e.sx
  dy=e.ey-e.sy
  e.tws=-sqrt(dx^2+dy^2)/n
 end
end


function dre(e)

 if e.invis or e.dp!=dp or (e.⧗hurt and t%2==0) then
  return
 end

 local fr=e.fr
 local x=e.x
 local y=e.y

 if e.float then
  y+=.5+sin(t/40)
 end
 if e.leaf then
  x+=.5+sin(e.t/16)*2
 end
 if e.alp then
  fr=fr+(t/4)%4
 end



 local dr=function(e,x,y)
     if fr>0 then
      spr(fr,x,y,1,1,e.flx)
     end
     if e.dr then
      e.dr(e,x,y)
     end
 end

 if e.brd then
  -- with outline
  brd_b(function(x,y) dr(e,x,y) end,x,y)

    local mx,my=x\8,y\8+1
    map(mx,my,mx*8,my*8,2,1,1)
 end

 if e.taint then
  apal(e.taint)
 end

 if e.⧗hit and (e.⧗hit%4<2 or e.⧗hit==10) then
  apal(12)
 end





 if e.lp and gem and not fcam then
  for dx=-1,1 do
    for dy=-1,1 do
   dr(e,x+dx*128,y+dy*128)
  end
    end
 else
  dr(e,x,y)
 end

 if e.light then
  add(lights,{x+3.5,y+3.5,e.light+2*cos(t*0.015)})
 end


 apal()

end


function pmov(e,vx,vy)

 if ecol(e) then
  return
 end


 e.x+=vx
 while ecol(e) do
    if not ecol(e,0,-1) then
     e.y-=1
    elseif not ecol(e,0,-2) then
     e.y-=2
    else
   e.x-=sgn(vx)
     e.bncx(e)
    end
 end

 e.y+=vy
 while ecol(e) do
  e.y=e.y\1-sgn(vy)
--  e.y-=sgn(vy)
        e.bncy(e)
 end

end

function ecol(e,dx,dy)
 local f=pcol
 if e==hero and gem_active() then
     f=lpcol
 end


 act=e
 f=f or pcol
 dx = dx or 0
 dy = dy or 0
 local a=split"-.5,0,-.5,1,.5,1,.5,0"
 for i=0,3 do
  local x=e.x+4+a[i*2+1]*(e.ww-1)+dx
  local y=e.y+a[i*2+2]*(e.hh-1)+dy
  if f(x,y,i) then
   return true
  end
 end
 return false
end

function pcol(x,y)
 if x<0 or y<0 or x>=1024 or y>384 then
  return true
 end

 local res=mcol(x/8,y/8)
 if res then
  cpx=flr(x/8)
  cpy=flr(y/8)
 end
 return res
end

function lpcol(x,y)
 return pcol(gemify(x,y))
end

function gemify(x,y)
    if gem_active() then
        local gx=mid(gem.x-64,0,896)
        local gy=mid(gem.y-64,0,256)
        x=gx+(x-gx)%128
        y=gy+(y-gy)%128
    end
    return x,y
end


function mcol(x,y,fl)
 fl=fl or 0
 return y>=48 or fget(mget(x,y),fl)
end


function impulse(e,an,spd)
 e.vx+=cos(an)*spd
 e.vy+=sin(an)*spd
end

function head_bump(x,y)

 slash(x,y)

end


function slash(x,y)

 -- herb
 if fg(x,y,4) then
  mset(x,y,1)
  for i=0,3 do
   local e=mke(45,x*8+4,y*8+4)
   impulse(e,.125+i/4,1)
   e.vy-=2+rnd(2)
   e.we=.1+rnd(.1)
   e.frict=.97
   e.life=16+rand(16)
   e.blk=8
   e.t=rand(128)
   e.leaf=true
   e.flx=i%2==0
  end
 end

 -- stone / dirt
 if fg(x,y,2) then
  sfx(6)
  for i=0,3 do
   local e=mke(14,x*8+4,y*8+4)
   impulse(e,.125+i/4,1.5)
   e.vy-=2
   e.we=.2+rnd(.2)
   e.frict=.97
   e.life=16
   e.blk=8
     e.brd=0
   if fg(x,y,6) then
    e.taint=2
   end
  end

    change(x,y)
--  mset(x,y,1)

    local checked,check={}
    function check(x,y)
        if checked[y*128+x] or not fget(mget(x,y),1) then return end
        checked[y*128+x]=true
        for d in all(ddd) do
            check(x+d[1],y+d[2])
        end
        change(x,y)
    end
    for d in all(ddd) do
        check(x+d[1],y+d[2])
    end

 end

end

function rand(n)
 return rnd(n)\1
end

function dust(px,py,m)
 for i=0,m-1 do
  local e=mke(0,px*8+rnd(8),py*8+rnd(y))
  e.dr=function(e,x,y)
   pset(x,y,3)
  end
  e.brd=0
  e.we=.05+rnd(.1)
  e.frict=.95
  e.life=16+rand(16)
 end

end

function sparkle(x,y)
    local e=mke(0,x+rnd(8),y+rnd(8))
    e.life=12
    e.dr=function(e,x,y)
        spr(110-e.life\4,x-4,y-4)
    end
end

function smoke(x,y,n)
 local a=rnd()
 n=n or 1
 for i=1,n do
  local e=mke(0,x,y)
    e.life=12+rnd(12)
    e.brd=0
    e.frict=.85
    e.ww,e.hh=0,0
    e.phys=true
    impulse(e,a+i/n,1+rnd(.75))
    e.dr=function(e,x,y)
        circfill(x,y,e.life/8,11)
    end
 end
end


function gem_active()
 return gem and obj~= 32
end

function glow_tile(x,y,cl)
 add(gtl,{x=x,y=y,cl=cl or 13})

end

function glow_til(x,y,t)
 local e=mke(mget(x,y),x*8,y*8)
 e.life=t or 4
 e.taint=cl or 13
 return e
end

function force_cam(x,y)
 fcam={x=x*8,y=y*8}
end

function apal(n)
 for i=0,15 do pal(i,n or i) end
end

function skele_room()
    sfx(44)
    for d in all(split"196/85/40,196/93/40,196/85/43,196/93/43") do
        mk_mon(unpack(split(d,'/')))
    end
end

local snakes_solved
function chk_snakes()
 if snakes_solved or not snakes[1] then return end

 for s in all(snakes) do
  local x,y=s.x,s.y
    repeat
     x-=sgn(s.lk-.5)
    until mcol(x,y)
    if mget(x,y)~=66 then gtl={} return end
    glow_tile(x,y,12)
 end

 snakes_solved=true
 sfx(7)

 local glow=gtl
 meca=loop(function(e)
  if e.t<40 then
     gtl=glow
    elseif e.t%10==0 then
     foreach(snakes,move_snake)

     if #snakes==0 then
      meca=kl(e)
        drama_open(4620)
        drama_open(4622)
     end
    end
 end)

end

function leave_snake_room()
    mk_snake(12,36,0)
    mk_snake(14,36,1)
    mset(13,35)
    mset(15,35)
    foreach(snakes,move_snake)
end


function snake_room()
    use_rod(function()

        dance=loop(function(e)
            if e.t%16==0 then
                foreach(snakes,set_snake)
            end
        end)

        for d in all(split"6/34/0,8/41/0,19/33/1,18/42/1") do
            mk_snake(unpack(split(d,'/')))
        end

        sfx(15)


        meca=loop(function(e)
            if e.t%16==0 then
                foreach(snakes,move_snake)
                if e.t==64 then
                    meca=kl(e)

                    mk_obj(33,10,35)
                    smoke(84,284,3)
                end
            end
        end)
    end)
end

function reveal_gem()
 force_cam(97,23)

 meca=mke()
    local py=30
    local usn=0
 meca.upd=function(e)
  if e.t%16==0 then

   sfx(2)

   for px=104,106 do
    mset(px,py,px==105 and 0 or 54)
   end
   py+=1
   shk=4

   if py==33 then
    sfx(47)
--    mk_obj(33,34,18)
    mk_obj(32,105,31)
        mset(105,32,9)

        kl(e)
        meca,fcam=nil

   end
  end
 end
end

function mk_obj(fr,x,y)
 local e=mke(fr,x*8,y*8)
 local isgem,isorb=fr==32,fr==2

 maptbl("float,obj,brd,sparkle,fall,orb,light",{
  1,not isorb,0,isgem or isorb,isgem,isorb,isorb and 6
 },e)

 if isgem then gem=e end
end


function mk_snake(x,y,lk)
 --add(snakes,{lk=lk,x=x,y=y,mv=-1,by=y})
 add(snakes,maptbl("lk,x,y,mv,by",{lk,x,y,-1,y}))
 mset(x,y,51)
 if snakes_solved then
  smoke(x*8+4,y*8+4,3)
 end
end


function move_snake(sn)
 if sn==nil then
  return
 end

 local x,y,n=sn.x,sn.y,0
 if y~=sn.by then
    mset(x,y,0)
 end

 local objs={}
 for e in all(ents) do
  if (e.x+4)\8==sn.x and (e.y+4)\8==sn.y-1 then
     add(objs,e)
    end
 end
 --local gm=gem and gem.x==sn.x*8 and gem.y==sn.y*8

 y+=sn.mv

 local function block(x,y)
  local tl=mget(x,y)
  return fget(tl,0) and not key_map"19|0\n20|0\n35|0\n36|0"[tl] and tl
 end


 if objs[1] and block(x,y-1) or block(x,y) then
  if y==sn.by and meca then
        del(snakes,sn)
        return
    end

  sn.mv*=-1
    y+=sn.mv*2
 end

 sn.y=y

 for obj in all(objs) do
  pmov(obj,0,sn.mv*8)
  --obj.y+=sn.mv*8
 end

 set_snake(sn)
end

function set_snake(sn)
 local n=sn.lk
 mset(sn.x,sn.y,19+n)
 for y=sn.y+1,sn.by-1 do
    n+=1
  mset(sn.x,y,35+(n+dance.t\16)%2)
 end
end

function kl(e)
 del(ents,e)
 local f=e.nxt
 if f then
  e.nxt=nil
  f()
 end
end



function _update()
 t+=1
 upd()
end


function dr_game()
 -- camera
 set_camera()
 lights={}

 -- behind
 dp=0
 foreach(ents,dre)

 -- map
 map()--map(0,0,0,0,128,48)

 -- gtl
 if t%4==0 then
     for g in all(gtl) do
      apal(g.cl)
      local tl=mget(g.x,g.y)
      spr(tl,g.x*8,g.y*8)
     end
     apal()
 end

 foreach(chkpnts,dr_chkpnt)

 -- ents
 dp=1
 foreach(ents,dre)

 -- checkpoints
 foreach(chkpnts,chkpnt_til)

 -- epilogue scroll
 if epi then
  for i=-1,1 do
     map(0,10,i*64+2*t%64-128,80,8,8)
  end
 end

 -- lights
 if hero.x>64 or hero.y>96 then
    add(lights,{hero.x+4+(hero.flx and -2 or 2),hero.y,25})
 end
 if gem then
     add(lights,{gem.x+3.5,gem.y+3.5,12+2.5*cos(t*.01)})
     for dx=-1,1 do for dy=-1,1 do
    add(lights,{hero.x+dx*128,hero.y+dy*128,25})
   end end
 end

 poke(0x5f5e,0b10001000)

 for l in all(lights) do
    fillp(0x5a5a.8)
    circfill(l[1],l[2],l[3]+4,8)
    fillp()
    circfill(l[1],l[2],l[3])
 end

 poke(0x5f5e,0xff)

 -- inter
 camera()
 if hero.⧗show_hearts then

  local c=hero.⧗show_hearts/160
  local dy=min(-sin(c)*4,1)
  local y=128-dy*8
    local hw=hero.mhp*4
    rrectfill(58-hw,y-1,hw*2+11,24,6,0)
    if (hero.⧗heal or 0)%4>=2 then
     pal(12,13)
    end

  for i=0,hero.mhp-1 do
   local fr=hero.hhp>i and 241 or 240
   if hero.hhp==i and hero.⧗hurt then
    fr=240+(t\3)%2
   end
   spr(fr,64-hw+i*8,y)
  end

    apal()

 end

 local orbt=hero.⧗show_orbs
 if orbt then
    local c=orbt/160
  local dy=min(-sin(c)*4,1)
  local y=dy*8
    rrectfill(108,y-24,unpack2"32,24,6,0")
  apal(orbt>60 and orbt%8<4 and 13)
  spr(2,120,y-8)
    print(hero.orbs,hero.orbs<10 and 116 or 112, y-7, 13)
    apal()
 end


 -- inro
 if intro then
  dr_intro()
 end


 --

end

function _draw()
 --if not preintro then
 cls()
 --end

 mdr()




 -- fade
 if fd>0 then
  for i=0,15 do
   pal(i,plt[sget(112+i,32+fd)],1)
  end
 else
  pal(plt,1)
 end



    frz=frz and flip()

--    rectfill(0,0,32,7,0)
--    print(stat(1),0,0,5)
end

function set_camera()
 if intro then
  if hero.⧗start then
     cmy+=1
    end
    camera(cmx,cmy)
    return
 elseif epi then
  camera(-128,0)
    return
 end

 local v=hero.⧗lock and 0 or 1

 local ctx=hero.x-60+v*((btn(1) and 8 or 0) - (btn(0) and 8 or 0))
 local cty=hero.y-60--+hero.vy*6


 if fcam then
  ctx=fcam.x
  cty=fcam.y
 elseif gem then
  ctx=gem.x-64
  cty=gem.y-64
 end

 ctx=mid(0,ctx,128*7)
 cty=mid(0,cty,128*2)

 if not cmx then
  cmx=ctx
  cmy=cty
 else
    cmx=lerp_to(cmx,ctx,.15,.5)
    cmy=lerp_to(cmy,cty,.15,.5)
 end



 camera(cmx,cmy+shk)


 if shk!=0 then
  shk=-sgn(shk)*(abs(shk)-1)
 end

end


function get_timer()
 s=timer\0x0.001e
 local m,s=s\60,s%60
 return m..":"..(s<10 and "0" or "")..s
 --return (s\60)..":"..(s%60)
end

function lerp_to(a,b,i,m)
    local r = (1-i)*a + i*b
    if abs(b-r)<m then
        return b
    else
        return r
    end
end

function unpack2(str)
    return unpack(split(str))
end

function maptbl(keys,vals,tbl)
    tbl=tbl or {}
    for i,k in pairs(split(keys)) do
        tbl[k]=vals[i]
    end
    return tbl
end


