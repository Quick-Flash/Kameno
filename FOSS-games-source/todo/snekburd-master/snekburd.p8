
-- snekburd
-- demake by werxzy

-- original "snakebird"
-- by noumenon games


-- to ensure the extra spritesheet is loaded and not corrupted
function get_checksum()
    local s1, s2 = 0x8765.4321, 0 -- non blank start
    for i = 0xc000,0xdfff,4 do
        local v = $i
        s1 += v
        s2 += s1
    end
    return s2 << 16 | s1
end

cartdata"werxzy_snekburd"

function copy_fast(tab)
    local tab2 = {}
    for k,v in next, tab do
        tab2[k] = v
    end
    return tab2
end

function copy_full(tab)
    local tab2 = {}
    for k,v in next, tab do
        tab2[k] = type(v) == "table" and copy_full(v) or v
    end
    return tab2
end

function lerp(a, b, t)
    return a + (b-a) * t
end

function towards(a, b, d)
    local c = mid(a+d, a-d, b)
    return c, c == b
end


function call_multi(func, n, ...)
    for i = 1,n do
        func(...)
    end
end

function call(f, t)
    for t2 in all(t) do
        f(unpack(t2))
    end
end

function smooth_move(x, ax, dx, acc, damp, lim)
    dx += (x - ax) * acc
    ax += dx
    dx *= damp
    if abs(x - ax) < lim
    and abs(dx) < lim then
        dx,ax = 0, x
    end
    return ax, dx
end

function split2(s, sp)
    local t = {}
    for s2 in all(split(s, sp or "\n", false)) do
        if #s2 > 1 then
            local t2 = add(t, split(s2))
            if sp then
                for i,s3 in inext, t2 do
                    if s3 == "f" or s3 == "t" then
                        t2[i] = s3 == "t"
                    end
                end
            end
        end
    end
    return t
end

function outlined_text(s, x, y, c1, c2)
    for p in all(split"\|f,\-f,\-h,\+fh,\+hh,\|i,\|h") do
        ?p..s, x, y, c1
    end
    return ?s, x, y, c2
end

-- START CART SPECIFIC DATA

cart_id = 0 -- index (+1) in CARTS_local

-- START LEVEL SELECT DATA

ls_options = split2[[
1,4, 0,0 ,A
1,3, 8,1 ,B
2,4, 5,2 ,C
2,3, 7,3 ,D
3,4, 9,4 ,E
3,3, 3,5 ,F
2,2, 6,6 ,G
4,4, 1,7 ,H
4,3, 2,8 ,I
3,2, 4,9 ,J
4,2, 10,10 ,K
1,5, 13,150 ,?,150


2,1,warp,239,1
5,3,warp,238,2
4,5,warp,237,3
0,4,warp,230,8,cloud

4,1,warp,211,4,cloud
]]

ls_detail = split2[[
0,3,1
1,2,1
0,0,1
2,5,1
3,5,1
1,0,0
1,5,-1
]]


-- END LEVEL SELECT DATA

function draw_tree(x, y, c)
    local t = t()*0.4 + x/25 + y/60
    local dx = sin(t)
    local w, h = 5 - dx*0.6, 6 + sin(t-0.1)*0.75
    local x2, y2 = x + dx + 1.5, y - 10
    circfill(x2, y, 2.5, 14)
    color"7"
    draw_line(x, y, x2, y2+h, 1)
    ovalfill(x2-w, y2-h, x2+w, y2+h, c)
end

ls_detail_func = {
function (dx, dy)
    return function()
        draw_tree(dx-5, dy-4, 14)
        draw_tree(dx+4, dy-3, 2)
        draw_tree(dx-1, dy+4, 10)
    end
end
}



-- new color palette
function set_pal()
    pal(split"7,-6,-11, 12,13,-13,4, -2,1,11,9, 8,-4,3,10, 0000", 1)
end
set_pal()
cloudable_pal = 0

-- keeps colors in editor
poke(0x5f2e, 1)

island_pal = split"7,14,10,1,4, 1,10,13"

grid_colors = split"4,10,7, 13,4,14,8, 7,13,14,7, 8,4,10,11, 13"

-- snakebird colors
COLORS = split2[[
12,8
14,10
13,9
15,11
]]

cf = split2[[
-10,122,25,4
25,120,25
60,118,25
90,120,25
120,122,25
10,132,25,13
40,134,25
75,130,25
110,132,25
]]

