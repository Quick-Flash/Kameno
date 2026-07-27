
--pico zelda
--by thesebonesalone
function savegame()
    dset(1,hassword)
    dset(2,hasroc)
    dset(3,haspow)
    dset(4,hasflips)
    dset(41,mapnum)
    for i=5,37 do
        dset(i,dungeonsave[i-4])
    end
    for i=1,3 do
        dset(i + 37,dungeonkeys[i])
    end
    dset(42,maxhp)
end
function newcut()
    entarr = {}
    newtext("this land is beset by beasts.")
    t = entarr[1]
    timer = 10
    triforce()
    ti = entarr[2]
    while count(entarr) > 1 do
        cls()
        t.update(t)
        t.draw(t)
        ti.draw(ti)
        flip()
        if count(entarr)<2 then
            timer -= 1
            if (timer == 9) newtext("you must find the magic ore\nand slay the evil...")
            if (timer == 8) newtext("now go forth brave one. and\nbring peace...")
            t = entarr[2]
        end
    end
    fancycls()
end



function newgame()
    dset(0,1)
    dset(1,0)
    dset(2,0)
    dset(3,0)
    dset(4,0)
    dset(41,0)
    for i=5,37 do
        dset(i,1)
    end
    for i=1,3 do
        dset(i + 37,0)
    end
    dset(42,3)
end

function loadgame()
    hassword = dget(1)
    hasroc = dget(2)
    haspow = dget(3)
    hasflips = dget(4)
    mapnum = dget(41)
    for i=5,37 do
            dungeonsave[i-4] = dget(i)
    end
    for i=1,3 do
        dungeonkeys[i] = dget(i + 37)
    end
    --dungeonsave[19] = 1
    maxhp = dget(42)
    if (mapnum == 0) then
        mapx = 0
        mapy = 24
        px = 32
        py = 32
        music(9)
    elseif mapnum == 1 then
        mapx = 72
        mapy = 24
        px = 32
        py = 48
        music(0)
    elseif mapnum == 2 then
        mapx = 112
        mapy = 24
        px = 32
        py = 48
        music(0)
    elseif mapnum == 3 then
        mapx = 40
        mapy = 56
        px = 32
        py = 48
        music(0)
    end
end
function startgame()
    if (dget(0) == 0) newgame()
    --newgame()
    sfx(16,3)
    cls()
    --mapdrawex(16,48)
    mapdrawex(16,48)
    print("the legend of",49,16,12)
    readvectorst("020,016,047,016,019,017,016,024,017,025,018,025,019,024,024,019,025,019,042,019,042,020,016,057,016,058,016,063,017,063,043,063,044,062,047,055,045,054,040,059,039,059,020,059,021,058,047,020,047,019,047,017,047,023,071,023,047,024,049,026,049,026,049,051,048,052,046,054,047,054,087,054,065,026,065,051,069,026,069,051,081,026,081,051,085,028,085,049,052,026,052,037,052,041,052,051,053,051,058,051,059,050,061,048,062,053,062,048,063,053,062,054,053,026,058,026,053,037,057,037,053,041,057,041,061,034,061,044,070,051,074,051,093,034,093,043,098,044,098,033,101,023,109,023,109,024,115,050,097,050,104,028,103,042,109,042,094,054,102,054,110,054,118,054,079,023,087,023,086,028,089,029,086,049,089,048,078,048,078,053,062,029,062,024,100,051,103,043,110,043,112,051,101,024,104,027,106,032,104,039,107,031,109,039,105,039,108,039,110,053,112,051,116,051,118,053,100,051,102,053,063,024,064,025,070,025,071,024,079,024,080,025,059,027,061,029,058,036,060,034,058,042,060,044,075,050,077,048,079,053,080,052,102,053,101,052,094,053,096,051,095,050,097,045,095,027,097,032,092,052,094,051,092,025,094,026,088,024,091,024,088,053,091,053,090,047,092,044,090,030,092,033,",8)
    waitframe()

    print("pico!",49,56,12)
    waitframe()
    print("2021 thesebonesalone\n❎ continue\n🅾️ new game",16,65,7)

    local timer = 4
    while (timer > 3) do
        if (btn(❎)) timer = 1
        if (btn(🅾️)) timer = 2
        flip()
    end
    fancycls()
    if (timer == 2) then
        newcut()
        newgame()
    end
    loadgame()
    bigm = 0
    mapeffect = 0
    tmapx = mapx
    tmapy = mapy
    lmapx = mapx
    lmapy = mapy
    --restart object
    start = {mapx=mapx,mapy=mapy,x=px,y=py}
    entarr = {}
    addplayer(px,py)
    entarr[1].hpmax = maxhp
    entarr[1].hp = maxhp
    anim = false
    anim_time = 0
    pause = false
    lastmap = {}
    last_add()
    dark = true
    loadin()
end

function parseint(ch)
    chkst = "0123456789"
    for i=1,11 do
        if (ch == sub(chkst,i,i)) return i-1
    end
end
function build3dig(st)
    local n1 = parseint(sub(st,1,1)) * 100
    local n2 = parseint(sub(st,2,2)) * 10
    local n3 = parseint(sub(st,3,3))
    return n1 + n2 + n3
end

function readvectorst(st,col)
    local pc = 1
    while (sub(st,0,pc) != st) do
        local vec = {}
        for i=0,3 do
            add(vec,build3dig(sub(st,pc+i*4,pc*3+i*4)))
        end
        for x=-0.5,0.5 do
            for y=-0.5,0.5 do
             line(vec[1] + x,vec[2] + y,vec[3] + x,vec[4] + y,col)
                --flip()
            end
        end
        pc += 16
    end
end
function waitframe()
    for i=0,30 do
        flip()
    end
end

function _init()
    dungeonsave = {}
    dungeonkeys = {}
    cartdata("pico_zelda")
    startgame()
end

function _draw()
    cls()
    if mapnum != 0 then
        dark = true
    else
        dark = false
    end

    anim_time += 1
    if anim_time % 8 == 0 then
        anim = not anim
        anim_time = 0
    end
    mapdrawex(mapx,mapy)
    for obj in all(entarr) do
        if (obj != entarr[1])    obj.draw(obj)
    end
    entarr[1].draw(entarr[1])
    if dark then
        darken()
    else
        pal()
    end
    local ex = flr(mapx/16)
    local ey = flr(mapy/16)
