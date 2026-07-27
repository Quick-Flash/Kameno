function boss_health_bar(boss,name,title)
    local hpbar = new_gameobject(0,0,-1)
    function hpbar:draw()
        rectfill(24,16,104,36,0)
        rectfill(26,18,26+76*(boss.hp/boss.max_hp),22,8)
        print(name,64-#name/2*4,24,7)
        print(title,64-#title/2*4,30,7)
    end
    function hpbar:show()
        -- no op
    end
    return hpbar
end

function boss_dash(boss,tgt_x,tgt_y)
    trail_from_to(boss,boss.x,boss.y,tgt_x,tgt_y,5,5)
    boss.x,boss.y=tgt_x,tgt_y
end


function region_warning(x,y,r_max,lt)
    local warning = new_gameobject(x,y,-1)
    warning.r,warning.lt = 0,lt
    function warning:update()
        if warning.r < r_max then
            warning.r = warning.r + 2
        end
        warning.lt = warning.lt - 1
        if warning.lt < 0 then
            warning.active = false
        end
    end
    function warning.draw()
        circ(warning.x,warning.y,warning.r,8)
    end
    function warning:warn(x,y)
        sfx(3)
        deal(warning,
            {"x","y","r","lt","active"},
            {x  , y , 0 , lt , true})
    end
    warning.active = false
    return warning
end

function circle_hitbox(x,y,r,lt,damage)
    local hitbox = new_gameobject(x,y,-1)
    hitbox.damage = damage
    add_circle_collider(hitbox,r,4,{})
    function hitbox:update()
        hitbox.lt = hitbox.lt - 1
        if hitbox.lt < 0 then
            hitbox.active = false
        end
    end
    function hitbox:turn_on(x,y)
        deal(hitbox,
            {"lt","x","y","active"},
            {lt, x, y, true})
    end
    hitbox.active = false
    return hitbox
end

function standard_particle_burst(x,y,c)
    particle_burst(x,y,30,5,9,0.85,4,0.9,c or 7,20)
    sfx(5)
end

function standard_particle_charge(x,y)
    particle_charge(x, y, 10, 16, 2, 2, 0.8, 8, 10)
end

function standard_shockwave(x,y,speed,damage)
    create_projectile(x,y,speed,0,59,3,30,damage)
    create_projectile(x,y,-speed,0,59,3,30,damage)
end

function create_circle_explosion(x,y,r,lt,damage)
    local explosion = new_gameobject(x,y,-1)
    explosion.lt = lt
    function explosion:update()
        explosion.lt = explosion.lt - 1
        if explosion.lt < 0 then
            explosion.active = false
        end
    end
    function explosion.draw()
        circfill(x,y,r,7)
    end
    standard_particle_burst(x,y)
    shake_camera(0.3)
    local hitbox = circle_hitbox(x,y,r,5,damage)
    hitbox:turn_on(x,y)
end


function state_selector(boss)
    boss.state = boss.state + 1
    if boss.state > #boss.states then
        boss.state = 1
    end
    start_coroutine(boss.states[boss.state],"bossattack"..boss.state)
end

function stop_all_states(boss)
    for k = 1,#boss.states do
        coroutines["bossattack"..k]=nil
    end
    coroutines["go"]=nil
end

function go(boss)
    start_coroutine(
        function()
            yield(60)
            state_selector(boss)
        end
    ,"go")
end

function boss_conquered()
    standard_flash()
    shake_camera(0.5)
    sfx(8)
    yield(30)
    standard_flash()
    yield(30)
    shake_camera(1)
    standard_flash()
    local fx_obj = new_gameobject(0,0,-1)
    function fx_obj:draw()
        rectfill(0,38,128,52,0)
        print("boss conquered",36,40,7)
    end
    yield(45)
    increase_attack_damage()
    yield(45)
    play_track(0)
    fx_obj.active = false
    plr_stats.boss_fight = false
end

function show_doublejump_tutorial()
    local tut = new_gameobject(0,0,-1)
    function tut:draw()
        print("double jump obtained\npress jump twice",22,64,7)
    end
end

function boss_common_death(boss)
    boss.hp_bar.active = false
    start_coroutine(boss_conquered,"boss_conquered")
    stop_all_states(boss)
end

function bull_boss(x,y)
    if plr_stats.beat_boss_1 then
        show_doublejump_tutorial()
        return
    end
    play_track(8)
    standard_flash()
    plr_stats.boss_fight = true
    local boss = create_basic_enemy(x, y-4, 350, 40, 7, 0, 2)
    add_animator(boss)
    add_animation(boss, 1, "28,29", 5) -- idle
    add_animation(boss, 2, "45,46,47",2) -- run
    add_animation(boss, 3, "30", 10) -- prep jump
    add_animation(boss, 4, "31,31,43,44,44,44",3,1) -- land
    add_animation(boss, 5, "28", 5) -- prep run 1
    add_animation(boss, 6, "29", 5) -- prep run 2

    deal(boss,
        {"hp_bar","side","start_pos","warning","region_warning","slam_hitbox","stampede_speed"},
        {boss_health_bar(boss,"irya","ox of the peak"),-1,{x=x,y=y-4},generic_warning(0,0),region_warning(0,0,13,20),circle_hitbox(0,0,11,5,8),3})

    -- boss.hp_bar = boss_health_bar(boss,"irya","ox of the peak")
    -- boss.side = -1
    -- boss.start_pos = {x=x,y=y-4}
    -- boss.warning = generic_warning(0,0)
    -- boss.region_warning = region_warning(0,0,13,20)
    -- boss.slam_hitbox = circle_hitbox(0,0,11,5,8)
    -- boss.stampede_speed = 3
    boss.custom_die =
        function()
            boss_common_death(boss)
            plr_stats.beat_boss_1 = true
            start_coroutine(function()
                yield(150)
                show_doublejump_tutorial()
            end,"tutorial_thing")
            spawn_checkpoint(boss.start_pos.x-8,boss.start_pos.y+4)
            cache_map_obj(71,62,116)
        end

    -- attack routines
    boss.stampede =
        function()
            -- dash to one side of the map
            boss.hitbox.active = false
            local tgt_x,tgt_y = boss.start_pos.x + 52 * boss.side, boss.start_pos.y
            boss_dash(boss,tgt_x,tgt_y)
            boss.flip = boss.side > 0
            yield(15)
            double_warn(boss, 20, {5,6})
            boss.hitbox.active = true
            boss.rigidbody.vx = boss.stampede_speed*boss.side*(-1)
            change_animation(boss,2)
            yield(34)
            change_animation(boss, 1)
            shake_camera(0.5)
            standard_particle_burst(boss.x,boss.y)
            boss.rigidbody.vx = 0
            boss.side = -boss.side
            yield(45)
            state_selector(boss)
        end
    
    boss.jump_slam =
        function()
            local phase2 = boss.hp < boss.max_hp / 2
            local side = boss.x > plr.x and -1 or 1
            local tgt_x,tgt_y = boss.x + 10 * side,boss.start_pos.y-25
            boss.flip = side < 0 
            change_animation(boss,3)
            boss_dash(boss,tgt_x,tgt_y)
            yield(5)
            boss.warning:warn(boss.x, boss.y)
            if phase2 then
                standard_particle_charge(boss.x,boss.y)
            end
            yield(15)
            if phase2 then
                standard_particle_charge(boss.x,boss.y)
            end
            boss.y=boss.y-4
            boss.warning:warn(boss.x, boss.y)
            tgt_x,tgt_y=plr.x,boss.start_pos.y
            boss.region_warning:warn(tgt_x,tgt_y)
            yield(20)
            boss_dash(boss,tgt_x,tgt_y)
            shake_camera(0.5)
            standard_particle_burst(boss.x,boss.y)
            boss.slam_hitbox:turn_on(boss.x,boss.y)
            change_animation(boss,4)
            if phase2 then
                -- in phase 2, create shockwaves
                standard_shockwave(boss.x,boss.y+6,3.5,4)
            end
            yield(45)
            state_selector(boss)
        end
    boss.state = 0 -- initial state
    boss.states = {
        boss.stampede,
        boss.stampede,
        boss.jump_slam,
        boss.jump_slam
    }
    go(boss)
    return boss
end

function wizard_boss(x,y)
    if plr_stats.beat_boss_2 then
        return
    end
    play_track(8)
    standard_flash()
    plr_stats.boss_fight = true
    local boss = create_basic_enemy(x,y,500,65,nil,0,2)
    add_animator(boss)
    add_animation(boss, 1, "103,104,105,104,106,107,108,107",2)

    boss.hp_bar = boss_health_bar(boss,"godun","exiled magus")
    boss.side = 1
    boss.start_pos = {x=x,y=y}
    boss.warning = generic_warning(0,0)
    boss.region_warning = region_warning(0,0,16,60)
    boss.radius = 1
    boss.custom_die =
        function()
            boss_common_death(boss)
            plr_stats.beat_boss_2 = true
            spawn_checkpoint(boss.start_pos.x,boss.start_pos.y+16)
            cache_map_obj(39,26,116)
            for k = 1,4 do
                boss.projectiles[k].active = false
            end
        end

    boss.projectile_rotate = 
        function()
            local tgt_x,tgt_y = boss.start_pos.x,boss.start_pos.y+8
            boss_dash(boss,tgt_x,tgt_y)
            yield(30)
            double_warn(boss, 15)
            boss.projectiles = {}
            for k = 1,4 do
                local radial_proj = create_projectile(boss.x, boss.y, 0, 0, 109, 3, 500, 7)
                function radial_proj:update()
                    orbit_anchor(radial_proj,boss,boss.radius,k/4,0.02)
                end
                boss.projectiles[k]=radial_proj
            end
            local diff = 0.75
            for k = 1,4 do
                boss.warning:warn(boss.x,boss.y)
                for k2 = 1,60 do
                    boss.radius = boss.radius + diff
                    yield(1)
                end
                diff = -diff
            end
            for k = 1,4 do
                boss.projectiles[k].active = false
            end
            yield(45)
            state_selector(boss)
        end

    boss.lob_projectiles = 
        function()
            local tgt_x,tgt_y = boss.start_pos.x+boss.side*48,boss.start_pos.y-16
            boss_dash(boss,tgt_x,tgt_y)
            yield(30)
            double_warn(boss, 30)
            for k = 1,8 do
                local proj = create_projectile(boss.x,boss.y,-boss.side*(k<5 and (1+k*0.6) or (3.5-(k-4)*0.6)),-5.5,109,3,60,7)
                proj.rigidbody.ay = fall_gravity*0.6
                shake_camera(0.1)
                yield(15)
            end
            boss.side=-boss.side
            yield(45)
            state_selector(boss)
        end

    boss.fake_lightning =
        function()
            if boss.hp > boss.max_hp / 2 then
                state_selector(boss)
            else
                local tgt_x,tgt_y = boss.start_pos.x,boss.start_pos.y-20
                boss_dash(boss,tgt_x,tgt_y)
                yield(30)
                local side = 1
                for k = 1,2 do
                    boss.region_warning:warn(boss.x+side*56,boss.y+32)
                    double_warn(boss, 30)
                    shake_camera(0.1)
                    for k2 = 1,8 do
                        create_projectile(boss.x+side*56,boss.y+48-k2*8,-side*2.5,0,109,3,60,7)
                    end
                    yield(30)
                    side = -side
                end
                state_selector(boss)
            end
        end

        boss.state = 0 -- initial state
        boss.states = {
            boss.projectile_rotate,
            boss.lob_projectiles,
            boss.fake_lightning,
            boss.lob_projectiles,
            boss.fake_lightning,
        }
        go(boss)
end

function go_to_finalboss_phase2()
    map_index_x,map_index_y,plr_stats.frozen,load_level  = 0,0,false,true
    if not music_playing then
        play_track(20)
    end
end

function ending_cutscene()
    play_track(28)
    run_cutscene({{x=2,y=64}},{7},
    {
        {line="you ascend the to the summit\nwith akarsh.         ",speaker=1},
        {line="there is no treasure, there is\nnothing at the summit.         "},
        {line="you look down below and see how\nhigh up you are.          "},
        {line="you have truly come so far.                                   "}
    },
    function()
        final_screen = true
    end)
end

function final_boss_intro_cutscene()
    standard_flash()
    plr_stats.frozen = true
    local locations = {{x=32,y=48},{x=10,y=48}}
    if plr_stats.beat_final_boss then
        stop_music()
        run_cutscene(
            locations,
            {7},
            {
                {line="                ",speaker=1},
                {line="i understand now."},
                {line="your strength, it comes\nfrom your hardships. . .\nyour struggle."},
                {line="come with me.           "},
                {line="we shall see the summit\ntogether.          "}
            },
            function()
                map_index_x,map_index_y,load_level = 0,16,true
            end
        )
    elseif plr_stats.saw_final_boss_cutscene then
        stop_music()
        run_cutscene(
            locations,
            {7},
            {
                {line="                      ",speaker=1},
                {line="let's finish this.             "}
            }, go_to_finalboss_phase2
        )
    else
        play_track(28)
        run_cutscene(
            locations,
            {7,12},
            {
                {line="                         ",speaker=1},
                {line="this ancient peak has\nseen many travelers."},
                {line="but there is no treasure\nat the summit."},
                {line="so tell me . . ."},
                {line="why go through all\nthis pain?"},
                {line="all this hardship . . .\nfor nothing?     "},
                {line="i'm here for the struggle.", speaker=2},
                {line="the summit is its own reward.              "},
                {line="how strange . . .      ", speaker=1},
                {line="that's the same reason\ni first came here."}
            },
            function()
                plr_stats.saw_final_boss_cutscene = true
                go_to_finalboss_phase2()
            end
        )
    end
end

function final_boss_phase1(x,y)
    if plr_stats.beat_final_boss_phase1 then
        new_gameobject(x,y,118).flip = true
        final_boss_intro_cutscene()
    else
        final_boss(x,y,false)
        play_track(36)
    end
end

function final_boss_phase2(x,y)
    if plr_stats.beat_final_boss then
        new_gameobject(x,y,118).flip = true
        final_boss_intro_cutscene()
    else
        final_boss(x,y,true)
    end
end

function final_boss(x,y,phase2)
    if plr_stats.beat_final_boss then
        return
    end
    standard_flash()
    plr_stats.boss_fight = true
    local boss = create_basic_enemy(x,y,phase2 and 600 or 450,80,nil,0,0)
    boss.flip = true
    add_animator(boss)
    add_animation(boss, 1, "118,118,118,119,120,119,118,118,118,118,118,118",2) -- idle
    add_animation(boss, 2, "121",10) -- prep slam 1
    add_animation(boss, 3, "122",10) -- prep slam 2
    add_animation(boss, 4, "123,124,125,125,125,125,125",2,1) -- slam
    add_animation(boss, 5, "77",10) -- prep punch 1
    add_animation(boss, 6, "78",10) -- prep punch 2
    add_animation(boss, 7, "79,93,94,93,94,94",3,1) -- punch
    add_animation(boss, 8, "126,127",5) -- magic

    boss.hp_bar = boss_health_bar(boss,phase2 and "akarsh" or "???", phase2 and "the first ascender" or "")
    boss.start_pos = {x=x,y=y}
    boss.warning = generic_warning(0,0)
    boss.region_warnings = {}
    for k = 1,4 do
        boss.region_warnings[k] = region_warning(0,0,16,120)
    end
    boss.punch_warning = region_warning(0,0,20,15)
    boss.custom_die = 
        function()
            if phase2 then
                boss_common_death(boss)
                plr_stats.beat_final_boss = true
                start_coroutine(function()
                    yield(150)
                    load_level = true
                end,"ending_fcn")
            else
                plr_stats.beat_final_boss_phase1 = true
                flash_level = true
                load_level = true
            end
        end

    boss.basic_slam =
        function()
            change_animation(boss, 2)
            standard_particle_charge(boss.x,boss.y)
            sfx(3)
            yield(15)
            boss.y = boss.y - 10
            change_animation(boss, 3)
            standard_particle_charge(boss.x,boss.y)
            boss.region_warnings[1]:warn(boss.x,boss.y+12)
            boss.region_warnings[1].lt = 15
            yield(15)
            change_animation(boss, 4)
            boss.y = boss.start_pos.y
            circle_hitbox(boss.x,boss.y,16,5,10)
            shake_camera(0.2)
            standard_particle_burst(boss.x,boss.y)
            standard_shockwave(boss.x,boss.y+3,4,7)
        end

    boss.punch_slam = 
        function()
            for k = 1,3 do
                local side = (plr.x > boss.x and 1 or -1)
                local tgt_x,tgt_y = plr.x + side*20, boss.start_pos.y
                if tgt_x > 128 or tgt_x < 0 then
                    tgt_x = tgt_x + (tgt_x > 64 and -40 or 40)
                    side = -side
                end
                boss.flip = side == 1
                boss_dash(boss,tgt_x,tgt_y)
                yield(15)
                change_animation(boss, 5)
                boss.warning:warn(boss.x, boss.y)
                yield(15)
                change_animation(boss, 6)
                boss.warning:warn(boss.x, boss.y)
                boss.punch_warning:warn(boss.x-side*20,boss.y)
                yield(15)
                change_animation(boss, 7)
                create_circle_explosion(boss.x-side*20,boss.y,18,8,10)
                if phase2 then
                    yield(15)
                    boss.basic_slam()
                end
                yield(30)
            end
            yield(45)
            state_selector(boss)
        end

    boss.diving_slams =
        function()
            local side = 1
            local num_slams = phase2 and 4 or 3
            local slam_dist = 32
            local warning_time = phase2 and 8 or 15
            for k = 1,3 do
                boss.warning:warn(boss.x,boss.y)
                yield(15)
                trail_from_to(boss,boss.x,boss.y,boss.x,-10,8,5)
                boss.y=-10
                yield(15)
                local tgt_x = plr.x - side * (num_slams/2*slam_dist)
                if side == 1 then
                    tgt_x = (tgt_x + num_slams*slam_dist > 128) and 128-num_slams*(slam_dist-3) or tgt_x
                else
                    tgt_x = (tgt_x - num_slams*slam_dist < 0) and 0+num_slams*(slam_dist-3) or tgt_x
                end
                if tgt_x > 128 or tgt_x < 0 then
                    tgt_x = tgt_x > 64 and 128 or 0
                end
                for k2 = 1,num_slams do
                    boss.region_warnings[k2]:warn(tgt_x+(k2-1)*slam_dist*side,boss.start_pos.y+4)
                    yield(warning_time)
                end
                for k2 = 1,num_slams do
                    local ttgt_x = tgt_x+(k2-1)*slam_dist*side
                    create_circle_explosion(ttgt_x,boss.start_pos.y+4,16,8,10)
                    trail_from_to(boss,ttgt_x,-10,ttgt_x,boss.start_pos.y,8,5)
                    change_animation(boss,4,true)
                    boss.x,boss.y=ttgt_x,boss.start_pos.y
                    boss.region_warnings[k2].lt = 0
                    yield(warning_time)
                end
                boss.basic_slam()
                yield(30)
                side = -side
            end
            yield(45)
            state_selector(boss)
        end

    boss.magic_volley =
        function()
            local locations = {
                {x=8,y=76},
                {x=120,y=76},
                {x=32,y=64},
                {x=96,y=64}
            }
            local velocities = {
                {x=0.5,y=0},
                {x=-0.5,y=0},
                {x=0.25,y=0.25},
                {x=-0.25,y=0.25}
            }
            local num_proj = phase2 and 4 or 2
            change_animation(boss, 8)
            for k = 1,num_proj do
                local tgt_x,tgt_y = locations[k].x,locations[k].y
                local vx,vy = velocities[k].x,velocities[k].y
                boss_dash(boss,tgt_x,tgt_y)
                double_warn(boss, 15)
                create_projectile(boss.x,boss.y,vx,vy,109,3,240,8)
                create_projectile(boss.x,boss.y-8,vx,vy,109,3,240,8)
                shake_camera(0.25)
                yield(15)
            end
            tgt_x,tgt_y = boss.start_pos.x,boss.start_pos.y
            boss_dash(boss,tgt_x,tgt_y)
            boss.basic_slam()
            yield(45)
            state_selector(boss)
        end

    boss.state = 0 -- initial state
    boss.states = {
        boss.diving_slams,
        boss.punch_slam,
        boss.magic_volley,
    }
    go(boss)
    return boss
end