function theme_draw_back()
    cls(4)

    poke(0x5f54, 0xc0)

    local t = t() * 0x0.012c

    for i = 0,3 do
        sspr(87,24,41,23, (t + i*1.9)*128%178 - 41, i*10+1)
    end

    for i = 0,6 do
        sspr(87,24,41,23, (t + i)*128%178 - 41, sin(i/23)*20+100, 41, 23, i&1 == 1)
    end

    call(circfill, cf)

    poke"0x5f54"

    --shh
    local b, sum = btnp(), 0
    if (current_save_id == 0 or current_save_id == 13) and b ~= 0 then
        add(se_t, b)
        deli(se_t, #se_t-31)

        for i = 1,31 do
            local c = se_t[i]
            if se[i] & tonum(c or 0) == 0 or se_b[c] ~= 0 then
                return
            end
            sum += c
        end

        if sum == 81 then
            for i = 0x5e10, 0x5eff do -- unlock all
                poke(i, max(@i, 1))
            end
            poke(0x5ed8, 2)
            for info in all(ls_options) do
                solve_anim(info)
            end

            menuitem(1)
            menuitem(2)

            tr_start(1, function()
                option_to_main()
                anim_queue(solve_anim)
                current_save_id, particles, level_done = 13, {}
                sfx"54"
                for i = 1,120 do
                    cls"1"
                    outlined_text("All levels unlocked!", 12, 106, 4, 13)
                    flip()
                end
            end)
        end
    end
end

se, se_b, se_t = split("2222424111414422444142226666411",""), split"0,0,1,0", {}


local watered_palette = split"1,4,13, 4,13,13,13, 13,13,13,13, 13,4,13,13 ,13"
function theme_draw_front()
    if(current_save_id == 13) return
    pal(watered_palette, 0)
    poke(0x5f54, 0x60)

    for i = 0,127 do
        local up = sin(i/128 - t()/4) + sin(i/42 - t()/8) + 118.5
        local low = up+3.25
        sspr(i,low, 1,129-low, i,low)
        rectfill(i, up, i, up+2.25, 1)
    end

    pal(0)
    poke"0x5f54"
end

-- END CART SPECIFIC DATA

-- START OF CART SWAPPING CODE

-- is_bbs and bbs_carts or local_carts
CARTS, ICONS =
    stat"101" and split"#snekburd,#snekburd_2,#snekburd_3,#snekburd_4,#snekburd_5,#snekburd_6,#snekburd_7,#snekburd_c,#snekburd_editor" or split"snekburd.p8,snekburd_2.p8,snekburd_3.p8,snekburd_4.p8,snekburd_5.p8,snekburd_6.p8,snekburd_7.p8,snekburd_c.p8,snekburd_editor.p8",
     split":1c3e363e3e363600,:082a1c771c2a0800,\|f:084922001c3e005b,\|f\-f:2060d83c3c1b0604,\|f\-f:00001c6ef7ff7e00,,\|g\-g:007e3e4f267e1400,,\|f\-f:007e424212327610"

-- extra spritesheet not loaded
if($0x4310 ~= get_checksum()) then
    load(stat"101" and "#snekburd_extra" or "snekburd_extra.p8", "snek")
end

function load_cart(n, m)
    local c = CARTS[n+1]
    if c then
        if(n ~= 8) poke(0x5e02, n)
        if m then -- immediate
            load(c)
        else -- transition
            poke(0x4300, 1)
            tr_start(0, function() music"-1" load(c) end, 0.025)
        end
    end
end

-- jump to the right cart
if(cart_id != @0x5e02) load_cart(@0x5e02, true)

-- END OF CART SWAPPING CODE


-- MAIN
function mcheck(f)
    return function(b)
        return b < 4 or f()
    end
end
function option_reset(id)
    menuitem(1, "reset level", mcheck(function() level_init(id) end))
    menuitem(2, "exit level", mcheck(function()
        menuitem(1)
        menuitem(2)

        tr_start(1, function()
            option_to_main()
            particles, level_done = {}
        end)
    end))
end

function option_to_main(remove)
    menuitem(2, not remove and "exit to title" or nil, mcheck(function()
        option_to_main(true)
        tr_start(0, function() level_init(0, true) end)
    end))
end

function option_grid()
    menuitem(4, @0x5e0f == 0 and "grid : off" or "grid : " .. @0x5e0f, function()
        poke(0x5e0f, (@0x5e0f + 1) % 4)
        option_grid()
        return true
    end)
end

function music_play()
    if @0x5e0e == 0 then
        music(mode == 1 and rnd"9" or music0 or 10, 1000, 7)
    else
        music"-1"
    end
end

function option_music()
    menuitem(3, @0x5e0e == 0 and "music : on" or "music : off", function()
        poke(0x5e0e, 1 - @0x5e0e)
        music_play()
        option_music()
        return true
    end)
end

function creds()
    tr_start(0, function()
        music"-1"
        load(CARTS[8], nil, CARTS[cart_id+1])
    end, 0.025)
end
menuitem(5, "credits", mcheck(creds))

function _init()
    -- copy over map data to memory
    poke(0x5f56, 0xfe, 32, 0x81)
    -- only need to display 2 map sections at 0xfe00~
    -- keep loaded font

    poke(0x5f33, 3, 3)
    poke(0x5f36,0x2)

    option_grid()
    option_music()

    mode = tonum(@0x4300 == 1)
    poke"0x4300"
    poke"0x4301"


    level_init(0, true)

    if mode == 1 then -- level select
        option_to_main()
        tr_start(1, nil, 0.025)
    elseif mode == 0 then -- main menu
        tr_start(0)
    end
    tr_x = tr_t
end

function _update60()
    particles_update()
    anim_update()

    if mode == 0 and not tr_x then
        if btnp"4" or btnp"5" then
            tr_start(1, option_to_main)
        end

    elseif mode == 1 then
        level_select_update()

    elseif mode == 2 then
        obj_update()
        level_update()
    end
    fireworks_update()

    tr_update()

    poke(0x5f80, tonum(mode == 2 and not level_done)) -- web grid
end

function _draw()
    if mode == 0 then
        _draw_level()

        title_draw()

    elseif mode == 1 then
        level_select_draw()

        particles_draw()

    elseif mode == 2 then
        _draw_level()
    end

    tr_draw()

    -- cls(0)
    -- sspr(64,32,32,32,0,0,128,128)
end

function _draw_level()
    theme_draw_back() -- expects cls here


    level_draw()

    draw_grid()

    objs_draw()
    particles_draw()

    theme_draw_front()

    draw_grid(true)

    level_draw_win()
end

function draw_grid(g)
    if mode == 2 and grid_after == g then
        pal(grid_colors, 0)

        if @0x5e0f == 1 then -- dots grid
            for x = 0,127,8 do
                for y = 0,127,8 do
                    pset(x,y,pget(x,y))
                end
            end

        elseif @0x5e0f > 1 then -- lines grid
            if(@0x5e0f == 2) fillp"0x5a5a.f" -- dotted lines
            palt(0, false)
            poke(0x5f54, 0x60)
            for i = 0,128,8 do
                sspr(i,0,1,128, i,0)
                sspr(0,i,128,1, 0,i)
            end
            poke"0x5f54"
            palt()
            fillp()
        end

        pal(0)
    end
end

function level_draw_win()
    if level_done then

        local ld = level_done
        level_done = min(level_done + 0.01, 10)
        function passed(n)
            return ld <= n and level_done > n
        end

        if passed(0.1) and @0x5e0e == 0 then
            music(63,0,3)
        end

        if passed(2) then
            tr_start(1, function()
                anim_queue(solve_anim)
                option_to_main()
                particles, level_done = {}
            end)
        end

        if passed(0) then
            fireworks_new(64, 88, 15, true)
        end
        if passed(0.2) then
            fireworks_new(30, 107, 8, true)
        end
        if passed(0.4) then
            fireworks_new(98, 128, 2, true)
        end

        local x, w = max(level_done * 200 - 270), level_done * 300
        clip(x,0,w,128)

        if x > 21 and x < 106 then
            for i = 1,2 do
                particle_thrown_new(x, rnd(21)+48, rnd{11,15})
            end
        end

        -- "well done"
        poke(0x5f54, 0xc0)
        pal(split"7,11,15", 0)
        spr_well_done()

        -- edge fading
        fillp"0xa5a5.f"
        if x > 0 then
            clip(x-6, 0, 6, 128)
            spr_well_done()
        end
        if w < 128 then
            clip(w, 0, 6, 128)
            spr_well_done()
        end

        -- shiny!
        pal(split"11,15,1", 0)
        for i, f in inext, split"0x0, 0xa0a0.f, 0xa5a5.f, 0xf5f5.f, 0xffff.f, 0xa5a5.f, 0xf5f5.f" do
            clip(level_done * 170 - 30 - i*4, 0, 4, 128)
            fillp(f)
            spr_well_done()
        end

        poke"0x5f54"
        pal(0)
        fillp()
        clip()
    end
end

function anim_queue(func)
    add(anims, cocreate(func))
end

function anim_update()
    ::next::
    local co = anims[1]
    if co then
        local ok, err = coresume(co)
        if not ok then
            cls()
            print(err)
            stop()
        end

        if costatus(co) == "dead" then
            deli(anims,1)
            goto next -- next animation
        end
    end
end

objs, chars, portal_COLS, bl_info = {}, {}, split"11,15,2,4,5,8", split2[[
3,-1,-1
4,1,-1
5,-1,1
6,1,1
]]
function objs_draw()
    for o in all(objs) do
        o:draw()
    end
end

function food_new(x, y, sp, fruit)
    add(objs, {
        fruit = fruit,
        candy = not fruit,
        food = true,
        no_move = true,
        pos = {{x, y}},
        sp = sp,
        draw = food_draw,
    })
end

function food_draw(o)
    local p = o.pos[1]
    spr(o.sp, p[1]<<3, (p[2]<<3) + sin(t()/2+p[1]/16) + 0.5)
end


function portal_new(x, y)
    level_portal = add(objs, {
        no_move = true,
        pos = {},
        x = x, y = y,
        draw = portal_draw,
        t = 0,
        v = 0,
    }, 1)
end



function portal_draw(o)
    o.t, o.v = smooth_move(tonum(level_food_gone), o.t, o.v, 0.05, 0.9, 0.01)
    local r, x, y = lerp(2, 7, o.t), o.x*8+4, o.y*8+4
    camera(-x, -y)

    if r > 2.1 and t()%0.5 == 0 then
        particle_portal(x, y)
    end


    local rw, rh, pos = r+o.v*13, r-o.v*13, {}
    for i = 1,6 do
        local a = i/6 + t()/16
        add(pos, {sin(a)*rw+0.5, cos(a)*rh+0.5})
    end

    color"1"
    for i,c in next, portal_COLS do
        local x2, y2 = unpack(pos[i%6+1])
        local x3, y3 = unpack(pos[(i-1)%6+1])
        if r > 2.1 then
            draw_line(x3, y3, x2, y2,2)
        else
            rectfill(x2-2, y2-2, x2+2, y2+2)
        end
    end

    ovalfill(min(1.5-rw),min(1.5-rh),max(rw-1),max(rh-1),3)

    for i,c in next, split"11,15,2,4,5,8,11" do
        local x2, y2 = unpack(pos[i%6+1])
        local x3, y3 = unpack(pos[(i-1)%6+1])

        if i == 7 then
            clip(x3-1+x, y3-1+y, 3, 3)
        end
        if r > 2.1 then
            color(c)
            draw_line(x3, y3, x2, y2, 1)
        end

        rectfill(x2-1, y2-1, x2+1, y2+1, c)
    end
    clip()

    pset(0,0,3)
    camera()
end

function draw_line(x, y, x2, y2, r)
    for t = 0, 1, 1/max(max(abs(x-x2), abs(y-y2)), 1) do
        local x3, y3 = lerp(x, x2, t), lerp(y, y2, t)
        rectfill(x3-r, y3-r, x3+r, y3+r)
    end
end


function block_new(pos)
    local map, draw_pos = {}, copy_full(pos)

    for p in all(pos) do
        map[p[1] | p[2]<<8] = 1
    end

    for p in all(draw_pos) do
        local x, y = p[1], p[2]<<8
        for _, b in next, bl_info do
            local th, tv = b[2], b[3]<<8
            local t2 = map[x | y+tv]
            th += x
            p[b[1]] = map[th | y] and (t2 and (map[th | y+tv] and -1 or 12) or 4) or t2 and 8 or 0
        end

        p[1] <<= 3
        p[2] <<= 3
    end

    add(objs, {
        pos = pos,
        old_pos = copy_full(pos),
        draw_pos = draw_pos,
        draw = block_draw,
        is_block = true,
        colf = sget(2,2),
    })
end

function block_draw(o)
    if(o.no_draw) return

    for p in all(o.draw_pos) do
        for i = 0,3 do
            local x = p[i+3]
            if x >= 0 then
                local h, v = i&1, i&2
                sspr(x%8, x\8*4, 4,4,
                    p[1] + h*4, p[2] + v*2, 4,4,
                    h ~= 0,v ~= 0)
            end
        end
    end
end


input_queue = {}

function obj_update()

    if(level_done or tr_is()) return

    for i = 0,3 do
        if btnp(i) and #input_queue < 3 then
            add(input_queue, function()
                if current_char and not level_portaling_char then
                    if not current_char:move(i) then
                        sfx"53"
                    end
                end
            end)
        end
    end

    if btnp"5" then -- switch between characters
        add(input_queue, char_cycle)
    end

    if btn"4" then
        undob, undot = undob or 20, undot or 20

        if undot >= undob then
            add(input_queue, level_undo_apply, 1)
            undob, undot = max(undob-3, 4), 0
        end
        undot += 1

    else
        undot, undob = nil
    end

    if input_queue[1] and not anims[1] then
        deli(input_queue,1)()
    end
end

function char_cycle()
    if char_all_portaled() then
        current_char = nil
    else
        local c0 = current_char
        for i,v in next, chars do
            if v == current_char then
                for j = i,i+#chars-1 do
                    local c1 = chars[j%#chars + 1]
                    if not c1.portaled then
                        current_char = c1
                        break
                    end
                end
                break
            end
        end
        if c0 ~= current_char then
            sfx"52"
        end
    end
end

function char_all_portaled()
    for c in all(chars) do
        if not c.portaled then
            return
        end
    end

    return true
end


function char_new(pos, col, big)
    local draw_pos, p = copy_full(pos), pos[1]
    for p in all(draw_pos) do
        p[1] <<= 3
        p[2] <<= 3
    end

    if p[4] then
        facing = p[4]&1 == 0
    else
        facing = p[3]&1 ~= 0
    end

    add(chars, add(objs, {
        char = true,
        pos = pos,
        old_pos = copy_full(pos),
        draw_pos = draw_pos,
        facing = facing,
        old_facing = facing,
        col = col,
        draw = char_draw,
        move = char_move_basic,
        draw_limit = 0,
        big = big,
        no_grav = #pos == 1
    }))
end

--[[
 2
0+1
 3
]]
big_meta_spr = {
head = {
    [0] = split2("84,0,0,f,f|117,8,0,t,f|84,0,8,f,t|117,8,8,t,t","|"),
    split2("117,0,0,f,f|84,8,0,t,f|117,0,8,f,t|84,8,8,t,t","|"),
    split2("84,0,0,f,f|84,8,0,t,f|117,0,8,f,t|117,8,8,t,t","|"),
    split2("117,0,0,f,f|117,8,0,t,f|84,0,8,f,t|84,8,8,t,t","|"),
},
body = {
    [0] = split2("84,0,0,f,f|84,8,0,t,f|84,0,8,f,t|117,8,8,t,t","|"),
    split2("84,0,0,f,f|117,8,0,t,f|84,0,8,f,t|84,8,8,t,t","|"),
    split2("84,0,0,f,f|84,8,0,t,f|117,0,8,f,t|84,8,8,t,t","|"),
    split2("117,0,0,f,f|84,8,0,t,f|84,0,8,f,t|84,8,8,t,t","|"),
},
f1 = {
    [0] = split2("102,-8,0,t,f|102,-8,8,t,t","|"),
    split2("102,16,0,f,f|102,16,8,f,t","|"),
    split2("103,0,-8,f,t|103,8,-8,t,t","|"),
    split2("103,0,16,f,f|103,8,16,t,f","|"),
},
f2 = {
    [0] = split2("118,-8,0,t,f|118,-8,8,t,t", "|"),
    split2("118,16,0,f,f|118,16,8,f,t", "|"),
    split2("119,0,-8,f,t|119,8,-8,t,t", "|"),
    split2("119,0,16,f,f|119,8,16,t,f", "|"),
}
}

function draw_tab(tab, x, y)
    for d in all(tab) do
        spr(d[1], x+d[2], y+d[3], 1, 1, d[4], d[5])
    end
end

function char_draw(o)
    if o.portaled or o.no_draw then
        return
    end

    local c, pos, facing, big, draw_limit = COLORS[o.col], o.draw_pos, o.facing, o.big, o.draw_limit
    local len = #pos
    local flying = len == 1
    if flying then
        camera(0,sin(t()*0.5)+0.5)
        local x, y = unpack(pos[1])
        if big then
            spr(82, x+(facing and 2 or 6), y+16, 1, 1, facing)
        else
            spr(66, x, y+8, 1, 1, facing)
        end
    end

    for i = len, max(draw_limit, 1),-1 do
        if draw_limit == i then
            fillp"0xa5a5.f"
        end

        pal(1, c[(i+1&1) + 1])

        local x, y, t, f = unpack(pos[i])

        if not t then -- head
            if flying then
                f = facing and 0 or 1
            end
            if big then
                draw_tab(big_meta_spr.head[f], x, y)
            else
                local i, f2, f1 = 68, f&1 == 0
                if f&2 == 0 then
                    i, f1, f2 = 83, f2
                end
                spr(i, x, y, 1, 1, f1, f2)
            end

        elseif t~f == 1 then -- horizontal/vertical
            local w = big and 15 or 7
            rectfill(x, y, x+w, y+w, 1)

        else -- turning
            local h,v = f&1,t&1
            if t&2 == 0 then -- set t to horizontal and f to vertical
                h,v = v,h
            end
            if big then
                draw_tab(big_meta_spr.body[h<<1|v], x, y)
            else
                spr(85, x, y, 1, 1, h == 1, v == 1)
            end
        end

        -- end feathers
        local d = DIRS[f]
        local dx, dy = d[1]<<3, d[2]<<3
        if big then
            draw_tab((i == len and big_meta_spr.f2 or big_meta_spr.f1)[f], x, y)
        else
            spr((dx ~= 0 and 70 or 71) + (i == len and 16 or 0), x+dx, y+dy, 1, 1, dx < 0, dy < 0)
        end
    end


    if draw_limit <= 1 then
        fillp(draw_limit == 1 and 0xa5a5.f)

        local i,w,i2, x,y = 67,1,64, unpack(pos[1])
        if big then
            i,w,i2 = 100,2,96
        end
        spr(i, x, y-8, w, 1, facing) -- hair
        pal(0)
        spr(o==current_char and i2 or i2+w, x+(facing and w or -w), y, w, w, facing) -- face

        if flying then
            pal(1, c[2])
            local i, x2, y2 = 80, facing and -1 or 1, 1
            if big then
                i, x2, y2 = 81, facing and -5 or 13, 6
            end
            spr(i, x+x2, y+y2, 1, 1, facing, t()%1 > 0.5)

        end
    end
    pal(0) -- reset white color

    fillp()
    camera()
end


function char_move_basic(o, dir)
    local isbig, d, x, y = o.big, DIRS[dir], unpack(o.pos[1])
    local nx, ny = x + d[1], y + d[2]
    local cnx, cny, cnx2, cny2 = nx, ny, nx+1, ny+1

    if isbig then
        if dir&1 ~= 0 then
            if dir&2 == 0 then
                cnx += 1
            else
                cny += 1
            end
        else
            if dir&2 == 0 then
                cnx2 -= 1
            else
                cny2 -= 1
            end
        end
    end
    -- stay in bounds
    if(level_is_solid(cnx, cny) or cny > 15 or isbig and (level_is_solid(cnx2, cny2) or cny2 > 15)) return

    local collides = gen_collision_map()
    local c,c2,eats = collides[cnx | cny<<8], collides[cnx2 | cny2<<8]

    if isbig and c and c2 then
        if c.food and c2.food then -- can't eat 2 food at once
            return
        elseif c.food then
            c, eats = {c2}, c
        elseif c2.food then
            c, eats = {c}, c2
        else
            c = {c, c2}
        end
    else
        c = c or isbig and c2 or nil
        if c and c.food then
            eats, c = c
        else
            c = {c}
        end
    end

    local opos_len = #o.pos
    -- could simplify
    if opos_len == 1 and c and c[1] and not eats -- 1 length bird cannot push
    or eats and eats.candy and opos_len == 1 then -- check earlier to prevent weird queued push
        return
    end

    if opos_len > 1 then -- check if moving into tail, then remove positions
        local lp = o.pos[opos_len]
        local p1 = lp[1] | lp[2]<<8
        if isbig then
            local lp2 = o.pos[#o.pos - 1]
            local tail, p2 = {}, lp2[1] | lp2[2]<<8

            -- add tail section, remove overlapping second to last section
            tail[p1], tail[p1+1], tail[p1+0x100], tail[p1+0x101] = true, true, true, true
            tail[p2], tail[p2+1], tail[p2+0x100], tail[p2+0x101] = nil -- don't merge

            -- can't push into tail
            if(tail[cnx | cny<<8] or tail[cnx2 | cny2<<8]) return

            for k in next, tail do
                collides[k] = nil
            end

        else
            if(cnx == lp[1] and cny == lp[2]) return
            collides[p1] = nil
        end
    end

    -- try to push objects (happens first to avoid eating food without moving)
    if(c and not level_push(o, c, dir, collides)) return

    sfx(isbig and 62 or 48)

    if eats then
        local sp, fx, fy = eats.sp, unpack(eats.pos[1])
        local pos, draw_pos, old_pos = o.pos, o.draw_pos, o.old_pos
        local function check_g()
            o.no_grav = #pos == 1
        end

        if eats.fruit then -- eat fruit
            sfx"49"
            local p = copy_fast(add(pos, copy_fast(pos[opos_len])))
            add(old_pos, copy_fast(p))
            p[1] <<= 3
            p[2] <<= 3
            add(draw_pos, p)

            add(undo_actions, {function()
                deli(pos)
                deli(draw_pos)
                deli(old_pos)
                food_new(fx, fy, sp, true)
                check_g()
            end})

        elseif eats.candy then
            sfx"59"
            local last_pos = copy_fast(deli(pos))
            deli(draw_pos)
            deli(old_pos)

            particle_segment(last_pos, COLORS[o.col][(#pos&1) + 1])

            add(undo_actions, {function()
                add(pos, copy_fast(last_pos))
                add(old_pos, copy_fast(last_pos))
                last_pos[1] <<= 3
                last_pos[2] <<= 3
                add(draw_pos, last_pos)
                food_new(fx, fy, sp, false)
                check_g()
            end})
        end
        check_g()

        -- eating particles
        call_multi(particle_thrown_new, 4, fx*8+4, fy*8+4, sget(sp%16*8 + 4, sp\16*8 + 4)) --sget for food color

        del(objs, eats)

        level_food_check()
    end



    -- update body positions
    o.pos[1][3] = dir
    -- roll previous positions over
    for i = #o.pos,2,-1 do
        o.pos[i] = o.pos[i-1]
    end
    -- new head position
    o.pos[1] = {nx, ny, nil, dir~1}
    if dir&2 == 0 then
        o.facing = dir&1 == 1
    end
    level_portal_check()
    level_queue_position_change()

    anim_queue(level_gravity_step)
    return true
end

function all_pos(o)
    if not o.big or not o.pos then
        return ipairs(o.pos)
    end

    local i, j, found = 1, -1, {}

    return function()
        ::again::
        -- next corner
        j += 1
        if j == 4 then -- next position
            i += 1
            j = 0
        end

        -- check if end
        local p = o.pos[i]
        if(not p) return

        -- find position and if duplicate
        local x, y = p[1]+j%2, p[2]+j\2
        local k = x|y>>>16
        if(found[k]) goto again
        found[k] = true

        return i, {x, y}
    end
end
DIRS = split2[[
1,0
0,-1
0,1]]
DIRS[0] = split"-1,0"



function level_init(id, for_main_menu, editor)
    -- copy the stored level data to used map data
    local start, birdcol = id > 7 and 0x1000 or 0x2000, 0
    start += id%8*16

    for i = 0,480,32 do
        local addr = start + i*4
        memcpy(0xfe00 + i, addr, 16)
        memcpy(0xfe10 + i, addr + 0x800, 16)
    end

    if not for_main_menu and not editor then
        option_reset(id)
    end

    -- reset tables
    anims, undo_actions, objs, chars, current_save_id = {}, {}, {}, {}, id

    for x = 0,15 do
        for y = 0,15 do
            local id = mget(x, y)

            if fget(id, 2) or fget(id, 3) then -- fruit or fruit
                food_new(x, y, id, fget(id, 2))

            elseif id == 47 then -- portal
                if not for_main_menu then
                    portal_new(x, y)
                end

            elseif id >= 60 and id <= 63 then
                birdcol = id - 60

            elseif id == 12 or id == 13 then -- generate snakebird
                local prev = {x, y, nil, 0}
                local pos = {prev}

                ::next:: -- looking at each neighbor
                local p = pos[#pos]
                for i, d in next, DIRS do
                    local x, y = p[1]+d[1], p[2]+d[2]
                    if mget(x, y) == i + 28 then -- special sprite id for connecting snakebirds
                        mset(x, y)
                        prev[4], prev = i, add(pos, {x, y,  i~1}) -- yep
                        goto next -- only one neighbor allowed
                    end
                end
                if #pos > 1 then
                    prev[4] = prev[3]~1 -- last segment has the same direction
                end

                if not for_main_menu then
                    birdcol += 1
                    char_new(pos, birdcol, id==13)
                    birdcol %= #COLORS
                end


            elseif id == 15 then -- box
                local i, pos = 1, {{x, y}}
                while i <= #pos do
                    local p = pos[i]
                    for i, d in next, DIRS do
                        local x, y = p[1]+d[1], p[2]+d[2]
                        if mget(x, y) == i + 28 then -- special sprite id
                            mset(x, y)
                            add(pos, {x, y})
                        end
                    end
                    i += 1
                end

                block_new(pos)

            else
                goto noclear
            end
            mset(x,y)
            ::noclear::
        end
    end

    current_char = chars[1] -- control the first snakebird
    level_food_check()
end

function gen_collision_map()
    local collides = {}

    for _,o in next,objs do
        if not o.no_solid then
            for _,p in all_pos(o) do
                collides[p[1] | p[2]<<8] = o
            end
        end
    end

    return collides
end

function level_gravity_step()
    character_spike_check = {}
    level_portal_check()
    if not level_portaling_char then -- don't check yet
        for _,o in next,objs do
            if not o.no_move and not o.no_grav then
                while not o.no_solid and level_push(nil, {o}, 3, nil, level_is_solid_dangerless, true) do
                    level_spike_check()
                    level_portal_check()
                end
            end
        end
        level_queue_position_change(1)

        -- goes through characters in a lose state
        if next(character_spike_check) then -- if any
            local to_undo = false
            for s in next, character_spike_check do
                to_undo = to_undo or s.char
            end

            anim_queue(function()
                -- snakebird or box disappears in a puff of particles
                for s in next, character_spike_check do
                    s.no_draw = true
                    for i,p in all_pos(s) do
                        particle_segment(p, s.colf or COLORS[s.col][(i&1~1) + 1])
                    end
                    sfx"51"
                end

                -- appends undo
                deli(undo_actions)
                level_undo_record()

                -- wait a few frames
                for i = 1,30 do
                    yield()
                end
                character_spike_check = {}
            end)
            -- forces an undo action
            if to_undo then
                input_queue = {level_undo_apply}
            end
        end

    end
    level_undo_record()
end

-- currently expects that the first character is fine to move
-- first = first character being pushed
-- char = original pushing character
-- dir = direction
-- collides = collision map, if one isn't already generated
function level_push(char, firsts, dir, collides, is_solid, grav_step)
    collides = collides or gen_collision_map()
    is_solid = is_solid or level_is_solid

    local to_check, checked, dx, dy = firsts, {}, unpack(DIRS[dir])

    for _,f in next, firsts do
        checked[f] = true
    end

    while to_check[1] do
        local c = deli(to_check, 1)
        if c.no_move then
            return
        end

        local is_solid = c.char and is_solid or level_is_solid

        for _, p in all_pos(c) do
            local nx, ny = p[1] + dx, p[2] + dy

            if(is_solid(nx, ny) or ny > 15 and not grav_step) return

            local c2 = collides[nx | ny<<8]

            if c2 then
                if c2.no_move -- object being pushed is not allowed to move
                or c2 == char -- current character is being pushed against (would break collision)
                or grav_step and c2.no_grav then
                    return
                end

                if not checked[c2] then
                    checked[c2] = true
                    add(to_check, c2)
                end

            end
        end
        -- only need to check that it doesn't push into the first character
    end

    -- valid movement

    for o in next, checked do
        for _,p in next, o.pos do
            p[1] += dx
            p[2] += dy
        end
    end

    return true
end


function ib(x, y)
    return x < 0 or y < 0 -- in bounds
    or x > 15 or y > 16 -- can fall into floor
end
-- just checks level geometry, not characters or fruit
function level_is_solid(x, y)
    return ib(x, y) or fget(mget(x, y))&3 != 0 -- collide into wall or spikes
end

-- same as is_solid, but allows movement into spikes and 1 tile out of bounds
function level_is_solid_dangerless(x, y)
    return ib(x, y) or y < 16 and fget(mget(x, y), 0) -- collide into wall
end


function level_update()
    if not anims[1] and level_portaling_char then

        local lpc = level_portaling_char
        lpc.no_solid, level_portaling_char = true

        if lpc == current_char then
            char_cycle()
        end

        local len, i, speed = #lpc.pos, 2, 1

        -- queues up each step of animation
        local function queue_anim()
            lpc.draw_limit = i

            if i <= len then -- if there's more segments to update
                -- update position of segments
                for j = len,i,-1 do
                    local p1, p2 = lpc.pos[j], lpc.pos[j-1]
                    for i = 1,4 do
                        p1[i] = p2[i]
                    end
                end

                -- replace the expected nil entry
                local p = lpc.pos[i]
                p[3] = p[4]~1

                -- update positions, with acceleration
                level_queue_position_change(3, speed)
                speed += 0.4

                i += 1
                anim_queue(queue_anim)

            else -- anim done, prepare next part
                lpc.portaled = true

                deli(undo_actions) -- remove last false
                level_gravity_step()
                if #lpc.pos > 1 then
                    level_portal.v = lpc.big and -0.2 or -0.125
                end
                check_level_done()
            end
        end
        anim_queue(function() sfx"54" end)
        anim_queue(queue_anim)

        call_multi(particle_portal, 10, level_portal.x*8+4, level_portal.y*8+4)
        level_portal.v = lpc.big and 0.45 or 0.25

    end
end


-- updates the drawing position of characters
function level_queue_position_change(ty, speed)

    -- {table to alter, table target << 3, index, ...}
    local speed, moving, setting, collides = speed or 1, {}, {}, ty == 1 and gen_collision_map()
    -- moving interpolates a specific value in a table
    -- setting sets a specific value in a table

    for _,o in next, objs do
        if o.draw_pos then
            for i,p in inext, o.pos do
                local p2 = o.draw_pos[i]

                -- positions
                if p[1]<<3 ~= p2[1]\1 then
                    add(moving, {p2, p[1]<<3 | 0.5, 1})
                end

                if p[2]<<3 ~= p2[2]\1 then
                    local m = add(moving, {p2, p[2]<<3 | 0.5, 2})
                    if ty == 1 then -- assume gravity movement happening

                        for delt in all(o.big and {split"0,2,4",split"1,2,6"} or {split"0,1,6"}) do
                            local x, y, d = p[1]+delt[1], p[2]+delt[2], delt[3]
                            local o2 = collides[x | y<<8]
                            if o2 and o ~= o2 or level_is_solid_dangerless(x, y) then
                                -- lands on something other than itslef
                                m[d] = x<<3
                                m[d+1] = y<<3
                            end
                        end
                    end
                end

                if o.char then -- facings
                    for i = 3,4 do
                        add(setting, {p2, p[i], i})
                    end
                end
            end
        end
    end

    anim_queue(function()
        for _,s in next, setting do
            s[1][s[3]] = s[2]
        end
    end)

    if ty == 1 then -- quadradic (gravity)

        anim_queue(function()
            local amount = 0
            while moving[1] do
                for m in all(moving) do
                    local p, i, done = m[1], m[3]

                    p[i], done = towards(p[i], m[2], amount)
                    if done then
                        for i = 4,6,2 do
                            if m[i] then -- landing on surface
                                particle_cloud_new(m[i]+2, m[i+1], 1.5)
                                particle_cloud_new(m[i]+6, m[i+1], 1.5)
                                sfx"50"
                            end
                        end

                        del(moving, m)
                    end
                end
                amount += 0.32
                yield()
            end
        end)

    elseif ty == 2 then -- instant
        anim_queue(function()
            for m in all(moving) do
                m[1][m[3]] = m[2]
            end
        end)

    else -- linear
        anim_queue(function()
            while moving[1] do
                local s = ty == 3 and speed or min(#input_queue/2+1, 2) * speed
                for m in all(moving) do
                    local p, i, done = m[1], m[3]

                    p[i], done = towards(p[i], m[2], s)
                    if done then
                        del(moving, m)
                    end
                end
                yield()
            end
        end)
    end

end

function level_undo_apply()
    anims, input_queue = {}, {}

    deli(undo_actions)

    if(next(undo_actions)) sfx"47"

    ::again::
    local step = deli(undo_actions)

    if step then
        for u in all(step) do
            if type(u) == "function" then
                u()
            else
                local a,b,c,d = unpack(u)
                a.pos[b][d], a.old_pos[b][d] = c, c
            end
        end
        goto again
    end

    add(undo_actions, false)

    -- instant position change
    level_queue_position_change(2)

    level_food_check()
    anim_update()
end

function level_undo_record()
    if stat"0" > 1800 then -- prevents reaching memory limit
        -- deletes until a false is reached
        ::next::
        deli(undo_actions, 1)
        if undo_actions[1] then
            goto next
        end
        deli(undo_actions, 1) -- delete the false
    end

    local undo, prev_char = add(undo_actions, {}), current_char

    for _,o in next, objs do
        if o.old_pos then
            for i,p in inext, o.pos do

                local p2 = o.old_pos[i]

                for j = 1,4 do
                    if p2[j] ~= p[j] then
                        add(undo, {o, i, p2[j], j})
                        p2[j] = p[j]
                    end
                end

            end
        end


        local old_facing, old_portaled, old_no_draw = o.old_facing, o.old_portaled, o.old_no_draw

        if o.facing ~= old_facing then
            add(undo, function()
                o.old_facing, o.facing = old_facing, old_facing
            end)
        end

        if o.portaled ~= old_portaled then
            add(undo, function()
                o.old_portaled, o.portaled, o.no_solid, o.no_move, o.draw_limit = old_portaled, old_portaled, old_portaled, old_portaled, old_portaled and 999 or 0
            end)
        end

        if o.no_draw ~= old_no_draw then
            add(undo, function()
                o.no_draw, o.old_no_draw, o.no_move, o.no_solid = old_no_draw, old_no_draw, old_no_draw, old_no_draw
            end)
        end

        o.old_facing, o.old_portaled, o.old_no_draw = o.facing, o.portaled, o.no_draw
    end

    if #undo == 0 then
        deli(undo_actions)
    else
        add(undo, function()
            current_char = prev_char
        end)
    end

    if undo_actions[#undo_actions] then
        add(undo_actions, false)
    end
end

function level_food_check()
    level_food_gone = true
    for o in all(objs) do
        if(o.food) level_food_gone = false
    end
end

function level_portal_check()
    if level_food_gone then
        for o in all(chars) do
            if not character_spike_check[o] then -- used to prevent spiked birds from portalling
                for _,p in all_pos({pos = {o.pos[1]}, big = o.big}) do -- CHECK ALL POS OF BIG

                    if not o.portaled
                    and not level_portaling_char
                    and level_portal
                    and level_portal.x == p[1]
                    and level_portal.y == p[2] then
                        o.draw_limit, o.no_move, level_portaling_char = 1, true, o
                        add(undo_actions, {function()
                            o.draw_limit, o.no_move, level_portaling_char = 0
                        end})
                        break
                    end
                end
            end
        end
    end
end

character_spike_check = {} -- prevent duplicates
function level_spike_check()
    for _, o in next, objs do
        if not o.no_solid then
            local bl = not o.is_block
            for _,p in all_pos(o) do
                local x, y = p[1], p[2]
                if y > 15 -- off screen
                or bl and not level_is_solid_dangerless(x, y) and level_is_solid(x, y) then
                    o.no_move, o.no_solid, character_spike_check[o] = true, true, true
                    break
                end
            end
        end
    end
end

lmdraw = split2[[
16,0,0,0,16,16
0,0,0,0,16,16
]]

function level_draw()
    set_pal()
    call(map,lmdraw)
end

function spr_well_done()
    sspr(0,24,87,21, 21,48)
end


function check_level_done()
    if char_all_portaled() then
        level_done = 0
        menuitem(1) -- remove reset option
        menuitem(2) -- remove exit option
    end
end

fireworks = {}
function fireworks_new(x, y, c, do_sfx, l)
    local c, v, a, b, t, r, sf
        = c or rnd(portal_COLS), l and 3 or 2, rnd(), 1/(rnd"3"\1+5), 0, 0
    if(do_sfx) sfx"56"
    add(fireworks, function()
        t += 1

        if t < (l and 5 or 50) do
            y -= 1.5
            if t % 2 == 0 then
                particle_thrown_new(x, y, c)
            end

        else
            if not sf and do_sfx then
                sf = true
                sfx"57"
            end

            r += v
            v *= l and 0.85 or 0.97
            if rnd() > 0.5 then
                for i = a,0.999+a,b do
                    particle_thrown_new(x+cos(i)*r, y+sin(i)*r*0.7, c)
                end
            end
            y += l and 0.01 or 0.5
        end

        return t > (l and 15 or 90)
    end)
end

function fireworks_update()
    for f in all(fireworks) do
        if(f()) del(fireworks, f)
    end
end




-- {x, y, dx, dy, ay, drag, rad, col, t, life}
particles = {}


function particle_cloud_new(x, y, r, col)
    local mult = r / 3
    local a, v = rnd(), (rnd"0.4"+0.1) * mult
    local l = (rnd"30" + 50 + v*20) * mult
    add(particles, {
        x, y,
        sin(a)*v, cos(a)*v-0.3 * mult,
        -0.005,
        0.95,
        r, col or 1,
        l, l
    })
end

function particle_segment(p, c)
    call_multi(particle_cloud_new, 6, p[1]*8+4, p[2]*8+4, 3, c)
end

function particle_thrown_new(x, y, col)
    local a, v = rnd(), rnd"0.4"+0.1
    local l = rnd"20" + 20 + v*20
    add(particles, {
        x, y,
        sin(a)*v, (cos(a) - 0.25)*v,
        0.02,
        0.99,
        2, col or 1,
        l, l
    })
end

function particle_portal(x, y)
    local a, v = rnd(), rnd"0.2"+0.2
    local s, c, l = sin(a), cos(a), rnd"30" + 50 + v*20
    add(particles, {
        x + s*4, y + c*4,
        s*v, c*v,
        0,
        0.95,
        2, rnd(portal_COLS),
        l, l
    })
end

function particles_update()
    for p in all(particles) do
        p[9] -= 1

        if p[9] <= 0 then
            del(particles, p)

        else
            p[4] += p[5] -- accelerate
            p[3] *= p[6] -- drag
            p[4] *= p[6]
            p[1] += p[3] -- move
            p[2] += p[4]
        end
    end
end

function particles_draw()
    for p in all(particles) do
        circfill(p[1], p[2], p[9]/p[10]*p[7], p[8])
    end
end


function title_draw()
    ?"\^!5f54\192"
    pal(1,3)

    for i, c in next, split"11,15,2,4, 5,8,11,15" do
        pal(2, c)
        spr(i*2-2, i*14 - 7, 20.5 + sin(i/10.333 - t()/2)*3, 2, 3)
    end

    pal(0)

    local x = 5
    for c in all"A Snakebird Demake?" do
        x = outlined_text(c, x, sin(x/60.3 - t()/3) + 50.5, 13, 1)
    end

    ?"\fd\^o4ff\015v1.2\^!5f54\0",112,122
end

function tr_is()
    return tr_x and (tr_x > 0.3 or tr_t > 0)
end

function tr_start(mode, on_mid, sp)
    music(-1, 500) -- fade out current music

    tr_mode, tr_on_mid, tr_x, tr_t, tr_speed
        = mode, on_mid, tr_x or -0.1, 1.0, sp or 0.019
end

function tr_update()
    if tr_x then
        tr_x = towards(tr_x, tr_t, tr_speed)
        if tr_t > 0 then
            if tr_x >= tr_t then
                tr_t, mode = -0.1, tr_mode

                music_play() -- fade in new music based on mode

                if tr_on_mid then
                    tr_on_mid()
                end
            end

        elseif tr_x <= tr_t then
            tr_x = nil
        end
    end
end

local tr_clouds = {}
for i = 1,35 do
    add(tr_clouds, {rnd"0.1" + i/35, rnd"7"+2})
end

function tr_draw()
    if tr_x then
        if tr_x >= 1 then
            cls"1"
        else
            camera(-64, -64)

            local r = mid(1-tr_x, 1)
            r *= r*(288-192*r)
            circfill(0, 0, r, 0x1801)

            for c in all(tr_clouds) do
                local a = c[1] + t()/3
                circfill(cos(a)*r, sin(a)*r, c[2] + tr_x * 5)
            end

            camera()
        end
    end
end



-- LEVEL SELECT THEME

-- adds level options to the map
-- index is the position in the map data, max 16 levels per map
-- ls_options = {{x, y, map location, save location}, ...}

-- extra visual detail to the level select screen
-- ls_detail = {{x, y, type}, ...}
-- 0 = empty
-- 1 = trees

do -- map generation

    ls_map, ls_map_de, ls_draws, ls_draws_detail = {}, {}, {}, {}

    for i, o in ipairs(ls_options) do
        ls_map[o[1]|o[2]<<8] = o
    end
    for o in all(ls_detail) do
        ls_map_de[o[1]|o[2]<<8] = o[3]
    end

    --[[
    1|2
    -+-
    4|8

    negative numbers flip the sprite
    ]]

    local island_draws, ls_mid, cloud_layers = split"-5,5,6, -1,7,-8,-3, 1,8,-7,3, 2,4,-4,9", 1, {{},{},{},{}}

    local function check(x, y)
        local p = x|y<<8
        local m = ls_map[p]
        return ls_map_de[p] ~= -1 and (m and (m[3] ~= "warp" or m[6] and m[6] ~= "cloud") or ls_map_de[p]) and 1 or 0
    end


    add(ls_draws, function()
        pal(island_pal,0)
        palt(0x8fff)
    end)


    for y = -1,7 do
        for x = -1,7 do
            local s = island_draws[check(x, y) + check(x+1,y)*2 + check(x,y+1)*4 + check(x+1,y+1)*8]
            if s then
                local flip, s = s < 0, abs(s)-1
                local sx, sy, dx, dy = s%6*20, s\6*20+64, x*20 + 14, y*20 + 14

                add(ls_draws, function() -- waves, but kinda weird method?
                    sspr(sx,sy, 20,20, dx,dy+cos(t()/4+dx/110)+0.5, 20,20, flip, false)
                end, 1)
                ls_mid += 1
                add(ls_draws, function()
                    sspr(sx,sy, 20,20, dx,dy, 20,20, flip, false)
                end)

                local f = ls_detail_func[ls_map_de[x|y<<8] or 0]
                if f then
                    add(ls_draws_detail, f(dx, dy))
                end

            end
            local m = ls_map[x|y<<8]

            if m and m[3]== "warp" then
                local st = m[6]
                if st then
                    local dx, dy, ch, iscloud = x * 20 + 7, y * 20 + 5, st, st == "cloud"
                    local shadow_c = iscloud and 5 or island_pal[2]

                    if iscloud then
                        ch = "⬆️"
                    end

                    local function text()
                        local dx, dy, s = dx + 3, dy - 0.5, sin(t()/2+x/4)
                        pal(0)
                        if level_st(m) > 0 then
                            outlined_text(ch, dx+1, dy+4, shadow_c, shadow_c)
                            outlined_text(ch, dx, dy+s, 9, 1)
                        end
                    end

                    if iscloud then
                        local function ls_cloud(i, ddx, ddy, r, c)
                            add(cloud_layers[i], function()
                                local old = pal(0, c or cloudable_pal)
                                for i = 0,8 do
                                    circfill(i%3*7 + dx + ddx, i\3*7 + dy + ddy, r + sin(t()/10 + sin(sin(dx/100)*(dy + i*5) + sin(dy/100)*dx)) + 0.25, 0)
                                end
                                pal(0, old)
                            end)
                        end

                        call(ls_cloud, split2[[
1, 1, 6, 5, 13
2, 0, 2, 5
3, 0, 0, 4, 1
]])
                        add(cloud_layers[4], text)

                    else
                        add(ls_draws_detail, text)
                    end

                else
                    add(ls_draws_detail, function()
                        local dx, dy = x * 20, y * 20
                        local tt = t()*0.4 + dx/207+dy/157
                        if level_st(m) > 0 then
                            local sl = sin(tt) * 0.26
                            for i = 0,15 do
                                local yd = sl * (i-8) + 0.5
                                sspr(i, 104, 1, 16 - max(yd+1), dx+6+i, dy+2 + yd)
                            end
                            dy += 17
                            dx += 10
                            sl = sin(tt*0.5) * 1.5
                            rectfill(dx+sl-1, dy-1, dx+10-sl, dy+1, 4)
                            rectfill(dx+sl, dy, dx+9-sl, dy, 1)
                        else
                            spr(212, dx+5.5 + sin(tt*0.5+dy/128), dy+4, 2, 2)
                        end

                    end)
                end
            end

        end
    end

     -- weird, but works
    add(ls_draws, function() -- wave colors
        pal(island_pal, 0)
        pal(1, 4)
        palt(0x90ff)
    end, 1)

    for i, l in ipairs(cloud_layers) do
        for l2 in all(l) do
            add(ls_draws, l2, i==1 and ls_mid or nil)
        end
    end


end -- end of sprite gen

function level_select_draw()
    cls(4)
    pal(cloudable_pal, 6, 1)

    --extra little waves
    for i = 1,40 do
        local x, y = i^3*1.102 % 128, i*128/40
        local w = sin(t()/8+x)*3
        if w > 0 then
            rectfill(x-w, y, x+w, y, 1)
        end
    end

    -- draw islands
    poke(0x5f54, 0xc0)
    for d in all(ls_draws) do
        d()
    end
    palt()

    -- draw levels

    -- shadows
    for i = 1,4 do
        pal(i, island_pal[2])
    end
    for o in all(ls_options) do
        if o[3] ~= "warp" and not o[6] then -- level
            local solved = level_st(o)
            if solved > 0 then
                sspr(solved == 2 and 60 or 76,84, 16,16, o[1]*20+7,o[2]*20+6)
            end
        end
    end

    pal(0)
    for d in all(ls_draws_detail) do
        d()
    end

    -- levels
    pal(split"15,11,4,13,1", 0)
    for o in all(ls_options) do
        if o[3] ~= "warp" then -- level
            local solved = level_st(o)
            if solved > 0 then
                local x, y = o[1]*20+6, o[2]*20 + 2.5 + sin(t()/2+o[1]/4+o[2]/16)
                sspr(solved == 2 and 60 or 76,84, 16,16, x, y)
                outlined_text(o[5], x + 8 - #tostr(o[5]) * 3, y, solved == 2 and 8 or 4, 5)
            end
        end
    end

    -- reset palette and spritesheet
    pal(0)
    poke"0x5f54"

    -- draw selector
    ls_x, ls_xv = smooth_move(ls_xt+0.5/20, ls_x, ls_xv, 0.06, 0.81, 0.001)
    ls_y, ls_yv = smooth_move(ls_yt+0.5/20, ls_y, ls_yv, 0.06, 0.81, 0.001)

    local x,y = ls_x * -20, ls_y * -20
    camera(x,y)
    call(spr, split2[[
79,1,-3
79,17,-3,1,1,1
78,1,13
78,17,13,1,1,1]])

    camera(x + ls_xv*150 - tonum(ls_xt < 3) * 20, y + ls_yv*150 - tonum(ls_yt < 3) * 20)

    local info = ls_map[ls_xt|ls_yt<<8]
    if info and info[3] == "warp" then
        for i = t()%1,7 do
            i /= 7
            local x,y = sin(i)*6,cos(i)*6
            circfill(x,y,3,5)
            circfill(x,y,2,1)
        end
        circfill(0,0,5,1)
        ?ICONS[info[5]+1], -3, -4, 9
    end

    camera()
end




-- level select updating

function level_st(m)
    return peek(0x5e10 + m[4])
end

function haskey(tab, key, val)
    for k,v in pairs(tab) do
        if(v[key] == val) return v, k
    end
end

ls_x, ls_y, _, ls_save_force = unpack(haskey(ls_options, 4, @0x5e01) or ls_options[1]) -- unpacks the x and y position of first level or starting level
ls_xt, ls_yt, ls_xv, ls_yv = ls_x, ls_y, 0, 0

ls_save_force += 0x5e10
poke(ls_save_force, max(1, @ls_save_force)) -- forces level to be unlocked


function level_select_update()
    if(tr_is() or anims[1]) return -- transitioning

    for i,d in pairs(DIRS) do
        if btnp(i) then
            local nx, ny = ls_xt + d[1], ls_yt + d[2]
            local info = ls_map[nx|ny<<8]
            if info and level_st(info) > 0 then
                sfx"60"
                ls_xt, ls_yt = nx, ny
            end
        end
    end

    if btnp"4" or btnp"5" then
        local info = ls_map[ls_xt|ls_yt<<8]
        if info then
            poke(0x5e01, info[4]) -- last selected option (save id)

            if info[3] == "warp" then
                if info[7] == "locked" and level_st(info) ~= 2 then
                    return -- check for special level
                end

                if info[6] == "end" then
                    poke(0x4301, 0xbe)
                    creds()
                else
                    load_cart(info[5])
                end

            else
                tr_start(2, function()
                    level_init(info[3])
                end)
            end

            sfx"61"
            ls_fireworks(ls_xt, ls_yt, 15)
        end
    end
end

-- if pos is given, play no animations
function solve_anim(pos)
    while(tr_x and not pos) yield()
    local tested, info, first = {}, pos or haskey(ls_options, 3, current_save_id), 1

    local function solve_loop(x, y, m, d, lock)
        local info = ls_map[x|y<<8]
        if info and not tested[info] then
            local info6, iswarp = info[6], info[3] == "warp"
            if iswarp and not lock or not info6 or not d or info6 == d then
                tested[info] = true -- prevent loops

                if level_st(info) < m then -- update
                    if not pos then -- play animation
                        for i = 1,first do
                            yield()
                        end
                        first = 35
                        ls_fireworks(x,y, m == 2 and (sl_col or 15) or 13, true)
                    end
                    poke(0x5e10 + info[4], m)
                end

                if not info6 and m == 2 or iswarp and m > 0 then -- propagate on newly solved or unlocked warps
                    for _,d in pairs(DIRS) do
                        solve_loop(x + d[1], y + d[2], 1, info[4], info[7])
                    end
                end
            end
        end
    end

    solve_loop(info[1], info[2], pos and level_st(info) or 2)

    if(solve_extra) anim_queue(solve_extra)
end

function ls_fireworks(x, y, c, s)
    fireworks_new(x*20+14-(camx or 0), y*20+14, c, s, 1)
end

for info in all(ls_options) do
    solve_anim(info)
end