end

function _update()
    --check for textboxes
    for obj in all(entarr) do
            if (obj.name == "text") pause = true
    end

    if (pause == false) then
        for obj in all(entarr) do
            obj.update(obj)
        end
    else
        for obj in all(entarr) do
            if (obj.name == "text") obj.update(obj)
        end
    end
    if tmapx != mapx or tmapy != mapy then
        pause = true
        local xdif = 0
        local ydif = 0
        if (tmapx > mapx) xdif = 0.5
        if (tmapx < mapx) xdif = -0.5
        if (tmapy > mapy) ydif = 0.5
        if (tmapy < mapy) ydif = -0.5
        dumploop()
        local obj = entarr[1]
        obj.x -= xdif * 8
        obj.y -= ydif * 8
        mapx += xdif
        mapy += ydif
        if (tmapx == mapx and tmapy == mapy)    loadin()
    else
        pause = false
    end
    if (entarr[1].hp <= 0) gameover()
    savegame()
end
function fancycls()
    music(-1)
    sfx(17)
    for y=0,3 do
        for x=0,16 do
            local ch = x*8 + y*2
            rectfill(0,ch,128, ch+1,0)
            flip()
        end
    end
end


function gameover()
    fancycls()
    last_put()
    music(15)
    local press = false
    local timer = 0
    pal()
    flip()
    while (btn(❎) == false) do
        print("game over",49,56,7)
        print("press ❎ to retry",32,64,7)
        flip()
    end
    entarr = {}
    startgame()
end

function wingame()
    fancycls()
    last_put()
    music(24)
    pal()
    flip()
    while (btn(❎) == false) do
        mapdrawex(64,0)
        print("the land is at peace!",22,56,7)
        print("press ❎ to play again!",18,64,7)
        flip()
    end
    fancycls()
    entarr = {}
    startgame()
end





function loadin()
    local p = entarr[1]
    p.safex = p.x
    p.safey = p.y
    last_put()
    last_add()
    enemyloc()
    loaddoorsnpcs()
end

function dumploop()
    local player = entarr[1]
    if (player.state == 3) player.state = 0
    entarr = {}
    add(entarr,player)
end

function last_add()
    lastmap = {}
    for i=0, 63 do
        ix = i%8
        iy = (i - ix)/8
        add(lastmap, mget(ix + mapx,iy + mapy))
    end
end
function last_put()
    for i=0, 63 do
        ix = i%8
        iy = (i - ix)/8
        val = lastmap[i + 1]
        mset(ix + lmapx,iy + lmapy,val)
    end
    lmapx = mapx
    lmapy = mapy
end
-->8
--map code

function mapdrawex(x,y)
    for i=0,7 do
        for j=0,7 do
        local sp = mget(i + x, j + y)
        if (sp > 145 and sp < 153) sp = mget(i + x + 1, j + y)


        local hflip = false
        if (fget(sp,7) and anim) hflip = true
        local vec = getsco(sp)
        sspr(vec.x,vec.y,8,8,i*16,j*16,16,16,hflip,false)
        end
    end
end

function colcheck(x,y,z,this)
    local colv = spcheck(x,y)
    local collide = false
    if (this.name == "enemy") return (fget(colv,0) or fget(colv,3))
    if (fget(colv,3) and z > 0) return false
    return fget(colv,0)
end

function spcheck(x,y)
    x = flr(x/8) + mapx
    y = flr(y/8) + mapy
    return mget(x,y)
end

function setat(x,y,val)
    x = flr(x/8) + mapx
    y = flr(y/8) + mapy
    mset(x,y,val)
end

function cutat(x,y)
    if x < 64 and x > 0 and y < 64 and y > 0 and fget(spcheck(x,y),1) then
        setat(x,y,3)
        newdebris(x,y,126)
        if (rnd(100)<20) heartpup(x,y)
    end
end
-->8
--extra functions
function ckforenemies()
    for obj in all(entarr) do
        if (obj.name == "enemy") return false
    end
    return true
end


function hurtpal(this)
 vec = getsco(169)
 sspr(vec.x,vec.y,8,8,this.x * 2,this.y * 2,16,16,this.hflip,this.vflip)
    pal()
end



function outline_sprite(n,col_outline,x,y,flip_x,flip_y)
  local vec = getsco(n)
  for c=1,15 do
    pal(c,col_outline)
  end
  for xx=-1,1 do
    for yy=-1,1 do
      sspr(vec.x,vec.y,8,8,(x + xx) * 2,(y + yy) * 2,16,16,flip_x,flip_y)
    end
  end
  pal()
  sspr(vec.x,vec.y,8,8,x * 2,y * 2,16,16,flip_x,flip_y)
end

function checkcolent(this, name)
    for obj in all(entarr) do
        if (obj.name == name and boxcol(getbbox(this),getbbox(obj))) return obj
    end
    return nil
end

function getsco(sp)
    local sx = sp%16*8
    local sy = flr(sp/16) * 8
    --vec.x = sx
    --vec.y = sy
    return {x=sx,y=sy}
end

function get_4way_spr(x,y,spos,direction, hsp, vsp)
    hflip = false
    if direction == 0 or direction == 2 then
     if (anim and (hsp != 0 or vsp !=0)) spos += 1
     if (direction == 2) hflip = true
    else
        if (anim and (hsp != 0 or vsp != 0)) hflip = true
        spos += 2
        if (direction == 3) spos += 1
    end
    outline_sprite(spos,0,x,y,hflip,false)
end

function getbbox(this)
    return {left=this.x + this.bl,right=this.x + this.br,bottom=this.y + this.bb,top=this.y + this.bt}
end

function applycol(this)
    --horizontal
    local bbox = getbbox(this)
    local side = bbox.left
    if (this.hsp > 0) side = bbox.right
    if (colcheck(side + this.hsp,bbox.bottom,this.z,this) or colcheck(side + this.hsp, bbox.top,this.z,this)) this.hsp = 0
    this.x += this.hsp
    --vertical
    bbox = getbbox(this)
    side = bbox.top
    if (this.vsp > 0) side = bbox.bottom
    if (colcheck(bbox.left, side + this.vsp,this.z,this) or colcheck(bbox.right, side + this.vsp,this.z,this)) this.vsp = 0
    this.y += this.vsp
end

function darken()
    for i=1, 15 do
        pal(i,i+128,1)
    end
end
-->8
--player code

