
function npal()
    pal()
    for ii = 1,15 do
        pal(ii,peek(12160+ii),1)
    end
end

function city_back()
    cls()
    map(24,18,0,32,16,8)
    rectfill(0,96,128,128,8)
end


function _init()
    npal()
    --poke(0x5f2e,1)
    music(36)
    cartdata("bram_blood_moon")
    sv_dat = {}
    item = {}
    i_ch = 1

    aty = 0
    atx = 0
    save_exit = false
    d_y = 128
    x_hold = 0
    repeat
        x_hold = btn(❎) and x_hold + 1 or 0
        city_back()
        map(8,18,0,0,16,6)
        for i = 0,2 do
            hh = peek(24096 + i*64)
            h = peek(24097 + i*64)
            ii = i*16
            rectfill(24,65+ii,104,79+ii,14)
            rect(24,65+ii,104,79+ii,11)
            if hh != 0 then
                print("bram "..tostr(i),26,70+ii)
                draw_life(hh,h,60,67+ii)
            else
                print("new game",26,70+ii)
            end
        end
        print("press 🅾️ to load",32,58)
        print("hold ❎ to reset",32,50)
        atat = aty*16+68
        spr(163,16,atat)
        if x_hold != 0 then
                rectfill(24,atat-3,24+(80*x_hold/60),atat+11,8)
        end
        att = aty
        if (btnp(3)) aty += 1
        if (btnp(2)) aty -= 1
        if (aty != att) sfx(8)
        aty =    clamp(0,2,aty)
        atx =    clamp(0,1,atx)
        flip()
    until x_hold == 60 or btnp(🅾️)
    if (x_hold == 60 or peek(24096+aty*64) == 0) new_game(aty)
    sfx(1)
    transition_out()
    load_bin(aty)
    an = 0
    p_arr = {}
    load_mem()
    earr = {player(xx*8,yy*8)}
    p1 = load_map(mx,my,0,0)
    load_secret(mx+my*16)
    spawn()
    load_objs()
    transition_in()
    bombs = clamp(0,99,bombs)
    arrows = clamp(0,99,arrows)
end

function dump()
    e = pl()
    earr = {e}
end

function _update60()
    flash = false
    an += 1
    if (an > 20) an = 0
    if mx != mx2 or my != my2 then
        p2 = load_map(mx,my,16,0)
        offx = 0
        offy = 0
        if (mx2 > mx) offx = 128
        if (mx2 < mx) offx = -128
        if (my2 > my) offy = 112
        if (my2 < my) offy = -112
        mx = mx2
        my = my2
        p1 = load_map(mx,my,0,0)
        scroll(offx,offy)
        dump()
        spawn()
        load_secret(mx+my*16)
        load_objs()
        safe_x = pl().x
        safe_y = pl().y
    else
        if btnp(6) then
            poke(0x5f30,1)
            pause()
        end
        for e in all(earr) do
            e:update()
        end

        pl().pl = item[8]+2
        pl().lv = item[8] + 1
    end
    if flash then
        cls()
        flip()
    end
    if save_exit then
        save(aty)
        save_exit = false
    end
end

function _draw()
    hp = clamp(0,mhp,pl().hp)
    pl().hp = hp
    cls()
    set_pal(p1)
    d_map(0,0,0,0)
    d_loop()
end

function d_loop()
    for ii = -8,128 do
        for e in all(earr) do
            if (flr(e.y) == ii) e:draw()
        end
    end
    npal()
    hud()
end
-->8
--base object

function object(x,y)
    return {x = x, y = y,z=0,
    typ = "base",
    look = "none",
    flg = 0,
    state = 1,
    solid = true,
    hp = hp,
    lv = 0,
    sp = 0,
    pl = 0,
    hsf = 0,
    hsp = 0,
    vsp = 0,
    bpl = 0,
    dir = 0,
    bspd = 0.5,
    a_time = 0,
    a_spd = 15,
    s_time = 0,
    d_type = 0,
    b_top = 0,
    b_bot = 7,
    b_lef = 0,
    b_rig = 7,
    af = 0,
    delete = function(this)
        this.df(this)
        del(earr,this)
    end,
    df = function(this)

    end,
    update = function(this)
        this.spd = this.bspd
        this.bpl = this.pl
        ms = this.state
        this.s_table[this.state](this)
        if (this.state != 3) then
            for t in all(earr) do
                if (this.typ == t.look and box_col(this,t)) then
                    damage(this,t)
                    break
                end
            end
        end
     if (this.state != ms) this.c_table[this.state](this)
        if (this.hp <=0) then
            this.delete(this)
        end
    end,
    draw = function(this)
        ind = 42560+this.af*24+this.dir*6
        if (this.a_time > this.a_spd/2) ind += 3
        s = peek(ind)
        fh = peek(ind + 1)
        fv = peek(ind + 2)
        for i = 1,15 do
            pal(i,0)
        end
        for i = -1,1 do
            for j = -1,1 do
                spr(this.sp+s,this.x+i,this.y-this.z+j,1,1,fh==1,fv==1)
            end
        end
        if this.z != 0 and an%2 == 0 then
            circfill(this.x+4,this.y+4,2.5,0)
        end
        set_pal(this.bpl)
        spr(this.sp+s,this.x,this.y-this.z,1,1,fh==1,fv==1)
        npal()
        if (st_tile(this) == 17 and this.solid) spr(170,this.x,this.y+1)
        end}
end
function st_tile(this)
    return mget(this.x/8+0.5,this.y/8+0.5)
end
function apply_move(this)
    this.x += this.hsp * this.spd
    this.y += this.vsp * this.spd
end
function apply_col(this)
    if this.hsp != 0 or this.vsp != 0 then
        anim(this)
    else
        this.a_time = 0
    end
    if not this.solid then
        apply_move(this)
    else
        bb = 0
        if (this.hsp < 0) then
            bb = this.b_lef
        else
            bb = this.b_rig
        end
        side = (this.x + bb + this.hsp*this.spd)/8
        if (fget(mget(side,(this.y + this.b_bot)/8),0) or fget(mget(side,(this.y + this.b_top)/8),0)) this.hsp = 0
        this.x += this.hsp * this.spd
        if (this.vsp < 0) then
            bb = this.b_top
        else
            bb = this.b_bot
        end
        side = (this.y + bb + this.vsp*this.spd)/8
        if (fget(mget((this.x + this.b_lef)/8,side),0) or fget(mget((this.x + this.b_rig)/8,side),0)) this.vsp = 0
        this.y += this.vsp* this.spd
    end
    this.x = clamp(-5,125,this.x)
    this.y = clamp(-5,109,this.y)
end
function clamp(l,r,i)
    if (i < l) return l
    if (i > r) return r
    return i
end
function check_int(x,y,flg,func,this)
    m = mget(x,y)
    if (fget(m,flg))func(x,y,this)
end
function bbox(this)
    return {this.x + this.b_lef,this.x+this.b_rig,this.x+this.b_lef,this.x+this.b_rig,this.x},{this.y+this.b_top,this.y+this.b_top,this.y+this.b_bot,this.y+this.b_bot,this.y}
end
function f_cor(this,flg,func)
    bbx,bby = bbox(this)
    for i=1,5 do
        check_int(bbx[i]/8,bby[i]/8,flg,func,this)
    end
end

function anim(this)
    this.a_time += 1
    if (this.a_time > this.a_spd) this.a_time = 0
end

oxt = {8,0,-8,0}
oyt = {0,8,0,-8}
function calc_off_e(this)
    return oxt[this.dir+1],oyt[this.dir+1]
end

function dist(x1,y1,x2,y2)


    return abs(sqrt(sqr(x2-x1)+sqr(y2-y1)))
end

function sqr(xx)
    return xx*xx
end