function addplayer(x,y)
    player = {}
    player.x = x
    player.y = y
    player.safex = x
    player.safey = y
    player.hp = 3
    player.hpmax = 3
    player.coin = 0
    player.startx = x
    player.starty = y
    player.direction = 0
    player.hsp = 0
    player.vsp = 0
    player.bl = 1
    player.bt = 4
    player.br = 7
    player.bb = 7
    player.z = 0
    player.sprite = 112
    player.state = 0
    player.timer = 0
    player.jsp = 0
    player.gx = x
    player.gy = y
    player.interact = false
    player.name = "player"
    player.update = function(this)
        --handle fall safety
        if this.state != 4 then
            this.hsp = 0
            this.vsp = 0
        end
        if this.state == 0 then
            movestate(this)
        elseif this.state == 1 then
            attackstate(this)
        elseif this.state == 5 then
            swimstate(this)
        elseif this.state == 2 then
            jumpstate(this)
        elseif this.state == 3 then
            carrystate(this)
        elseif this.state == 4 then
            damagestate(this)
        elseif this.state == 6 then
            fallstate(this)
        end
    end

    player.draw = function(this)
        if (this.z != 0) circfill((this.x + 4) * 2, (this.y + 4) * 2, 4,0)
        if this.state != 6 then
            get_4way_spr(this.x, this.y - this.z, this.sprite, this.direction, this.hsp, this.vsp)
            if (this.state == 4 and this.timer % 2 == 0) hurtpal(this)
        else
            local off = 8 - this.timer
            sspr(16,55,8,8,this.x * 2 + off,this.y * 2 + off,16 - (off * 2),16-(off * 2),false,false)
        end

        if (this.interact) spr(153,(this.gx - this.gx%8) * 2,(this.gy - this.gy%8) * 2)
    --hud
    for i=1, this.hpmax do
        if this.hp >= i then
            spr(176,(i-1)*8,0)
        else
            spr(177,(i-1)*8,0)
        end
    end
    if mapnum != 0 then
        for x=-1,1 do
            for y = -1,1 do
                print("x"..dungeonkeys[mapnum] ,118 + x,0 + y,0)
            end
        end
        spr(161,110,0)
        print("x"..dungeonkeys[mapnum],118,0,7)
    end
    end


    add(entarr,player)
end

function check_bounds(this)
    if this.x == 60 then
        this.x += 4
        tmapx += 8
    end
    if this.x == -4 then
        this.x -= 4
        tmapx -= 8
    end
    if this.y == 60 then
        this.y += 4
        tmapy += 8
    end
    if this.y == -4 then
        this.y -= 4
        tmapy -= 8
    end

end

--states
--move is 0
function movestate(this)
    --handle fall safety
    local curs = spcheck(this.x+4,this.y+4)
    if fget(curs,3) then
        if (curs == 21 and hasflips == 1) == false then
            this.hp -= 1
            sfx(10,3)
            this.state = 6
         this.timer = 8
        end
    end
    this.sprite = 112
    getinput(this)
    getuse(this)
    applycol(this)
    checkinteract(this)
    check_bounds(this)
    if fget(spcheck(this.x + 4,this.y + 4),2) and hasflips == 1 then
        this.state = 5
        newdebris(this.x,this.y,177)
    end
end
--attack is 1
function attackstate(this)
    this.sprite = 112
    applycol(this)
    checktimer(this)
    check_bounds(this)
end
--jump is 2
function jumpstate(this)
    this.z += this.jsp
    getinput(this)
    applycol(this)
    check_bounds(this)
    this.jsp -= 0.25
    if this.z <=0 then
        this.z = 0
        this.state = 0
        sfx(1,3)
    end
end

--carry is 3
function carrystate(this)
    this.sprite = 120
    if (btnp(🅾️)) this.state = 0
    getinput(this)
    applycol(this)
    check_bounds(this)
end

--damage is 4
function damagestate(this)
    if (this.timer == 0) this.state = 0
    this.timer -= 1
    applycol(this)
    check_bounds(this)
end

--swim is 5
function swimstate(this)
    this.sprite = 116
    getinput(this)
    applycol(this)
    check_bounds(this)
    if (fget(spcheck(this.x + 4,this.y + 4),2) == false) this.state = 0
end
--fall is 6
function fallstate(this)
    if this.timer == 0 then
        this.state = 0
        this.x = this.safex
        this.y = this.safey
    end
    this.timer -= 1
end


function getinput(this)
    if btn(➡️) then
        this.hsp = 1
        this.direction = 0
        this.gx = this.x + 9
        this.gy = this.y + 4
    end
    if btn(⬅️) then
        this.hsp = -1
        this.direction = 2
        this.gx = this.x - 1
        this.gy = this.y + 4
    end
    if btn(⬇️) then
        this.vsp = 1
        this.direction = 1
        this.gx = this.x + 4
        this.gy = this.y + 9
    end
    if btn(⬆️) then
        this.vsp = -1
        this.direction = 3
        this.gx = this.x + 4
        this.gy = this.y - 1
    end
end

function getuse(this)
    if btnp(❎) and hassword == 1 then
            this.timer = 6
            this.state = 1
            newsword(this.x,this.y,this.direction,this)
    end
    if this.interact then
        if (btnp(🅾️)) interaction(this)

    else
        if btnp(🅾️) and hasroc == 1 then
                sfx(0,3)
                this.jsp = 2
                this.state = 2
        end
    end
end

function interaction(this)
    local val = spcheck(this.gx,this.gy)
    if haspow == 1 and (val == 30 or val == 31) then
        setat(this.gx,this.gy,13)
        this.state = 3
        newheld(135 + val,this)
    end
    if val == 169 then
        for obj in all(entarr) do
            if obj.name == "npc" then
                newtext(obj.text)
                obj.action(obj)
            end
        end
    end
    if val == 101 then
        if dungeonkeys[mapnum] > 0 then
            setat(this.gx,this.gy,12)
            dungeonkeys[mapnum] -= 1
            dungeonsave[mapeffect] = 0
        else
            newtext("you need a small key")
        end
    end
    if val == 28 then
        local tx = this.x + 4
        local ty = this.y + 4
        if (this.direction == 0) tx = this.x + 17
        if (this.direction == 2) tx = this.x - 9
        if (this.direction == 1) ty = this.y + 17
        if (this.direction == 3) ty = this.y - 9
        local fl = spcheck(tx,ty)
        if (fget(fl,0) == false and fget(fl,2) == false and fget(fl,3) == false) then
            setat(this.gx,this.gy,15)
            newblock(flr(this.gx/8)*8,flr(this.gy/8)*8,this)
        end
    end