-->8
--memory string
mem = "010101010101010101010101010114141414141414141414141414141414142434010101010414141414141424340101010101010414141414243401010101010101010414142434010101010101010101010414141414142434010101010101041414141424340101010101010104141414243401010101010101010414142434010101010101010101041414243401012501010125010104141424340101012501250101010414142434010101012501010101041414243401010f01010101010104141424340101010101010101010101010101010101010101010101041414140a1a1a2a3a3a391c05010414140a1a1a2a3a3b3a391c050104140a1a082a3a3b3a0d1d01010104140b1b092b3a3b3a0e1e0101010414140b1b1b2b3a3b3a391c0501041414140b1b1b2b3a3a391c050104143838111111111111110502010414050505050505050505050505041402020202020202020202020202021646262626360202020202052f3816462636020205050505020216164626262636020202020202052f3816462636020205353505020216162626263602020202020202052f38164626361c0202020202020216162626360202020202020202052f38164626360202020202020202161616462626263602020202020505051646262626360202020202020202013535010101010101010101041414141414243418180414141414141646262626360202020202021616164626262636020202020202041446262626360202020202021616164626262636020202020202041414262626360202020202021616161626262636020202020202041414142626360202020202021616161626262636020202020202041414141416462626263602020202020216161646262626360202020202020414462626263602020202020202161646262626360202020202020204142626263602020202020202021616262626360202020202020202041426263602020202020202020216162626360202020202020202020414462626263602250202250202161646262626360204141424340216164626262636020505050505021616462626263602051111110502161646262626361c050202020202161646262626360505020202020216160505050505050505050505050505164626262636161616462626262616462626261d020202020202161611111111111111111111111111111111113311111111113311111111111111111111331111111111111111111133111133111133111111114626263616164626262636052f380202020202020202020202052f3838381111113333111105020104143838111133111133110502010414383833331133111133050201041426262636020202020202022323113838111111113311111111111111383811111111111111331111111138381111331111111111111111113838111111111133111133111111381f11111111111111050201041411111111111111111105020104141424340119011901190119010414142434020202020202020202041402020202020202020202020204141424340101350101013501010414142434010101350135010101041414243401010101350101010104140202020202020202020202161616164626262636020202020202020216462626263602020202020202021646262626360205050505050202164626262636020504243405020207070707070707010101010101010707070707070701010101041414070707070707070101041414141407070707070707353504141414140101010101010107070707070707142434010101010707070707070714141424340101070707070707071414142434353507070707070707070707070707070101011616462607070707070707010101011616160707070707070701010101011616070707070707070101010101011626360101010101070707070707072626360101010107070707070707462626360101010707070707070716462626360101070707070707070707070707070707070707070707070707070707131307070707070707010101010101010101010101070701010414141414142434010107070101012501010125010101010707010101012501250101010101071646262626360101010101041414050104142434101004142434020505010235350210100235350201050501350202351010350202350105050101010101101001010101010510101010101010101010101010051010101010101010101010101010051010101010101010101010101014140a1a2a3b390101010101041414140b1b2b3b39010101010104141424340135353535353535010414340101010101010101010101010405010414241f10100414243402053e3a3901051903010101010104143e3a3901050505010101010104143e3a3901010101010101010104143e3a39010101010101010101010102024902020202020202020202023e3a1414141414141414141414143e3a39010201010101010102013e3e3a39010505050505050505013e3e3a39011901010101010102013e3e3a39010424340101042434013e010101010201010101010102013e3e3a39010201010101010102013e3e3a39010201010101010102013e3e3a39010201010101010102013e3e3a39010201010101010102010101010101020101010101010201013e3a3901020101010101010201013e3a3901020101010101010201013e3a3901020101010101010201013e3a3901020101010101010201012d2e3c3a3901012c2e2e2e2e2e3d2c2e3d3a3901012d2e2e2e2e2e3c1a1a2a3a3b39050301010302013e1a2a3a3a3a1f02020202020202021b2b3a3a3a1f02020202020202021b1b2b3a3b39050301010302013e142434010101010101010101140a1416462627360101010101040a1a14164626261f0101010101040b1b141646262736010101010101140b07070713130707070713130707070707070707070702020202161616070707070707070202020202020207070707070707020216164626260707070707131302021616462626070707070713130101161646262643434343434343434343434343431f2323232323232323230043434343434343434343434343004343432f3e12121212101212121212121f2f3e211212212121211212122d2e2f3e2112122121212112121212122f3e211212212121211212122c2e2f3e211212212121211212213e2f2e3d121212212121211212213e2f1212121212212121211212213e2f2e3c121212212121211212213e2f3e0000000000004100000000003e3e0000000000004100000000002d3e0000000000004100000000002c3e0000000000b54100000000001f3e0000000000b64100000000001f2f3e121202020202121212123e2f2f3e120202121202021212123e2f2e3d120212121202020202122d2e49121202020202120202021212122e3c120212121202020202122c2e2f3e121212181212121212123e2f2f3e121247121212124712123e2f2f3e120f12121212121212123e2f2f3e121212181818121212123e2f2f3e120f12181212121212123e2f2f3e121212000000121212123e2f2f3e121247121212121212473e2f2f3e124712121212121247123e2f2f3e471212121212124712123e2f2f3e121247121212471212123e2f2f3e124712121247121212123e2f2f3e212121121212212121213e2f2f3e211212121212121212213e2f2f3e211212212121212121213e2f2f3e212121212121211212213e2f2f3e121212121221211212123e2f2f3e121221211212121212123e2f2f3e212121212121211212122d2e2f3e2121212121212112121212122f3e212121212121211212122c2e2e3d121212212121212121213e2f1212121212212121212121213e2f2e3c121212212121212121213e2f2f3e212121212121212121213e2f4912121212212121212121213e2f2f3e121218181818181818183e2f2f3e181818181818181812123e2f2c2e2e2e2e2e2e2e2e2e2e2e2e3c3e121212127e12127e12127e123e3e121212127f12127f12127f123e2d2e3c101012121212121212122d2f2f6c7c1010101010101010101f2f2f6d7d1010101010101010101f2c2e3d101012121212121212122c3e1212121212121212121212123e2d2e2e2e2e2e2e2e2e2e2e2e2e3d2f3e121221212121212112123e2f2f3e121212181818121212122d2e2f3e1212121818181212121212122f3e121212181818121212122c2e2f3e181818181818181818182d2e2f3e181818181818181818182c2e2f6d7d1212101010121212123e2f2f2f2f2f2f2f2f2f2f2f2f2f2f2f2f2c2e2e2e2e2e2e2e2e2e2e3c2f2f2d2e2e2e2e2e2e2e2e2e2e3d2f2e3d121212121212121212122d2e2e3c121212121212121212122c2e2e3d121212121212121212123e2f2e3c121212121212121212123e2f2f3e121212121212121212122d2e2f3e121212121212121212122c2e2f3e121212121212212121213e2f2f3e124712471247124712123e2f2f3e181818181818181818183e2f2f3e121247474747474712123e2f2f3e121212101010121212123e2f2f3e121212121212121212123e2f2f3e441212121212121212443e2f2f2d3c1212121212121212122d2e2f2c3d1212121212121212122c2e2f2f2f2f2f3e123e2f2f2f2f2f2f2f2c2e2e2e3d122d2e2e2e2e3c2f2f2d2e2e2e3c122c2e2e2e2e3d2f1212121212121212121212123e2f2f3e12121212121212121212121212121212121212121212121212122f2f2f2f2f3e493e2f2f2f2f2f2f4912121212121212121212121249491212121212121212121212121212121212121212121212121212494912121212121212121212123e2f2f3e1212121212121212121212492f2f2f2f2f3e183e2f2f2f2f2f2f2f6c7c1212101010121212123e2f6969695b5b5b5b5b5959595b5b5b5b5b0700696969010203040400000004040303030a0069696901030a0c0a0000000a0c0a09090a0069696901010303040f0f0f08030302020a00696969d0828282828a8a8a82828282900f00696969d0828282828b8b8b82828282d80f00696969d08284828386868683828482d80f000101040d0909090906060603032424030f00a0a1a2a2a2a2a2a2a2a2a2a2a2a2a2a20700e0e1efeeeeeeedededeeeeeeeeeff4f20b00e0e1ceceeecfcfeee7fde8ceceeff4f20b00e0e1ccc1c1a7a7a7a8a9aac6c7c8e2e00b00e0e1efedededeeeeeeeeeee5f5e6e2e00b00e0e0e0e0e1eeedededeef4f2f2f2f2f20800e0e1eeebeeebe7f6e8ebeeebeeebf4f80800e0e1efececece5fce6ecececeff4f2f208005b5b5b5c5c5a5a5a5a5a5a5c5c5b5b5b0700030303040408080809092424030303030a0009097778090a090c090a0977780902020a00020305515151969798997979510909090a00918285858582929394958285858582900f00d0828585838c8c80808a8a83858582900f0081817e7e7e8080808080807e7e7e81810f0003030303080f0f0f0f0f0f03020101010f00a2a2a2a2a2a2a2a2a2a2a2a2a2a2a1a00700f8f3efeaeeeae7f6e8eaeeeaeeefe2e00b00f2f3efeeeeeee3f7e4eeeeeeeeeff4f20b00e0e1c0c1c1c1e5f5e6c1c1c0c0c0f4f20b00e0e1efeeeeeeedededeeeeeeeeeff4f20b00f2f3efeecfeeeececeeeeecfeeeff4f20800f2f3efeeeeeeeeedededeeeeeeefe2e00800f2f3eeeaeeeaf0d4d5f1eaeeeaeef4f208005b5b5b5b5b5a5a5a5a5a5a5a5a5a5a5a07000303040a090a090909090a0c0a0901010a00020209090908070606070809090908010a0009090a090a090c0b0b0b0c090a090a090a00918284828382828283828482d80101010f0091828282828a8a8a82828282d80101010f00d08284828386868683828482d80101010f0081817e7e7e7e7e7d7c7d7e7e7e0303020f00e0e0e0e0e1eee7a3e8eee2e0e0e0e0e00c00e0e1efedededeee7f6e8eeeeeeefe2e00b00f2f2f3c0c1c1c3a8a9aac1c1cccce2e00b00f2f3efbcbbbceebbbbeebcbbbceff4f20b00f8f3c0c1c1c3c3c1c1c2c2c1c1c0f4f20b00f8f3c0c1c2c1c6c7c8c1c2c2c1cce2e00800e0e1eeeaeeeae3f7e4eeeaeeeaeee2e00800f2f3eeeeeeeee5f5e6ebeeebeeeef4f208005a5a595b5b5b5b5959595a5a69696969070001010f030303030f000001016969696907000101090907060e0e00000a0a6a6a6a6a07000909090909090f00000009095a5a5a5a0700010204040406060000000e0e0e0a090a0700010203030306060000000f0f0f0977780a00010979797979790000000979797979070a00020979797979790f0f0f7979797979090a00e0e0e0e0e1eee7a3e8eee2e0e0e0e0e00800a0a1a2a2a2a2a2a2a2a2a2a2a2a2a2a20700e0e1b7eeeaebeaeeeaebeaeeeaebf4f80700f2f3efeeeeeeeee7f6e8eeeeeeeff4f20b00f2f3efeecfeecee5f5e6cfeeceefe2e00b00e0e1efeeeeeeeeedededeee7f6e8e2e00800e0e1b5b5b5cfe7f6e8cfcfe5fce6e2e00800f2f2f2f2f2f3e5f5e6f4f2f2f2f2f2f2080069696969695b5b5a5a5a5a5959595a5a070069696969695f5f5f5f5f5f5d5d5d5f5f07006a6a6b6b6d6e6c6c6c6c6c6e6d6b6b6907005a5a5a5a5b5b595959595b5b5a5a5a5a07000a090a090a090f0f0f0f0a090a090301070077780909090e0e0e79797979797909010a00070707777800000079797979797909010a0009797979090f0f0f77787778090909020a00e0e1b7eeeeeeeeeeeeeeeeeeeeeef4f20000a2a2a2a2a2a2a2a2a2a2a2a2a2a2a1a00700f2f2f2f3eeeeedededeee2e0e0e0e0e00700f2f3e7f6deebebeeeeebebddf6e8f4f80b00e1efe5f5e6eef0d4d5f1eee5f5e6efe20b00e0e1eeeeeeeee7f6f6e8eeeeeeeee2e00800e0e1eeeeb0b1b2b3b3b4b1b0eeeee2e00800f2f3bbbebebee5f5f5e6bebebebbe2e008005a5a5a5a5a5a5a59595964646464636307005f5f5f5f5f5f5f0000006f6f6f6f6f6f0700696969696969690000000e0e0904020207005a5a5a5a5a5a5a0f0f0f0f0f010101010700010103040505040e0e0e0e03010101010700010102030451510f00000f5205050302070001010251520406070f0f070851090301070002030404040909090909090909090a0a0700f2f2fefefef2f2f2f2f2f2fefefef2f20000e0e1ddf6deb5b5b5b5b5ebb5b5b5f4f20b00e0e1c9cacbc2c2a4a5a6a7a7c1cce2e00b00f2f3efeaeaeaeae3f7e4eaeaeaefe2e00b00e0e1efebebebebe5f5e6eeeeeeeff4f80b00e0e1efeebfbeeee7f6e8bebfb7efe2e00700e0e1c1c1ebebeba8a9aac3ebebeff4f20700e0e1efeeeeeeedededeeeeeeeeeeeff4070063636161615959595961616163635a5a07006f6f6f6f6f0f0f0f0f6f6f6f6f6f0909070002034e094e094e0e0e0e4e094e094e0907000102034e094e09000000094e094e0909070001094e094e094e2323234e094e094e0907000203090a090a090c0c090a090a09040207000101010405050906060606060709080307000a0a09090b090b090b095151525209090700f2f3efeeeeeeeeeeb7eeeeeeeeefe2e00000f2f2f2f2f2f3e7f6e8f4f2f2f2f2f2f20b00e1eebbbcbdbee3fbe4bfbebdbcbbeee20b00e0e1edededeee5f5e6eeeeeeeeefe2e00b00f2f3efb6b6eeeeb6b6eeeeb6b6eff4f20b00e0e0e1edededeee7f6e8eeeeeee2e0e00700f2f2f2fefefef3e3f7e4f4fefefef2f20700f8f3efeaebebeae5f5e6eaebebeaeff407005a5a626262595959626262636362626207004f4f2525255454542727272525253c3c00004f4f2f2f2f2f2222222222272727272700004f4f262626261818181818252525212100004f4f4f4f4f4f5050505050282828171700000203030710111213141506060804030207000324040b0b090a0a0a0a090b0b0909020700090a0909090909090909242402025f5f0700e0e0e0e0e0e1efe7a3e8efe2e0e0e0e00000f2f3c0c1c3c3a7a7a7a7c3c3c1c0f4f80b00e0e1efeeeeeee7f6f6e8eeeeeeefe2e00b00e0e1efeeb0b1b2b3b3b4b1b0eeefe2e00b00f2f3efbcbebfe5f5f5e6bfbebcefe2e00b00e0e1efb7eaeeeaeeeaeeeaeeeaeff4f20700f2f3efececeff0d4d5f1efececeff4f20700f2f2fefef2f2f2f2f2f2f2f2fefef2f207006262629f9f616161616161616161619b07003c3c3c2257585858572d2d2d3d3c3c3c00002727275454545454542f2f2f3c3c3c3c000019191b1b19212222222221191d1d1d1d0000161616161617181818181716161616160000020209090e0e23232323090e0e0302010700020224040f0f060e0e0e060f0f06010107005f5f5f5f5f5f5f5d5d5d5f5f5f5f5f5f0700e0e0e0e0e0e1efe7a3e8efe2e0e0e0e00000f2f3bdbcbbbfe7f6e8bbbcbdbeefe2e00b00e1ccc6c7c8c3a8a9aaa7a7a7a7c1cce20b00e0e1c9cacbc2a4a5a6a7a7a7c1cce2e00b00e0e1efededede5f5e6eeeeeeeeefe2e00b00f2f3b5b5b8ebebb8b8ebebb8b5b5f4f20700f2f3efeebcbee7f6e8eebebceeefe2e00700f2f3c1c1c3c3a8a9aaa7a7c1c1cce2e007009b9b9b9b9b9e9e9b9b9b9b9b9b9d9d9d00003c3c2d2d3d2d2f2f3636373838372f2f00003c3c3c3c253d252222222d3636362f3c00001d1d1d1d212222181818211919191919000016161616171818181818171616161616000001010304040f0f0f0f0f0303040402010700010101011646164c164645464416461600005f5f5e5e5e5e5e5e5e5e5e5e5e5e5f5f0700e0e0e0e0e0e1efe7a3e8efe2e0e0e0e00000e0e1b5b9b5ddf6e8eeeeedededeee2e00700e0e1c1c1a7a8a9aac3c3c3c6c7c8e2e00700e0e1b8b8ebebebdadbdcebe5fce6e2e00700e0e1efd9d9d9d9e3f7e4d9d9d9eff4f20700f2f3eeeaeeeaeee3f7e4eaeeeaeee2e00700e0e1b8b8c3c3ebe3fbe4ebc3c3b8e2e00700e0e1eef4fefef3e5f5e6f4fefefef2f807009d9d9e9e9b9b9b9b9c9c9c9b9b9b9b9b00002f2f2f2f2f29292954545431313c3c3c00003c3c3d2d35373838383735222222222d000019191921252f2f22222222545454542500001616163b2d2d2d181818183c3c3c3c3c00004242424219191943434343191919424200001616464646444416444446164645161600005f5f5f5f5f60605f5f5f5f5f5f5f5f5f0700e0e0e0e0e1efe7a3e8efe2e0e0e0e0e00000e0e1efeeeeeee7f6f6e8eeeeeeefe2e00700e0e1eeeeb0b1b2b3b3b4b1b0eeeee2e00700e0e1eeeaeeeae5f5f5e6eae7f6e8e2e00700f2f3c0c0c0c0c0eeeed9d9c9cacbe2e00700e0e1efededede7f6e8eeeeeeeeefe2e00700e0e0e1c6c7c8a8a9aaa7a7a7c1c1e2e00700f3c1c3a8a9aaa7a7a7a7a7a7c1c1e2e007009b9b9b9c9c696969696969699c9b9b9b00003c3c2518189a9a9a69696a6a182f2f3c000025252554549b9b9b9b9b9b9b542f2f2f000025252121191947474747191921213c3c00003c3c3b3b48483f41414048483b3b3c3c00003c3c3b3b3f3f4141414041413b3b3c3c0000164516444d4d4d4d4d4d4d4d3c3c3c3c00005f5f5f5e5e5e5e5e5e5e5e5e5e0402020700e0e0e0e0e0e1efe7a3e8efe2e0e0e0e00200e0e1eeeeedededeef4f2f2f2f2f2f2f20f00e0e1c1c1a7a7a7a4a5a6c2c2c1c1f4f20f00e0e1c1c1a7a7a7a8a9aac3c3c1c1f4f20f00e0e1edededeee7f6f6e8eeededede2e00f00e0e1eeeeeeeee3fafae4eeeeeeeee2e00f00e0e1efeaeeeae5f5f5e6e7f6e8efe2e00f00e0e1efeeb7eeeeeeeeeee5f5e6efe2e00f009b5a5a5a5969696969696969695a5a5b07003c010305009a9a9a9a9a9a9a9a0303030700300909050f5a5a595959595a5a0909090700010101010607080000000009090909090700013b73707070737575757572717270700a00013b737271727375757575727171723b0a00013b73707070737474747473707070700a000203090a090a090b0b0b0b090a090a090700e0e0e0e0e0e1efe7a3e8efe2e0e0e0e00800f8f3efeebcbee7f6e8eebebceeefe2e00f00f2f3efeeecece5f5e6eeececeeeff4f20f00f2f3efeaeaeaeeeeeeeeeaeaeaeff4f20f00e0e1edededeee7f6f6e8eeededede2e00f00e0e1efeeeeeee3fafae4eeeeeeefe2e00f00e0e1efe7f6e8e5f5f5e6eaeeeaefe2e00f00e0e1efe5f5e6eeeeeeeeeeeeb7efe2e00f005b5b5c5c5a595959595a5a5a5a696969070003030909092323232307080802010101070009090707080303030405050504010101070009090910111213141506060201010101070070707171717376767673717171733b010a003b737070707375757573707b70733b010a0070707070737375757573707070733b010a00090c0a090a09232323090a09030201010700e0e0e0e0e0e1efe7a3e8efe2e0e0e0e00700e0e0e0e0e0e1e7f6e8eeedededeee2e00f00f2f3c0c0c1c1a8a9aaa7c1c1c0c0f4f20f00f2f3efebebeff0d4d5f1efebebeff4f20f00e0e1edededeee7f6f6e8eeededede2e00f00e0e1efeeeeeee3fafae4eeeeeeefe2e00f00e0e1efe7f6e8e5f5f5e6eaeeeaefe2e00f00e0e1efe5f5e6eeeeeeeeeeb7eeefe2e00f00d0abababababacaeafadabababababd80000d0abababababacaeafadabababababd80000d0abababababacaeafadabababababd80000d0abababababacaeafadabababababd80000d0abababababacaeafadabababababd80000d0abababababacaeafadabababababd80000d0abababababacaeafadabababababd80000d0abababababacaeafadabababababd80000e0e0e0e0e1efe7a3e8efe2e0e0e0e0e00400e0e0e0e0e0e1e7f6e8eeedededeee2e00f00f2f3c0c0e9e9c9cdcbccccc6c7c8e2e00f00f2f3efeeebebeeeeebebeee3f7e4e2e00f00e0e1e7fde8a7a7a7a7a7a7e5f5e6e2e00f00e0e1e3fbe4efccc0c0c0c0ccc0c0e2e00f00e0e1e5f5e6dadbdbdbdbdbdbdbdbdce20f00e0e1efeeeee5f5f5f5f5f5f5f5f5e6ec0f00d0d7d1d2d1d2d3d4d5d6d1d2d1d2d7d80000d0d7d1d2d1d2d3d4d5d6d1d2d1d2d7d80800d0d7d1d2d1d2d3d4d5d6d1d2d1d2d7d80900d0d7d1d2d1d2d3d4d5d6d1d2d1d2d7d80400e0e0e0e0e0e1efe7a3e8efe2e0e0e0e00000e0e0e0e0e1efe7a3e8efe2e0e0e0e0e00000d0d7d1d2d1d2d3d4d5d6d1d2d1d2d7d80100e0e0e0e0e1efe7a3e8efe2e0e0e0e0e00a00e0e0e0e0e1efe7a3e8efe2e0e0e0e0e00200e0e1efeeeeefe7f6f6e8efeeeeefe2e00f00e0e1eeeeb0b1b2b3b3b4b1b0eeeee2e00f00e0e1efeaeeeae5f5f5e6eee7f6e8e2e00f00e0e1e7f6e8edededededede5f5e6e2e00f00e0e1c9cacbc2c2c2c2c2a4a5a6c1e2e00f00e0e1e7f6e8eeeeeeeeeee5fce6efe2e00f00eceee5fce6eeeeeeeeeeeeeeeeefe2e00f000000000000000000000000000000000000000000000000000000000031685796000000008ec7000088c800007fc700001ec74ec700006ec700000000186c29650000000087c87ec7e7c700000000000000002ec72fc70000000082c729652a6200000ec700000000000000000000000000004fc8000083c700003fc768383d950000bdc7fc4c000000000000c4c75fc70000000000000000000000001964396500000000000089c80000000000000fb700008bc88cc8000000008fb76cc4475cfb440000fd4b000000008dc8000000003ec7f1c7000000005ec700001b5e000084420000864800008ac70000000000000000000000000000000000002333166bd54cd7432d2a3b48706300007268223c145853437479593c5a656534128b5d6b000000000000a34299430000000000000000941e24b8000000000000000000000000000000009311000000000000465200000000000000000000000000000000000000000000000000000000000000000000000000000000000041670000000000000000000000004652000000000000000000000000000000000000000000000000000000000000692780110000811e00000000000000000000000000000000000000000000000000000000000024b80000000000000000000000000000000000006927000000000000000000000000000000000000605d425262520000000000b0000000000000000000000000000000000000000000007d11000000700000000000007b220000482200005b2100000000000000004e210000000000700000000000002c222322a822000000000000000000000000000000001a2200700000000000000000000000000000000000007808552100003821000000000070000000000000422100000000641242214c21780000000000000000000000007068110000003000003322000068000000000068002c225521000000000000007067114d2100904221000000002422781500002822000100000000b42200000070000000000000582100006921000000000000000000000000000000000000007067110000000067116711000000000000681168116811671968116819681167116713671c0030641c0000000000000000374000006b1c671f651c00306b1c6b16681a0030000008800030671100000030671f0000000000e16f8007800000ac4000fbdc8000000000608067400000631100d10000003000000000608000a00c8000006414671c0030000000a052406f800000641c6f8000006c1c6c1c6c1c00301000671700000030681c771f00006418000000000880641c00ce00dd00ed6d400000003068110000334067c10000088000a000002240000000000000000000000030003000a000006f800000671c003000000000b240000000000000000000000030012305ef08db0ab303ef0bf30fab0de30425082d0c430d2c019301b30d2b083a8080808080808080808080800085000054550000808040000000008080000000401100800080401012000080800000004000458080804010111111000000000000000044440040100000003321110000a066a0101010100010590032120700000000001111120000200033334040000000000010104550458084808444400000000000000000000000000000000000000060000000400020610000004500000014007057002170002222003455662200204011300070000011335392660045330000604700413033005062000000693000406000000000aa233300000000421224001140002100001690603372456755120090003000a0202233604266009959000100200210010110300310000100000100000100000100000100200300010110201301000000100100010010101101"