end


function checktimer(this)
    if (this.timer == 0) this.state = 0
    this.timer -= 1
end

function checkinteract(this)
    this.interact = false
    if (fget(spcheck(this.gx,this.gy),6)) this.interact = true
end


-->8
--sword code

function ckenemydmg(this,dam)
    local colen = checkcolent(this,"enemy")
        if (colen != nil and colen.state != 2) then
            colen.state = 2
            colen.timer = 10
            colen.hsp = 0
            colen.vsp = 0
            colen.hp -= dam
            local p = entarr[1]
            sfx(6,3)
            if (p.x > this.x) colen.hsp = -1
            if (p.x < this.x) colen.hsp = 1
            if (p.y > this.y) colen.vsp = -1
            if (p.y < this.y) colen.vsp = 1
        end
end




function newsword(x,y,direction,player)
    local sword = {}
    sword.x = x
    sword.y = y
    sword.direction = direction
    sword.player = player
    sword.sp = 0
    sword.hflip = 0
    sword.vflip = 0
    sword.xoff = 0
    sword.yoff = 0
    sword.bl = 1
    sword.bt = 1
    sword.br = 7
    sword.bb = 7
    sword.name = "sword"

    sword.update = function(this)
    ckenemydmg(this,1)
    local timer = 6 - this.player.timer
    timer -= timer % 2
    timer = timer/2
    if (this.player.timer == 0 or this.player.state != 1) then
        del(entarr,this)
        return false
    end
    local loc = this.direction * 2 + timer + 1
    if (loc >= 9) loc = 1
    local temp = {163,164,162,164,163,164,162,164}
    this.sp = temp[loc]
    temp = {false,false,false,true,true,true,false,false}
    this.vflip = temp[loc]
    temp = {false,false,false,false,false,true,true,true}
    this.hflip = temp[loc]
    temp = {0,1,1,1,0,-1,-1,-1}
    this.xoff = temp[loc] * 8
    temp = {-1,-1,0,1,1,1,0,-1}
    this.yoff = temp[loc] * 8
    this.x = this.player.x + this.xoff
    this.y = this.player.y + this.yoff
    local bbox = getbbox(this)
    cutat(bbox.left,bbox.top)
    cutat(bbox.right,bbox.top)
    cutat(bbox.left,bbox.bottom)
    cutat(bbox.right,bbox.bottom)
    end



    sword.draw = function(this)
        outline_sprite(this.sp,0,this.x,this.y,this.hflip,this.vflip)
    end
    sfx(4,3)
    add(entarr,sword)
end
-->8
--hold item

function newheld(sp,player)
    local held = {}
    held.x = player.x
    held.y = player.y - 8
    held.sp = sp
    held.player = player
    held.name = "generic"

    held.update = function(this)
        this.x = this.player.x
        this.y = this.player.y - 8
        if (this.player.state != 3) then
            newproj(this.sp,this.player)
            del(entarr,this)
        end
    end

    held.draw = function(this)
        outline_sprite(this.sp,0,this.x,this.y,false,false)
    end
    sfx(11,3)
    add(entarr,held)


end
-->8
--thrown item

function newproj(sp,player)
    local held = {}
    held.x = player.x
    held.y = player.y + 4
    held.z = 12
    held.name = "generic"
    local val = player.direction
    --set hsp and vsp
    held.hsp = 0
    held.vsp = 0
    if (val == 0) held.hsp = 1
    if (val == 1) held.vsp = 1
    if (val == 2) held.hsp = -1
    if (val == 3) held.vsp = -1
    held.sp = sp
    held.player = player

    held.update = function(this)
        if (this.z == 0 or colcheck(this.x,this.y,this.z,this)) then
            newdebris(this.x,this.y,177)
            del(entarr,this)
        end
        this.z -= 1
        this.x += this.hsp * 2
        this.y += this.vsp * 2
    end

    held.draw = function(this)
        circfill((this.x + 4) * 2, (this.y + 4) * 2, 4,0)
        outline_sprite(this.sp,0,this.x,this.y - this.z,false,false)
    end
    sfx(12,3)
    add(entarr,held)


end
-->8
--debris

function newdebris(x,y,sp)
    local debris = {}
    debris.timer = 0
    debris.sp = sp
    debris.name = "generic"
    debris.update = function(this)
        this.timer += 1
        if (this.timer == 8) del(entarr,this)
    end

    debris.draw = function(this)
        if (this.timer % 2 == 0) then
            outline_sprite(this.sp,0,x-this.timer,y-this.timer,false,false)
            outline_sprite(this.sp,0,x-this.timer,y+this.timer,false,false)
            outline_sprite(this.sp,0,x+this.timer,y+this.timer,false,false)
            outline_sprite(this.sp,0,x+this.timer,y-this.timer,false,false)
        end
    end
    sfx(3,3)
    add(entarr,debris)


end
-->8
--check map locations
function spikes()
    spike(8,8)
    spike(48,48)
end

function keyblock(place)
    mapeffect = place
    local bx = 0
    local by = 0
    for x=0,8 do
        for y=0,8 do
            if spcheck(x * 8,y * 8) == 101
            then
                bx = x*8
                by = y*8
            end
        end
    end
    if (dungeonsave[place] == 0) setat(bx,by,12)
end



function enemyloc()
    if dungeonsave[4] == 0 then
        mset(66,16,188)
        mset(69,16,188)
    end
    if dungeonsave[16] == 0 then
        mset(106,1,15)
        mset(109,1,15)
    end
    if dungeonsave[21] == 0 then
        mset(66,48,188)
        mset(69,48,188)
        mset(67,49,15)
    end


    local m = 0
    for x = 0,7 do
        for y = 0,7 do
            local ex = x*8
            local ey = y*8
            m = spcheck(ex,ey)
            if m > 145 and m < 153 then
                setat(ex,ey,spcheck(ex+8,ey))
                if (m == 146) octorock(ex,ey)
                if (m == 147) moblin(ex,ey)
                if (m == 148)    keese(ex,ey)
                if (m == 149)    boss1(ex,ey)
                if (m == 150)    boss2(ex,ey)
                if (m == 151)    then
                    spike(ex,ey)
                    setat(ex,ey,15)
                end

            end
        end
    end
end

function movepboss()
    music(-1)
    for i=0,15 do
        entarr[1].y -= 0.5
        _draw()
        darken()
        flip()
    end
    music(20)
end

function addnpc(sp,st)
    for x=0,8 do
        for y=0,8 do
            if spcheck(x * 8,y * 8) == 169
            then
                local p = newnpc(x * 8,y  * 8,sp)
                p.text = st
                return p
            end
        end
    end
end

function loaddoorsnpcs()
    mloc = flr(mapx/8) + 16 * flr(mapy/8)
    --dungeon 1
    if mloc == 40 then
        if dungeonsave[4] == 1 then
            local t = noenemies()
                t.action = function()
                bigheart(28,28,4)
                sfx(13,3)
                music(0)
            end
            movepboss()
        end
    end


    if mloc == 41 and hasroc == 0 then
        local t = noenemies()
        t.action = function()
            rocpup(32,24)
            newdebris(32,24,177)
            sfx(13,3)
        end
    end
    if mloc == 56 then
        keyblock(3)
    end
    if mloc == 59 then
        smallkey(24,24,1)
    end

    --dungeon 2
    if mloc == 12 then
        smallkey(32,16,14)
    end
    if mloc == 29 then
        keyblock(13)
    end

    if mloc == 44 then
        if (haspow == 0) powpup(28,16)
    end
    if mloc == 60 then
        if dungeonsave[12] == 1 then
            local t = noenemies()
            t.action = function()
                setat(24,8,15)
                setat(32,8,15)
                dungeonsave[12] = 0
            end
        else
            setat(24,8,15)
            setat(32,8,15)
        end
    end

    if (mloc == 61) keyblock(11)
    if mloc == 62 then
        if (mapnum != 2) mapnum = 2
        newdoor(32,56,2,40,48)
    end

    if mloc == 46 then
        if dungeonsave[9] == 1 then
            local b = blocktrigger(24,32)
            b.action = function(this)
                dungeonsave[9] = 0
                setat(8,24,15)
            end
        else
            setat(8,24,15)
        end
    end

    if mloc == 45 then
        if dungeonsave[10] == 1 then
            local t = noenemies()
            t.action = function(this)
                smallkey(8,24,10)
            end
        end
    end

    -- dungeon 3

    if mloc == 117 then
        newdoor(32,56,7,32,40)
        if (mapnum != 3) then
            mapnum = 3
            music(0)
        end
    end
    if mloc == 116 then
        flippup(28,28)
    end
    if mloc == 99 then
        local b = blocktrigger(8,48)
        b.action = function()
        setat(24,48,15)
        setat(32,48,15)
        end
    end
    if mloc == 102 then
        if dungeonsave[19] == 1 then
            local n = noenemies()
            n.action = function()
                smallkey(28,28,19)
            end
        end
    end
    if mloc == 119 then
        keyblock(20)
    end
    if mloc == 105 then
        triforce()
    end
    if mloc == 104 then
        if dungeonsave[21] == 1 then
            setat(24,56,100)
            movepboss()
            local n = noenemies()
            n.action = function()
                bigheart(28,28,21)
                music(0)
                setat(24,56,15)
                setat(8,24,15)
                setat(8,32,15)
            end
        else
            setat(8,24,15)
            setat(8,32,15)
        end
    end
    if mloc == 121 then
        local n = false
        for i=29,32 do
            if (dungeonsave[i] == 1) n = true
        end
        if (n or dungeonsave[4] == 1 or dungeonsave[16] == 1 or dungeonsave[21] == 1) then
            newtext("something is calling out.\n'bring me ore...'")
        else
            setat(24,8,15)
            setat(32,8,15)
            newtext("something is calling out.\n'you are worthy...'")
        end
    end


    if mloc == 115 then
        if dungeonsave[18] == 1 then
            local n = noenemies()
            n.action = function()
                dungeonsave[18] = 0
                setat(48,24,15)
                setat(48,32,15)
            end
        else
            setat(48,24,15)
            setat(48,32,15)
        end
    end
    --overworld
    if (mloc == 49) bigheart(16,24,25)
    if mloc == 7 then
        newdoor(32,32,117,32,48)
        if (mapnum != 0) then
            mapnum = 0
            music(8)
        end
    end
    if mloc == 54 then
        bigheart(48,24,26)
    end
    if mloc == 38 then
        bigheart(48,8,27)
    end
    if mloc == 21 then
        bigheart(48,32,28)
    end
    if mloc == 4 then
        orepup(16,24,29)
    end
    if mloc == 55 then
        orepup(32,40,30)
    end
    if mloc == 13 then

        if dungeonsave[16] == 1 then
            local e = entarr[1]
            movepboss()
            setat(32,56,100)
            local t = noenemies()
            t.action = function(this)
                setat(32,56,15)
                bigheart(28,28,16)
                music(0)
            end
        end

    end

    if mloc == 16 then
        newdoor(16,24,96,16,40)
    end
    if mloc == 17 then
        newdoor(40,24,112,32,40)
    end
    if mloc == 112 then
        addnpc(167,"find four ore and something\ngood will happen!")
        newdoor(32,48,17,40,32)
    end
    if mloc == 16 then
        addnpc(168,"welcome to pico village! make\nyourself at home!")
    end
    if mloc == 17 then
        local text = ""
        if hassword == 1 then
            text = "do be careful with that\nsword!"
        else
            text = "i think the man on the beach\nfound a sword..."
        end
        addnpc(184,text)
    end
    if mloc == 50 then
        newdoor(16,40,113,32,40)
    end
    if mloc == 113 then
        newdoor(32,48,50,16,48)
        local np = newnpc(32,24,182)
        if hassword == 1 then
            np.text = "press 🅾️ to slice stuff!\nhave fun!"
        else
            np.text = "i found this sword washed up.\nyou can have it!"
            np.action = function()
                hassword = 1
            end
        end
    end
    if mloc == 0 then
        newdoor(32,32,127,32,48)
    end
    if mloc == 127 then
        newdoor(32,56,0,32,40)
    end
    if mloc == 124 then
        newdoor(32,56,35,48,32)
    end
    if mloc == 126 or mloc == 125 then
        orepup(28,28,mloc - 94)
    end
    if mloc == 35 then
        newdoor(48,24,124,32,48)
    end
    if mloc == 1 then
        newdoor(24,40,97,40,40)
    end
    if mloc == 2 then
        if (mapnum != 0)    mapnum = 0
        newdoor(40,40,62,32,48)
    end
    if mloc == 96 then
        newdoor(16,48,16,16,32)
    end
    if mloc == 97 then
        newdoor(40,48,1,24,48)
    end
    if mloc == 38 then
        if (mapnum != 0)    mapnum = 0
        newdoor(24,32,57,32,48)
    end

    if mloc == 57 then
        if mapnum != 1 then
            mapnum = 1
            music(0,600)
        end
        newdoor(32,54,38,24,40)
    end