function load_mem()
    for i = 0,18432,2 do
        st = sub(mem,i+1,i+2)
        poke(32768 + i/2,tonum("0x"..st))
    end
    for i = 18432,#mem do
        st = sub(mem,i+1,i+1)
        poke(41984 + i-18432,tonum("0x0"..st))
    end
end

function to_bin(n,dep)
    xx = n
    bin = ""
    while (xx > 0) do
        bin = tostr(xx%2)..bin
        xx = flr(xx/2)
    end
    while (#bin < dep) do
        bin = "0"..bin
    end
    return bin
end
-->8
--player
function pl()
    return earr[1]
end

flag_tab = {
    function(this)end,
    function(this)
    sfx(6)
    transition_out()
    local mm = mx + my*16
    local ml = peek(40960+mm*2)
    local mxy = peek(40961+mm*2)
    mx = ml%16
    my = flr(ml/16)
    mx2 = mx
    my2 = my
    this.x = (mxy%16)*8
    this.y = flr(mxy/16)*8
    safe_x = this.x
    safe_y = this.y
    p1 = load_map(mx,my,0,0)
    dump()
    spawn()
    transition_in()
    load_secret(mx+my*16)
    load_objs()
    music(get_music())
    end,
    function(this)
        if (this.typ == "jump") return
        this.hp -= 1
        this.x = safe_x
        this.y = safe_y
        this.state = 3
        this.hsp = 0
        this.vsp = 0
        sfx(3)
    end,
    function(this) end,
    function(this) end}

function d_ch()
    return function(this)
        this.s_time = 60
    end
end

function d_st()
    return function(this)
        this.bpl = 4+this.s_time%2

        if (this.s_time > 45) then
            this.spd = 1
            apply_col(this)
            r_to_id(this)

        else
            this.s_table[1](this)
            r_to_id(this)
        end
        this.typ = "shield"
    end
end

ps_tab = {
    function(this)
        this.typ = "player"
        move(this)
        set_d(this)
        apply_col(this)
        ch_act(this)
    end,
    function(this)
        r_to_id(this)
    end,
    d_st(),
    function(this)
        r_to_id(this)
    end,
    --arrow
    function(this)
        r_to_id(this)
    end,
    function(this)
        r_to_id(this)
    end,
    --boomerang
    function(this)
        r_to_id(this)
    end,
    --jump
    function(this)
        move(this)
        set_d(this)
        apply_col(this)
        this.jsp -= 0.25
        this.z += this.jsp
        if this.z <=0 then
            this.state = 1
            sfx(9)
        end
        ch_act(this)
    end,
    --dash
    function(this)
        r_to_id(this)
    end}

function base_it_st(this)
    this.sp = 132
    this.a_time = 0
    this.s_time = 10
    offx,offy = calc_off_e(this)
end

ch_tab = {
    function(this)
        this.sp = 128
        this.z = 0
        this.typ = "player"
    end,
    function(this)
        base_it_st(this)
        add(earr,sword(this.x+offx,this.y+offy,112,0,this,2))
    end,
    d_ch(),
    --bomb
    function(this)
        if (bombs > 0) then
            base_it_st(this)
            add(earr,bomb(this.x+offx,this.y+offy,this))
            bombs-=1
        end
    end,
    --arrow
    function(this)
        if arrows > 0 then
            base_it_st(this)
            p = projectile(this.x+offx,this.y+offy,114,0,this,1,"enemy")
            p.typ = "arrow"
            add(earr,p)
            arrows -= 1
        end
    end,
    --candle
    function(this)
        if not flame then
            sfx(29)
            base_it_st(this)
            p = projectile(this.x+offx,this.y+offy,0,0,this,1,"aa")
            p.dir = 0
            p.hsp = 0
            p.vsp = 0
            p.s_time = 10
            p.typ = "fire"
            add(earr,p)
            add(earr,a_obj(this.x+offx,this.y+offy,212))
            flame = true
        else
            sfx(8)
        end
    end,
    --fireball
    function(this)
        sfx(29)
        base_it_st(this)
        add(earr,projectile(this.x+offx,this.y+offy,116,0,this,1,"enemy"))
    end,
    --jump
    function(this)
        this.jsp = 3
        this.typ = "jump"
        sfx(7)
    end,
    --dash
    function(this)
        sfx(12)
        base_it_st(this)
        this.hsp = offx/8
        this.vsp = offy/8
     for i = 0,32 do
         apply_col(this)
      if (rnd()<0.2) add(earr,a_obj(this.x,this.y,228))
         this.x = clamp(0,120,this.x)
            this.y = clamp(0,104,this.y)
     end
    end}
function ch_act(this)
    if this.typ != "jump" then
        if (btnp(❎) and item[1] > 0) this.state = 2
        if (btnp(🅾️) and i_ch != 0 and item[i_ch+1] != 0) this.state = 3 + i_ch
    end
    local m = st_tile(this)
    for i=0,7 do
        if (fget(m,i)) flag_tab[i+1](this)
    end
end

function r_to_id(this)
    if (this.s_time <= 0) this.state = 1
        this.s_time -= 1
end

function set_d(this)
    if this.hsp != 0 then
        if (this.hsp) > 0 then
            this.dir = 0
        else
            this.dir = 2
        end
    end
    if this.vsp != 0 then
        if this.vsp > 0 then
            this.dir = 1
        else
            this.dir = 3
        end
    end
end
function move(this)
    this.hsp = 0
    this.vsp = 0
    if (btn(1)) this.hsp += 1
    if (btn(0)) this.hsp -= 1
    if (btn(3)) this.vsp += 1
    if (btn(2)) this.vsp -= 1
    if this.x > 124 then
        mx2 += 1
    end
    if this.x < -4 then
        mx2 -=1
    end
    if this.y > 108 then
        my2 += 1
    end
    if this.y < -4 then
        my2 -= 1
    end

end
function player(x,y)
    o = object(x,y)
    o.typ = "player"
    o.s_table = ps_tab
    o.c_table = ch_tab
    o.sp = 128
    o.pl = 2
    o.bspd = 1
    o.b_top = 3
    o.b_lef = 1
    o.b_rig = 6
    o.af = 0
    o.hsf = 3
    o.safe_x = x
    o.safe_y = y
    o.df = function(this)
        game_over()
    end
    return o
end
-->8
--mapping
function load_map(memx,memy,dx,dy)
    offset = memx*288 + memy*18
    for i=0,15 do
        n = peek(36352 + i + offset)
        for j = 0,13 do
            local n = peek(32768 + n*14 + j)
            if (mget((i+mx)%16+32,j) != 0) then
                for xx = 0,15 do
                    x1 = (xx%8)*2
                    y1 = flr(xx/8)
                    if (mget(x1+48,0+y1) == n) n = mget(x1+49,y1+((i+j)%2)*2)
                end
            end
            mset(i+dx,j+dy,n)
        end
    end
    --add flavor tiles
    for i = 1,14 do
        for j = 1,12 do
            mm = mget(i+dx,j+dy)
            if in_map_table(2,mm) then
                nn = mget(i+dx+1,j+dy)
                ix = i+dx+1
                jy = j+dy
                if (nn == 2) mset(ix,jy,107)
                if (nn == 32) mset(ix,jy,123)
            end
        end
    end
    --close buildings
    for i = 1,14 do
        for j = 1,12 do
        mm = mget(i+dx+1,j+dy)
        if in_map_table(3,mm) then
            nn = mget(i+dx,j+dy)
            if in_map_table(1,nn) then
                for k = j,0,-1 do
                    if not (set_border(i,k,dx,dy)) then
                        break
                    end
                end
                for k = j,13 do
                    if not (set_border(i,k,dx,dy)) then
                        break
                    end
                end
            end
        end
        end
    end
    flame = false
    return peek(36368+offset)
end

function in_map_table(y,input)
    for i = 0,10 do
        if (mget(64+i,2+y) == input) return true
    end
    return false
end

function set_border(ii,kk,dx,dy)
    ll = mget(ii+dx,kk+dy)
    if in_map_table(1,ll) then
        if in_map_table(0,ll) then
            mset(ii+dx,kk+dy,111)
        else
            mset(ii+dx,kk+dy,110)
        end
    else
        return false
    end
    return true
end

function load_objs()
    for xx = 0,15 do
        for yy = 0,13 do
            mm = mget(xx,yy)
            if (mm == 124) add(earr,int(xx,yy))
        end
    end

end

function c_fl(x,y,f)
    return fget(mget(x/8,y/8),f)
end

function d_map(x,y,sx,sy)
    for i = 0,15 do
        for j = 0,13 do
            sp = mget(i+x,j+y)
            fl = an>10 and fget(sp,3)
            spr(sp,i*8+sx,j*8+sy,1,1,fl)
        end
    end
end

function get_music()
    --dungeon
    if (my>7) return 16
    --church
    if (mx>13) return 36
    return 2
end
-->8
--paletting

function set_pal(n)
    npal()
    for i = 0,3 do
        pal(i,peek(41984+n*4+i))
    end
end
-->8
--drawing
function scroll(ox,oy)
    ox2 = ox
    oy2 = oy
    while ox != 0 or oy != 0 do
        cls()
        set_pal(p1)
        d_map(0,0,ox,oy)
        set_pal(p2)
        d_map(16,0,ox-ox2,oy-oy2)
        npal()
        d_loop()
        oxs = 0
        oys = 0
        if (ox < 0) oxs = 4
        if (ox > 0) oxs = -4
        if (oy < 0) oys = 4
        if (oy > 0) oys = -4

        ox += oxs
        oy += oys
        for e in all(earr) do
            e.x += oxs
            e.y += oys
        end
        flip()
    end
    for i=16,31 do
            for j=0,13 do
                mset(i,j,0)
            end
        end
end

function hud()
    palt(0,false)
    rectfill(0,112,128,128,0)
    npal()
    draw_life(mhp,hp,3,114)
    map(16,14,0,112,16,2)
    color(3)
    print(bombs,56,114)
    print(arrows,56,122)
    print(money,72,114)
    if (item[1] > 0) spr(82,96,112)
    if (item[i_ch+1] != 0)
    then
        spr(82+i_ch,96,120)
    end
end

function transition_out()
    music(-1)
    palt(0,false)
    for i = 0,15 do
        for j = 0,16 do
            line(-128+j*16+i,128,j*16+i,0,11)
        end
        flip()
    end
    npal()
end

function transition_in()
    palt(0,false)
    for i = 15,0,-1 do
        _draw()
        for j = 1,16 do
            for k = i,0,-1 do
                line(-128+j*16-k,128,j*16-k,0,11)
            end
        end
        flip()
    end
end

function draw_life(m,h,xx,yy)
    for i = 0,m-1 do
        spr(176,xx+(i%10)*4,yy+flr(i/10)*4,1,1)
    end
    for i = 0,h-1 do
        spr(177,xx+(i%10)*4,yy+flr(i/10)*4,1,1)
    end
end
-->8
--damage object
du_tab = {function(this)
    if (this.s_time < 1) del(earr,this)
    this.s_time -= 1
    apply_move(this)
end,function (this)
    du_tab[1](this)
    if (this.ref.state == 1 and this.typ == "sword") del(earr,this)
    des_tile(this)
end}

function des_tile(this)
    f_cor(this,4,d_funcs[1])
end

d_funcs = {function(x,y)
    mset(x,y,1)
    sfx(5)
end}
function bomb(x,y,this)
    o = dm(x,y,93,0,this,0,"enemy")
    o.dir = 0
    o.typ = "bomb"
    o.look = "asd"
    o.s_time = 120
    o.s_table = {function(this)
        this.s_time -= 1
        if (this.s_time < 1) then
            del(earr,this)
            sfx(4)
            for i = 0,2 do
                for j = 0,2 do
                    if (i!=j) add(earr,explosion(x-8+i*8,y-8+j*8))
                end
            end
            add(earr,a_obj(x,y,160))
        end
    end}
    return o
end

function explosion(x,y)
    o = a_obj(x,y,164)
    o.typ = "explos"
    o.look = "enemy"
    o.state = 1
    o.s_table = {function(this)
        a_table[1](this)
        des_tile(this)

    end}
    return o
end


function dm(x,y,sp,fl,ref,pl,look)
    o = object(x,y)
    o.sol = false
    o.typ = "damage"
    o.look = look
    o.solid = false
    o.c_table = {}
    o.s_table = du_tab
    o.sp = sp
    o.dir = ref.dir
    o.af = 3
    o.pl = pl
    o.lv = ref.lv
    o.s_time = ref.s_time
    o.ref = ref
    return o
end
--sword
function sword(x,y,sp,fl,ref,pl)
    sfx(2)
    o = dm(x,y,sp,fl,ref,pl,"enemy")
    o.typ = "sword"
    o.b_top = -1
    o.b_bot = 8
    o.b_lef = -1
    o.b_rig = 8
    o.state = 2
    o.pl = 14
    return o
end

function projectile(x,y,sp,fl,ref,pl,look)
    o = dm(x,y,sp,fl,ref,pl,look)
    o.bspd = 1.2
    o.s_time = 128
    o.state = 2
    o.hsp = mget(64+o.dir,1)-2
    o.vsp = mget(68+o.dir,1)-2
    return o
end

function e_bbox(obj)
    return {obj.x + obj.b_lef,
    obj.x + obj.b_rig,
    obj.y + obj.b_top,
    obj.y + obj.b_bot}
end

a_table = {function(this)
        this.s_time -= 1
        if (this.s_time <= 0) del(earr,this)
    end}

function a_obj(x,y,sp)
    o = object(x,y)
    o.typ = "anim"
    o.look = "nil"
    o.s_time = 10
    o.sp = sp
    o.s_table = a_table
    o.c_table = {function(this)end}
    o.draw = function(this)
        spr(this.sp+this.s_time%3,x,y)
    end
    return o
end

function box_col(this,hit)
    b1 = e_bbox(this)
    b2 = e_bbox(hit)
    return not (b1[1] > b2[2] or b1[2] < b2[1] or b1[3] > b2[4] or b1[4] < b2[3])
end

function damage(this,hit)
    if (hit.typ == "sword") hit = pl()
    if (this.x > hit.x) this.hsp = 1
    if (this.x < hit.x) this.hsp = -1
    if (this.y > hit.y) this.vsp = 1
    if (this.y < hit.y) this.vsp = -1
    this.state = 3
    this.hp -= clamp(1,6,hit.lv*2-(this.lv+1))
    sfx(this.hsf)
end
-->8
--enemies
function shield(this)
    ppl = pl()
    if ((this.dir == 0 and ppl.x > this.x) or (this.dir == 1 and ppl.y > this.y) or (this.dir == 2 and ppl.x < this.x) or (this.dir == 3 and ppl.y < this.y)) then
        this.typ = "shield"
    else
        this.typ = "enemy"
    end
end

function base_move(this)
        this.s_time -= 1
        if (this.s_time <= 0) this.state = 2
        apply_col(this)
end

es_table = {
    --1 move randomly
    function(this)
        this.typ = "enemy"
        this.hsp = -1 + peek(8256+this.dir)
        this.vsp = -1 + peek(8260+this.dir)
        base_move(this)
    end,
    --2 wait
    function(this)
        this.typ = "enemy"
        this.s_time -= 1
        if (this.s_time <= 0) this.state = 1
    end,
    --3 move randomly with projectile
    function(this)
        es_table[1](this)
        if rnd(100) < 2 then
            this.state = 2
            offx,offy = calc_off_e(this)
            add(earr,projectile(this.x+offx,this.y+offy,this.pj,0,this,2,"player"))
        end
    end,
    --4 move randomly with shield
    function(this)
        es_table[1](this)
        shield(this)
    end,
    --5 wait with shield
    function(this)
        es_table[2](this)
        shield(this)
    end,
    --6 move diagonal randomly
    function(this)
        this.typ = "enemy"
        if rnd(100) < 5 then
            this.hsp = r_rng(-1,1)
            this.vsp = r_rng(-1,1)
        end
        base_move(this)
    end,
    --7 disappear
    function(this)
        this.x = 1000
        this.y = 1000
        es_table[2](this)
        this.sp = 0
    end,
    --8 fire from water
    function(this)
        this.typ = "enemy"
        this.dir = 0
        if this.x == 1000 then
            while mget(this.x,this.y) != 7 do
                this.x = r_rng(0,15)
                this.y = r_rng(0,13)
            end
            this.x *= 8
            this.y *= 8
            this.sp = 154
        end
        if (this.s_time == 60) then
            face_fire(this)
        end
        this.s_time -= 1
        if (this.s_time <= 0) this.state = 2
    end,
    --9 move randomly invincible
    function(this)
        this.sp = rnd({158,159,174,175})
        this.a_time = 0
        this.s_time = 300
        this.lv = 0
        es_table[6](this)
        this.typ = "flame"
    end,
    --10 wait for player
    function(this)
        this.typ = "enemy"
        if (dist(this.x,this.y,pl().x,pl().y) < 25) this.state = 2
    end,
    --11 wait for player in line
    function(this)

    end,
    --12 chase player
    function(this)
        this.typ = "enemy"
        if this.x != pl().x then
            this.hsp = this.x > pl().x and -1 or 1
        else
            this.vsp = this.y > pl().y and -1 or 1
        end
        base_move(this)
    end,
    --13 mimic player
    function(this)
        this.typ = "enemy"
        this.hsp = -pl().hsp
        this.vsp = -pl().vsp
        set_d(this)
        apply_col(this)
    end,
    --14
    nil,
    --15
    nil,
    --15
    nil,
    d_st()}

function f_clr_spot(n)
    local x = -1
    local y = -1
    repeat
        x = flr(rnd(11)+2)
        y = flr(rnd(9)+2)
    until not fget(mget(x,y),0) and dist(x*8,y*8,pl().x,pl().y) > 30
    return x*8,y*8
end

function rnd_dir()
    return flr(rnd(4))
end

function spawn()
 local n = mx+my*16
    local e1 = peek(42048 + n*2)
    local e2 = peek(42049 + n*2)
    for i = 0,3 do
        x1,y1 = f_clr_spot()
        if (e1>0) enemy(x1,y1,e1)
        x1,y1 = f_clr_spot()
        if (e2>0) enemy(x1,y1,e2)
    end
end

function r_rng(b,t)
    return flr(rnd(t-b+1)) + b
end

function enemy(x,y,n)
    local ind = 10240+(n-1)*16

    local lv = 1 + mget(flr(mx/2),flr(my/2)+18)

    o = object(x,y)
    o.lv = lv
    o.hp = peek(ind+8) * lv
    o.typ = "enemy"
    o.look = "player"
    o.sp = peek(ind)
    o.af = peek(ind+3)
    o.ind = ind
    o.pj = peek(ind+9)
    o.bspd = peek(ind+11)/2
    o.solid = peek(ind+12) == 0
    o.pl = lv
    o.df = function(this)
        add(earr,a_obj(this.x,this.y,160))
        spawn_pickup(this)

    end
    o.s_table = {es_table[peek(ind+1)],es_table[peek(ind+2)],es_table[17]}
    o.c_table = {function(this)
        this.s_time = r_rng(peek(this.ind+4),peek(this.ind+5))
        this.dir = rnd_dir()
    end,
    function(this)
        this.s_time = r_rng(peek(this.ind+6),peek(this.ind+7))
    end,
    d_ch()}
    add(earr,o)
end
-->8
--saving and loading
function load_bin(slot)
    sl = slot * 64
    for i = 0,31 do
        n = peek(24064 + i + sl)
        bin = to_bin(n,8)
        for j = 1,8 do
            sv_dat[i*8+j] = sub(bin,j,j) == "1"
        end
    end
    mhp = peek(24096+ sl)
    hp = peek(24097 + sl)
    money = peek(24098 + sl)
    arrows = peek(24099 + sl)
 bombs = peek(24100 + sl)
 blood = peek(24111 + sl)

    --load items
    for i = 1,8 do
        item[i] = peek(24100+sl+i)
    end
    sel = 0
    --handle location
    mm = peek(24109+sl)
    mx = mm%16
    my = flr(mm/16)
    ll = peek(24110+sl)
    xx = ll%16
    yy = flr(ll/16)
    safe_x = xx*8
    safe_y = yy*8
    mx2, my2 = mx,my
    music(get_music())
end

function new_game(slot)
    mx, my, mx2, my2 = 7,5,7,5
    earr = {player(48,72)}
    mhp=3
    hp=3
    money, arrows, bombs, blood = 0,0,0,0
    for i = 1,8 do
        item[i] = 0
    end
    save(slot)
    intro()
end

function save(slot)
    hp = mhp
    pl().hp = hp
    sl = slot*64
    for i = 0,31 do
        bin = "0b"
        for j = 1,8 do

            bin = bin..tostr(sv_dat[j+i*8] and 1 or 0)


        end
        poke(24064 + i + sl,tonum(bin))
    end
    poke(24096 + sl,mhp)
    poke(24097 + sl,hp)
    poke(24098 + sl,money)
    poke(24099 + sl,arrows)
    poke(24100 + sl,bombs)
    poke(24111 + sl,blood)
    for i = 1,8 do
        poke(24100+sl+i,item[i])
    end
    --save location
    poke(24109+sl,mx+my*16)
    x1 = flr(pl().x/8)
    y1 = flr(pl().y/8) + 1
    poke(24110+sl,x1+y1*16)
end

function game_over()
    music(-1)
    transition_out()
    music(63)
    repeat
        _update_buttons()
        cls()
        color(7)
        print("game over",47,64,11)
        print("press 🅾️ to reload",30,72)
        flip()
    until btn(🅾️)
    run()
end
-->8
--pause menu
function pause()
    repeat
        palt(0,false)
        rectfill(8,8,120,54,0)
        npal()
        bi = i_ch
        if (btnp(➡️)) i_ch += 1
        if (btnp(⬅️)) i_ch -= 1
        if (bi != i_ch) sfx(8)
        bl = false
        br = false
        rect(15,11,25,21,15)
        for i = 0,6 do
            if (item[i+1] != 0) spr(82+i,16+i*12,12)
        end
        print("lv",106,12)
        print("hold start/esc to exit game",10,48)
        set_pal(item[8]+2)
        spr(243,106,20)
        npal()
        print("lord's blood",12,28,3)
        rect(12,36,62,44,2)
        rectfill(13,37,13+blood*16,43,11)
        i_ch = clamp(1,6,i_ch)
        rect(15+i_ch*12,11,25+i_ch*12,21,14)
        flip()
        _update_buttons()
    until btnp(6)
    poke(0x5f30,1)
end
-->8
--secrets
npc_s = "iF YOU CAN'T GET IN TRY FIRE,tOP LEFT GRAVE IS CRUMBLING,sECRETS MAKE A SOUND,bLOOD CLEARS A DARK PATH,a LIGHTER WAS LEFT IN THE   PARK,tHE ISLAND HIDES A MAZE,tHE lord HIDES SECRETS UNDER GRAVES,aRMOR MAY BE YOUR ONLY      RECOURSE AGAINST EVIL"

sec_table = {
    --pickup
    function(typ,x,y)
        add(earr,pickup(x*8,y*8,typ))
    end,
    --door
    function(typ,x,y)
        add(earr,sec(x*8,y*8,1,typ))
    end,
    --enemies
    function(typ,x,y)
        add(earr,sec(0,0,2,typ))
    end,
    --switch
    function(typ,x,y)
        s = sec(x*8,y*8,3,typ)
        s.sp = 48
        add(earr,s)
    end,
    --bomb wall
    function(typ,x,y)
    end,
    --shop
    function(typ,x,y)
    end,
    --npc
    function(typ,x,y)
        txt(8,8,split(npc_s)[my+1])
    end,
    --key door
    function(typ,x,y)
        add(earr,sec(x*8,y*8,4,typ))
    end,
    --blood lock
    function(typ,x,y)
        add(earr,sec(x*8,y*8,5,typ))
    end,
    --dungeon name
    function(typ,x,y)
        if (sv_dat[mx+my*16+1]) return
        if (mx == 1) sts = "wHAT lIES bENEATH"
        if (mx == 4) sts = "tHE uNEARTHED gRAVE"
        if (mx == 7) sts = "tHE lOST cATACOMB"
        if (mx == 13) sts = "mANOR mOSTE mACABRE"
        txt(8,8,sts)
        repeat
        _update_buttons()
        _draw()
        earr[#earr]:draw()
        flip()
        until btnp(🅾️) or btnp(❎)
        del(earr,earr[#earr])
        sv_dat[mx+my*16+1] = true
    end,
    function(typ,x,y)
    end,
    function(typ,x,y)
        boss_cut()
        add(earr,sec(0,0,2,typ))
        add(earr,boss_1())
    end,
    function(typ,x,y)
        boss_cut()
        add(earr,sec(0,0,2,typ))
        for i = 0,6 do
            add(earr,boss_2(24+i*12,16))
        end
        for i = 1,2 do
            add(earr,boss_2(24,16+i*12))
            add(earr,boss_2(96,16+i*12))
        end
    end,
    function(typ,x,y)
        boss_cut()
        add(earr,sec(0,0,2,typ))
        add(earr,boss_3(36,64))
        add(earr,boss_3(92,64))
        add(earr,boss_3(60,32))
    end,
    function(typ,x,y)
        boss_cut()
        add(earr,sec(0,0,2,typ))
        add(earr,boss_4())
    end
}

function txt(xx,yy,sts)
    o = object(0,0)
    o.a_t = 1
    o.sts = sts
    o.update = function(this)
    end
    o.draw = function(this)

        rectfill(xx-1,yy-1,xx+113,yy+25,0)
        rect(xx-2,yy-2,xx+114,yy+26,3)
        color(3)
        for i=1,this.a_t do
            print(sub(this.sts,i,i),xx+((i-1)%28)*4,yy+flr((i-1)/28)*8)
        end
        this.a_t = clamp(1,#this.sts,this.a_t+1)
    end
    add(earr,o)
end



function load_secret(loc)
    ind = 41472 + loc*2
    spx = peek(ind)%16
    spy = flr(peek(ind)/16)
    st = tostr(peek(ind+1),1)
    n1 = tonum("0x"..sub(st,5,5))
    n2 = tonum("0x"..sub(st,6,6))
        if n1 != 0 and n1 < 12 then
            if ((n1 != 1 or not sv_dat[loc+1])) sec_table[n1](n2,spx,spy)
            elseif (n1 != 0) then
             if (not sv_dat[loc+1]) then
                 sec_table[n1](n2,spx,spy)
             else
                 clr_door()
             end
        end
end

function clr_door()
    for xx = 0,15 do
        for yy = 0,13 do
            m = mget(xx,yy)
            if (m == 73) mset(xx,yy,18)
        end
    end
end

door_trig = {"explos","fire"}

sec_tb = {
    --door
    function(this)
        for t in all(earr) do
            if (t.typ == door_trig[this.sec] and box_col(this,t)) this.active = true
        end
    end,
    --enemies
    function(this)
        this.active = true

        for t in all(earr) do
            if (t.typ == "enemy" or t.typ == "shield") this.active = false
        end


    end,
    --switch
    function(this)
        for t in all(earr) do
            if ((t.typ == "sword" or t.typ == "arrow" or t.typ == "explos") and box_col(this,t)) this.active = true
        end
    end,
    --key door
    function(this)
        this.b_bot = 8
        this.b_top = -1
        this.b_lef = -1
        this.b_rig = 8

        if (not this.active) mset(this.x/8,this.y/8,72)

        if (box_col(this,pl()) and money > 0 and not this.active) then
            money -= 1
            this.active = true
            mset(this.x/8,this.y/8,18)
        end
    end,
    function(this)
        if (blood >2) this.active = true
    end


}

function sec(x,y,be,sec)
    sfx(13)
    o = object(x,y)
    o.sp = 0
    o.be = sec_tb[be]
    o.be_k = be
    o.sec = sec
    o.active = sv_dat[mx+my*16+1]
    o.s_table = {function(this)
        if (this.active and this.be_f != -1) then
            run_secret(this)
            this.be_f = -1
            sv_dat[mx+my*16+1] = true
            o.be = function(this) end
        end
        hp = 200
        this.be(this)
    end}
    return o
end

function run_secret(this)
    sfx(14)
    clr_door()
    if (this.sp == 48) this.sp = 49
    if (this.be_k == 1) mset(this.x/8,this.y/8,31)
end
-->8
--pickups
pup = {11,11,11,13,14}
function spawn_pickup(this)
        if (rnd()>0.2) return
        pc = pickup(this.x,this.y,rnd(pup))
        add(earr,pc)
end
function pickup(x,y,n)
    o = object(x,y)
    o.n = n
    o.sp = 80 + n
    o.s_table = {function(this)
        if box_col(this,pl()) then
            sfx(10)
            if this.n == 1 then
                mhp += 1
                pl().hp = mhp
                sv_dat[mx+my*16+1] = true
                item_cut(this)
            elseif this.n == 10 then
                item_cut(this)
                outro()
            elseif this.n < 11 then
                sv_loc()
                item[this.n-1] += 1
                item_cut(this)
            else
                if (this.n == 11) pl().hp += 1
                if (this.n == 13) bombs += 1
                if (this.n == 14) arrows += 2
                if (this.n == 12) then
                    money += 1
                    sv_loc()
                end
                if (this.n == 15) then
                    item_cut(this)
                    blood += 1
                    sv_loc()
                    flag_tab[2](pl())
                    save_exit = true
                    pl().y -= 2
                end
            end
            del(earr,this)
        end
        this.z = 2+sin(this.s_time)*2
        this.s_time += 0.01
    end}
    return o
end
function sv_loc()
    sv_dat[mx+my*16+1] = true
end
-->8
--bosses
function lock_boss()
    mset(7,13,73)
    mset(8,13,73)
end
function silent()
    for i = 46,49 do
        if (stat(i) != -1) return false
    end
    return true
end
function no_sf(n)
    for i = 0,3 do
        if (stat(46+i) == n) return false
    end
    return true
end
function boss(x,y)
    o = object(x,y)
    o.typ = "enemy"
    o.df = function(this)
        sp = 0
        for e in all(earr) do
            if (e.typ == "shield" or e.typ == "enemy") sp += 1
        end
        if sp<2 then
            music(-1)
            sfx(15)
            while not silent() do
                _draw()
                if (no_sf(0)) sfx(0)
                spr(164,this.x+rnd(8),this.y+rnd(8))
                flip()
            end
            add(earr,pickup(64,56,n2))
            music(get_music())
        end
    end
    return o
end

function boss_cut()
    lock_boss()
    music(-1)
    for i = 0,12 do
        pl().y -= 1
    _draw()
    flip()
    end
    safe_y = pl().y
    music(52)
end

function b_dm(this)
    flash = true
    this.state = 2
end

function b_ch_dm(this)
    this.typ = "shield"
    sfx(0)
end

function dec_st(this,st)
    this.s_time -= 1
    if (this.s_time <= 0) this.state = st
end

function boss_1()
    o = boss(56,60)
    o.b_rig = 16
    o.sp = 180
    o.hp = 10
    o.s_time = 120
    o.s_table = {
        function(this)
            this.s_time -= 1
            dec_st(this,2)
        end,
        function(this)
            dec_st(this,r_rng(4,5))
        end,
        function(this)
            b_dm(this)
        end,
        function(this)
            dec_st(this,1)
            for i=2,11 do
                mset(2+flr(this.s_time/10),i,24)
            end
            if (this.s_time%20 == 0) load_map(mx,my,0,0)
            lock_boss()
        end,
        function(this)
            dec_st(this,1)
            for i=2,11 do
                mset(13-flr(this.s_time/10),i,24)
            end
            if (this.s_time%20 == 0) load_map(mx,my,0,0)
            lock_boss()
        end
    }

    o.c_table = {
        function(this)
            this.typ = "enemy"
            this.s_time = 240
            this.x,this.y = f_clr_spot()
        end,
        function(this)
            this.s_time = 120
            this.x = 128
            this.y = 128
        end,
        function(this)
            b_ch_dm(this)
        end,
        function(this)
            this.s_time = 120
        end,
        function(this)
            this.s_time = 120
        end
    }
    o.draw = function(this)
        if this.s_time < 20 or this.s_time > 220 then
            this.sp = 178
        elseif this.s_time < 40 or this.s_time > 200 then
            this.sp = 179
        else
            this.sp = 180
        end
        spr(this.sp,this.x,this.y)
        spr(this.sp,this.x+8,this.y,1,1,true)
    end
    return o
end
function boss_2(xx,yy)
    o = boss(xx,yy)
    o.sx = xx
    o.sy = yy
    o.bspd = 0.25
    o.sp = 171
    o.hp = 10
    o.state = 2
    o.s_time = 120
    o.jsp = 0
    o.look = "player"
    o.inv = 0
    o.s_table = {
        function(this)
            this.hsp = this.x > pl().x and -1 or 1
            this.vsp = this.y > pl().y and -1 or 1
            dec_st(this,2)
            calc_jump(this)
            base_move(this)
        end,
        function(this)
            this.hsp = this.x > this.sx and -1 or 1
            this.vsp = this.y > this.sy and -1 or 1
            calc_jump(this)
            base_move(this)
            dec_st(this,1)
        end,
        function(this)
            this.inv = 120
         b_dm(this)
        end}
    o.c_table = {
        function(this)
            this.s_time = 1200
        end,
        function(this)
            this.s_time = 240
        end,
        function(this)
            b_ch_dm(this)
        end
    }
    return o
end
function calc_jump(this)
    this.a_time = 0
    this.inv -= 1
    if this.z <= 0 then
        this.z = 0
        this.jsp = 2
    end
    this.z += this.jsp
    this.jsp -= 0.25
    if this.inv <= 0 then
        this.pl = 6
        this.typ = "enemy"
    else
        this.pl = r_rng(4,5)
     this.typ = "shield"
    end
end

function boss_3(xx,yy)
    o = boss(xx,yy)
    o.hp = 10
    o.s_time = 0
    o.bspd = 1
    o.pl = 8
    o.lv = 1
    o.hsp = r_rng(-1,1)
    o.vsp = -1
    o.look = "player"
    o.s_table = {
        function(this)
            l_hsp = this.hsp
         l_vsp = this.vsp
            apply_col(this)
            for e in all(earr) do
                if (e.typ == "enemy" or e.typ == "shield") and box_col(this,e) and e != this then
                    this.hsp = 0
                    this.vsp = 0
                end
            end
            if (this.hsp != l_hsp) this.hsp = -l_hsp
            if (this.vsp != l_vsp) this.vsp = -l_vsp
        end,
        function(this)
            this.typ = "shield"
            dec_st(this,1)
            this.pl = r_rng(3,5)
            this.bspd = 2
            this.s_table[1](this)
        end
        ,
        function(this)
        end}
    o.c_table = {
        function(this)
         this.pl = 8
         this.bspd = 1
         this.typ = "enemy"
        end,
        function(this)
        end,
        function(this)
            b_dm(this)
            this.s_time = 120
            sfx(0)
        end}
    o.draw = function(this)
        this.sp = this.a_time%20 < 5 and 183 or 185
        set_pal(this.pl)
        spr(this.sp,this.x-4,this.y-4,2,2)
    end
    return o
end

function boss_4()
    o = boss(56,56)
    o.hp = 16
    o.s_time = 360
    o.lv = 3
    o.s_table = {
        function(this)
            this.x = 56
            this.y = 56
            mm = flr((this.s_time%20)/5)
            this.sp = 187+mm
            dec_st(this,2)
        end,
        function(this)
            this.x = -300
            this.y = -300
            local cnt = 0
            for e in all(earr) do
                if (e.typ == "shield" or e.typ == "enemy") cnt += 1
            end
            if (cnt == 1) this.state = 4
        end,
        function(this)
            this.state = rnd({1,4,5})
            b_dm(this)
        end,
        function(this)
            this.sp = 187
            if this.s_time%45 == 0 then
                this.x,this.y = f_clr_spot()
                poof(this.x,this.y)
                face_fire(this)
            end
            dec_st(this,rnd({1,4,5}))
        end,
        function(this)
            this.sp = 190
            if this.s_time%45 == 0 then
                this.x,this.y = f_clr_spot()
                this.y = 16
                poof(this.x,this.y)
                face_fire(this)
            end
            dec_st(this,rnd({1,4,5}))
        end
    }
    o.c_table = {
        function(this)
            this.typ = "enemy"
            this.s_time = 240
        end,
        function(this)
            for i=1,4 do
                x1,y1 = f_clr_spot()
                enemy(x1,y1,1)
                poof(x1,y1)
            end
        end,
        function(this)
            b_ch_dm(this)
        end,
        function(this)
            this.typ = "enemy"
            this.s_time = 360
        end,
        function(this)
            this.typ = "enemy"
            this.s_time = 360
        end

    }
    return o
end

function face_fire(this)
    p = projectile(this.x,this.y,116,0,this,1,"player")
    if (pl().x > this.x) p.hsp = 1
    if (pl().x < this.x) p.hsp = -1
    if (pl().y > this.y) p.vsp = 1
    if (pl().y < this.y) p.vsp = -1
    this.sp = 155
    add(earr,p)
end

function poof(xx,yy)
    for j = -3,3,6 do
        for k = -3,3,6 do
            add(earr,a_obj(xx+j,yy+k,160))
        end
    end
end
-->8
--interactable
function int(x,y)
    o = object(x*8,y*8)
    o.saved = false
    o.s_table = {function(this)
        if (not this.saved and box_col(this,pl())) then
            e = pl()
            save(aty)
            this.saved = true
            sfx(11)
        end
    end}
    o.c_table = {function(this)

    end}
    o.b_bot,o.b_rig = 9,15
    o.sp = 94
    o.draw = function(this)
    end
    return o
end
-->8
--cutscenes

function intro()
    st = "mY CONTACT IS NOWHERE TO BE FOUND. hOWEVER IT SEEMS THEY WERE CORRECT. lord raltus USED THE POWERS OF THE blood moon talisman TO ENTHRALL THE DENIZENS OF z'oULAR. tHE CITY IS CRUMBLING, IT MUST BE CLEANSED. bLESSED BE, gODDESS askelpios. gRANT ME STRENGTH THAT I MAY DEFEAT lord raltus AND SAVE THE FEW SOULS THAT REMAIN."
    cutscene()
end

function outro()
    music(36)
    st = "i HAVE SECURED THE blood moon talisman AND DEFEATED lord raltus. tHE CITY MAY NEVER RECOVER, BUT ITS EVIL SHALL SPREAD NAUGHT FURTHER. o, askelpios. GRANT ME STRENGTH THAT I MAY CONTINUE YOUR GOOD WORK. wHAT DO YOU ASK OF ME NOW? wHAT EVIL MUST I CLEANSE NEXT? fOR TODAY, I AM GRATEFUL. tODAY, I HAVE WON."
    cutscene()
    run()
end
function item_cut(this)
    this.x = pl().x
    this.y = pl().y-8
    this.z = pl().z
    pl().a_time = 0
    pl().sp = 133
    pl().hsp = 0
    pl().vsp = 0
    pl().dir = 0
    music(0)
    while not silent() do
        _draw()
        flip()
    end
    pl().sp = 128
    music(get_music())
end

function cutscene()
    loc = 0
    yy = 0
    ind = 1
    p_st = ""
    s_time = 0
    b_st = split(st," ")
    city_back()
    npal()
    color(11)
    i = 1
    repeat
        _update_buttons()
        if i <= #b_st then
            if #(p_st.." "..b_st[i]) < 32 then
                p_st = p_st.." "..b_st[i]
            else
                for j = -1,1 do
                    for k = -1,1 do
                        print(p_st,j,yy+k,8)
                    end
                end
                print(p_st,0,yy,11)
                yy += 8
                p_st = b_st[i]
            end
            i += 1
        else
            print(p_st,0,yy)
        end
        print("press ❎ to continue",26,120)
        flip()

    until (btnp(❎) or btnp(🅾️))
end