end





--
-->8
--generic enemy functions



function buildenemy(sp,hp)
    local enemy = {}
    enemy.sp = sp
    enemy.hp = hp
    enemy.bl = 1
    enemy.br = 7
    enemy.bb = 7
    enemy.bt = 1
    enemy.z = 0
    enemy.state = 0
    enemy.direction = 0
    enemy.timer = 12
    enemy.hflip = false
    enemy.vflip = false
    enemy.name = "enemy"
    return enemy
end
function damageenemy(this)
    applycol(this)
    keepbounds(this)
    this.timer -= 1
    if this.timer == 0 then
        this.state = 0
        this.timer = 12
    end
end
function keepbounds(this)
    if (this.x < 0) this.x = 0
    if (this.y < 0) this.y = 0
    if (this.x > 56) this.x = 56
    if (this.y > 56) this.y = 56
end

function projstate(this,sp)
    project(this.x,this.y,this.direction,sp)
end

function moveenemy(this,sp)
    if this.timer == 0 then
        this.state = 0
        this.timer = 12
    end
    this.hsp = 0
    this.vsp = 0
    if (this.direction == 0) this.hsp = sp
    if (this.direction == 2) this.hsp = -sp
    if (this.direction == 3) this.vsp = sp
    if (this.direction == 1) this.vsp = -sp
    applycol(this)
    keepbounds(this)
    this.timer -= 1
end
function movekeese(this)
    if this.timer == 0 then
        this.direction = flr(rnd(4))
        this.timer = 12
    end
    local hs = {1,1,-1,-1}
    local vs = {1,-1,-1,1}
    this.hsp = hs[this.direction + 1]
    this.vsp = vs[this.direction + 1]
    this.x += this.hsp/2
    this.y += this.vsp/2
    keepbounds(this)
    this.timer -= 1
end

function getclose(this)
    local h1 = {}
    h1.left = this.x-8
    h1.right = this.x+16
    h1.bottom = this.y+16
    h1.top = this.y-8
    local h2 = getbbox(entarr[1])
    if (boxcol(h1,h2)) this.state = 1
end

function destroyenemy(this)
    newdebris(this.x,this.y,177)
    if rnd(100) < 20 then
        heartpup(this.x,this.y)
    end
    sfx(5,3)
    del(entarr,this)
end

function waitran(this)
    this.hsp = 0
    this.vsp = 0
    if this.timer == 0 then
        this.state = 1
        this.timer = 12
        this.direction = flr(rnd(4))
    end
    this.timer -= 1

end

function checkdamage(this)
    if (entarr[1].z > 0) return
    local b1 = getbbox(this)
    local b2 = getbbox(entarr[1])
    if boxcol(b1,b2) and entarr[1].state != 4 then
        local val = entarr[1]
        val.state = 4
        val.timer = 8
        val.hp -= 1
        sfx(2,3)
        if (val.x < this.x) val.hsp = -1
        if (val.x > this.x) val.hsp = 1
        if (val.y < this.y) val.vsp = -1
        if (val.y > this.y) val.vsp = 1
        return true
    end
    return false
end

function boxcol(b1,b2)
    if (b1.left > b2.right or b1.right < b2.left or b1.top > b2.bottom or b1.bottom < b2.top) return false
    return true
end
--spike functions
function spike(x,y)
    local enemy = buildenemy(144,50)
    enemy.x = x
    enemy.y = y
    enemy.sx = x
    enemy.sy = y
    enemy.name = "spike"
    enemy.update = function(this)
        checkdamage(this)
        if this.state == 0 then
            local bb = {}
            local pb = getbbox(entarr[1])
            --check horizontal movement
            bb.left = this.x-64
            bb.right = this.x+64
            bb.top = this.y
            bb.bottom = this.y+8
            if boxcol(bb,pb) then
                this.state = 1
                this.vsp = 0
                if this.x > entarr[1].x then
                    this.hsp = -2
                else
                    this.hsp = 2
                end
            end
            bb.left = this.x
            bb.right = this.x+8
            bb.top = this.y - 64
            bb.bottom = this.y + 64
            if boxcol(bb,pb) then
                this.state = 1
                this.hsp = 0
                if this.y > entarr[1].y then
                    this.vsp = -2
                else
                    this.vsp = 2
                end
            end
        elseif this.state == 1 then
            applycol(this)
            if (this.hsp == 0 and this.vsp ==0)    this.state = 2
        elseif this.state == 2 then
            if (this.sx > this.x) this.hsp = 1
            if (this.sy > this.y) this.vsp = 1
            if (this.sx < this.x) this.hsp = -1
            if (this.sy <    this.y) this.vsp = -1
            applycol(this)
            if ((this.hsp == 0 and this.vsp == 0) or (this.sx == this.x and this.sy == this.y)) then
                this.state = 0
                this.sx = this.x
                this.sy = this.y
            end
        end
    end
    enemy.draw = function(this)
        outline_sprite(this.sp,0,this.x,this.y,false,false)
    end
    add(entarr,enemy)
    return enemy
end

function boss2(x,y)
    local enemy = buildenemy(155,5)
    coord = {}
    enemy.x = x
    enemy.y = y
    enemy.name = "enemy"
    enemy.hflip = false
    enemy.vflip = false
    enemy.lastx = {}
    enemy.lasty = {}
    for i=1,6 do
        add(enemy.lastx,x)
        add(enemy.lasty,y)
    end
    enemy.direction = flr(rnd(4))
    enemy.update = function(this)
        add(this.lastx,this.x)
        add(this.lasty,this.y)
        deli(this.lastx,1)
        deli(this.lasty,1)
        if (this.hp <=0) destroyenemy(this)
        checkdamage(this)
        if this.state == 0 then
            local vec = {1,1,-1,-1}
            local d = this.direction + 1
            this.hsp = vec[d]
            vec = {-1.5,1.5,1.5,-1.5}
            this.vsp = vec[d]
            vec = {false,false,true,true}
            this.hflip = vec[d]
            vec = {false,true,true,false}
            this.vflip = vec[d]
            applycol(this)
            if (this.vsp == 0 or this.hsp == 0) then
                this.direction = flr(rnd(4))
            end
        elseif this.state == 2 then
            this.timer -= 1
            this.direction = flr(rnd(4))
            if (this.timer == 0) this.state = 0
        end
    end
    enemy.draw = function(this)
        outline_sprite(157,3,this.lastx[1],this.lasty[1],false,false)
        outline_sprite(156,3,this.lastx[4],this.lasty[4],false,false)
        outline_sprite(this.sp,3,this.x,this.y,this.hflip,this.vflip)
        if (this.state == 2 and this.timer % 2 == 0) hurtpal(this)
    end
    add(entarr,enemy)
end


function boss1(x,y)
    local enemy = buildenemy(141,4)
    laser(enemy)
    enemy.x = x
    enemy.y = y
    enemy.soff = 0
    enemy.update = function(this)
        this.timer -= 0.5
        local t = flr(this.timer)
        if (this.state == 0) then
            if (this.hp <=0) destroyenemy(this)
            local s = 0
            if (t%8 == 0  or t% 10 == 0)    s = 1
            if (t%9 == 0)    s = 2
            this.soff = s
        if (t == 0) this.timer = 11
        else
            this.soff = 0
            if (t == 0) this.state = 0
        end
    end
    enemy.draw = function(this)
        outline_sprite(this.sp + this.soff,0,this.x,this.y,false,false)
        if (this.state == 2 and this.timer % 2 == 0) hurtpal(this)
    end
    add(entarr,enemy)
end

function laser(other)
    local laser = buildenemy(0,1000)
    laser.y = flr(rnd(8)) + 16
    laser.x = 0
    laser.br = 64
    laser.bt = 4
    laser.bb = 5
    laser.other = other
    laser.name = "name"
    laser.vsp = rnd(1) + 0.5
    laser.update = function(this)
        checkdamage(this)
        if (other.hp <= 0) del(entarr,this)
        this.y += this.vsp
        if (this.y > 57 or this.y<7) this.vsp = this.vsp * -1
    end
    laser.draw = function(this)
    for i=3,5 do
        line(0,this.y * 2 + i,128,this.y * 2 + i,flr(rnd(3) + 8))
    end
    end
    add(entarr,laser)
end

--octorock functions
function octorock(x,y)
    local enemy = buildenemy(132,2)
    enemy.x = x
    enemy.y = y
    enemy.update = function(this)
        if (this.hp <=0) destroyenemy(this)
            checkdamage(this)
        if this.state == 0 then
            waitran(this)
            if (rnd(100) < 2) this.state = 3
        elseif this.state == 1 then
            moveenemy(this,1)
        elseif this.state == 2 then
            damageenemy(this)
        elseif this.state == 3 then
            projstate(this,160)
            this.state = 0
        end

    end
    enemy.draw = function(this)
        octodraw(this)
        outline_sprite(this.sp,0,this.x,this.y,this.hflip,this.vflip)
        if (this.state == 2 and anim_time % 2 == 0) hurtpal(this)
    end
    add(entarr,enemy)
end

-- keese functions
function keese(x,y)
    local enemy = buildenemy(136,1)
    enemy.x = x
    enemy.y = y
    enemy.update = function(this)
        if (this.hp <=0) destroyenemy(this)
            checkdamage(this)
        if this.state == 0 then
            getclose(this)
        elseif this.state == 1 then
            movekeese(this)
        end

    end
    enemy.draw = function(this)
        if this.state == 1 then
            twospenemy(this)
        else
            outline_sprite(this.sp,0,this.x,this.y,false,false)
        end
    end
    add(entarr,enemy)
end

function twospenemy(this)
    local aon = 0
    if (anim) aon += 1
    outline_sprite(this.sp + aon,0,this.x,this.y,false,false)
end

function octodraw(this)
    this.sp = 132
    this.hflip = false
    this.vflip = false
    if (this.direction == 0) this.hflip = true
    if this.direction == 3 then
        this.vflip = true
        this.sp = 134
    end
    if this.direction == 1 then
        this.sp = 134
    end
    if (anim) this.sp += 1
end

--moblin functions
function moblin(x,y)
    local enemy = buildenemy(128,4)
    enemy.x = x
    enemy.y = y
    enemy.update = function(this)
        if (this.hp <=0) destroyenemy(this)
        checkdamage(this)
        if this.state == 0 then
            waitran(this)
        elseif this.state == 1 then
            moveenemy(this,1)
        elseif this.state == 2 then
            damageenemy(this)
        end

    end
    enemy.draw = function(this)
        get_4way_spr(this.x,this.y,this.sp,this.direction,this.hsp,this.vsp)
        if (this.state == 2 and anim_time % 2 == 0) hurtpal(this)
    end
    add(entarr,enemy)
end

function project(x,y,direction,sp)
    local proj = buildenemy(sp,10)
    proj.name = "generic"
    proj.x = x
    proj.y = y
    proj.direction = direction
    proj.hsp = 0
    proj.vsp = 0
    proj.update = function(this)
        local hd = {1,0,-1,0}
        local vd = {0,-1,0,1}
        this.x += hd[this.direction + 1] * 1.5
        this.y += vd[this.direction + 1] * 1.5
        if fget(spcheck(this.x + 4,this.y + 4),0) or checkdamage(this,1) then
            del(entarr,this)
            newdebris(this.x,this.y,177)
        end
    end

    proj.draw = function(this)
        outline_sprite(this.sp,0,this.x,this.y,false,false)
    end
    add(entarr,proj)
end
-->8
--door stuff






function newdoor(x,y,mgo,pgox,pgoy)
    local door = {}
    door.name = "generic"
    door.x = x
    door.y = y
    door.bl = 0
    door.br = 8
    door.bb = 8
    door.bt = 0
    door.mgo = mgo

    door.pgox = pgox
    door.pgoy = pgoy
    door.draw = function(this)
    end
    door.update = function(this)
        local b1 = getbbox(this)
        local b2 = {}
        local p = entarr[1]
        b2.left = p.x + 4
        b2.right = b2.left
        b2.top = p.y + 4
        b2.bottom = b2.top

        if boxcol(b1,b2) then
            dumploop()
            fancycls()
         tmapx = (mgo % 16) * 8
         tmapy = flr(this.mgo / 16) * 8
         mapx = tmapx
         mapy = tmapy
         p.x = this.pgox
         p.y = this.pgoy
         loadin()
         if mapnum != 0 then
             music(0)
         else
             music(8)
         end
        end

    end
    add(entarr,door)
end
-->8
--block code





function newblock(x,y,player)
    local dir = player.direction
    local block = {}
    block.hsp = 0
    block.vsp = 0
    block.x = x
    block.y = y
    block.timer = 8
    if (dir == 0) block.hsp = 1
    if (dir == 1) block.vsp = 1
    if (dir == 2) block.hsp = -1
    if (dir == 3) block.vsp = -1

    block.update = function(this)
        sfx(8,3)
        sfx(9,1)
        this.timer -= 1
        this.x += this.hsp
        this.y += this.vsp
        if this.timer == 0 then
            del(entarr,this)
            setat(this.x,this.y,27)
        end
    end

    block.draw = function(this)
        outline_sprite(28,0,this.x,this.y,false,false)
    end

    add(entarr,block)

end


-->8
--pickups

function pickup(x,y,sp)
    local pup = {}
    pup.x = x
    pup.y = y
    pup.bl = 0
    pup.br = 8
    pup.bt = 0
    pup.bb = 8
    pup.z = 0
    pup.sp = sp
    pup.update = function(this)
        if checkcolent(this,"player") then
            this.action(this)
            del(entarr,this)
            sfx(this.snd,3)
        end
        if (this.z > 0) this.z -= 0.5
    end
    pup.draw = function(this)
        outline_sprite(this.sp,0,this.x,this.y - this.z,false,false)
    end
    return pup
end
function smallkey(x,y,place)
    if (dungeonsave[place] == 0) return
    newdebris(x,y,177)
    local this = pickup(x,y,161)
    this.z = 0
    this.place = place
    this.snd = 14
    this.action = function(this)
        dungeonsave[place] = 0
        dungeonkeys[mapnum] += 1
    end
    add(entarr,this)
end

function triforce()
    local this = pickup(28,28,154)
    this.timer = 0
    this.snd = 26
    this.action = function(this)
        wingame()
    end
    this.draw = function(this)
        this.timer += 0.02
        circfill(64,64,32 - sin(this.timer),10)
        circfill(64,64,25 - sin(this.timer),7)
        outline_sprite(this.sp,0,this.x,this.y - sin(this.timer),false,false)
    end
    add(entarr,this)
end

function bigheart(x,y,place)
    if (dungeonsave[place] == 0) return
    local this = pickup(x,y,176)
    newdebris(x,y,177)
    this.z = 4
    this.place = place
    this.snd = 14
    this.action = function(this)
        local p = entarr[1]
        dungeonsave[place] = 0
        p.hpmax += 1
        p.hp = p.hpmax
        maxhp = p.hpmax
        newtext("you got a heart container!\nyour life increased!")
    end
    add(entarr,this)
end



function heartpup(x,y)
    x = x
    y = y
    local heart = pickup(x,y,178)
    heart.z = 4
    heart.snd = 7
    heart.action = function(this)
        local p = entarr[1]
        p.hp += 1
        if (p.hp > p.hpmax) p.hp = p.hpmax
    end
    add(entarr,heart)
end

function rocpup(x,y)
    local roc = pickup(x,y,180)
    roc.z = 4
    roc.snd = 14
    roc.action = function(this)
        hasroc = 1
        newtext("you got roc's feather! press\n🅾️ to hop around!")
    end
    add(entarr,roc)
end

function powpup(x,y)
    local roc = pickup(x,y,181)
    roc.z = 4
    roc.snd = 14
    roc.action = function(this)
        haspow = 1
        newtext("you got the power bracelet!\npress 🅾️ to lift stuff!")
    end
    add(entarr,roc)
end

function flippup(x,y)
    if (hasflips == 1) return
    local roc = pickup(x,y,185)
    roc.z = 4
    roc.snd = 14
    roc.action = function(this)
        hasflips = 1
        newtext("you got the flippers! you\ncan swim safely now!")
    end
    add(entarr,roc)
end

function orepup(x,y,place)
    if (dungeonsave[place] == 0) return
    local roc = pickup(x,y,139)
    roc.z = 4
    roc.snd = 14
    roc.action = function(this)
        dungeonsave[place] = 0
        newtext("you got magic ore! there\nmay be more hidden!")
    end
    add(entarr,roc)
end
-->8
--npc code

function newnpc(x,y,sp)
    this = {}
    this.sp = sp
    this.x = x
    this.y = y
    this.name = "npc"
    this.action = function()
    end
    this.draw = function(this)
        outline_sprite(this.sp,0,this.x,this.y,anim,false)
    end

    this.update = function(this)
    end
    add(entarr,this)
    return this
end
-->8
--textbox

function newtext(st)

    for obj in all(entarr) do
        if (obj.name == "text") del(entarr,obj)
    end
    this = {}
    this.st = st
    this.x = 1
    this.y = 0
    this.name = "text"

    this.update = function(this)
        pause = true
        this.x += 1
        if (btnp(🅾️) and this.x > 4) del(entarr,this)
        if (btnp(❎)) this.x = 100
    end
    this.draw = function(this)
        rectfill(4,6,124,26,10)
        rect(4,6,124,26,0)
        local s = sub(this.st,1,this.x)
        for x=-1,1 do
            for y=-1,1 do
                print(s,7 + x, 11 + y,0)
            end
        end
        if s != this.st then
            sfx(15,1)
        end
        print(s,7, 11,7)
    end
    add(entarr,this)
end

-->8
--behavior triggers

function noenemies()
    this = {}
    this.update = function(this)
        if ckforenemies() == true    then
            this.action()
            del(entarr,this)
        end
    end

    this.draw = function()
    end
    add(entarr,this)
    return this
end

function blocktrigger(x,y)
    this = {}
    this.update = function(this)
        if spcheck(x,y) == 27 then
            this.action(this)
            del(entarr,this)
        end
    end
    this.draw = function()
    end
    add(entarr,this)
    return this
end
