function create_enemy_attack_pools()
    circle_explosion_pool = create_pool(20, create_circle_explosion)
    circle_warning_pool = create_pool(20, create_circle_warning)
    projectile_pool = create_pool(30, create_projectile)
    sword_pool = create_pool(10, create_sword)
    arena_laser_pool = create_pool(10, create_arena_laser)
end
function boss_death(boss)
    freeze_time = 60
    bg_color = 0
    plr_stats.can_leave_room = true
    stop_all_states(boss)
    boss_finish_obj(boss.x, boss.y)
end
function show_boss_finish_on_death(boss)
    if boss.dying and freeze_time <= 0 and boss.active then
        boss.active, boss.body_block.active, plr.iframes, bg_color = false, false, 120, -1
        flash_camera(7,5)
        shake_camera(0.4)
        stop_music()
    end
end
function boss_finish_obj(x,y,lt)
    local gm = new_gameobject(x,y,-1,nil,lt or 10)
    sfx"55"
    function gm:draw()
        for k = 0,1 do
            line(x-32,y-16+k,x+32,y+16+k,11)
        end
    end
end
function boss_collision(obj, other)
    obj.current_hp = obj.current_hp - (difficulty == "normal" and 10 or 15) * (other.parent and 1 or 0.5)
    particle_burst((other.x + obj.x)/2, (other.y + obj.y)/2,"5,8,10,0.6,3,0.9,11,10")
    sfx"47"
    if other.parent then
        plr_stats.ammo = mid(0,plr_stats.ammo + 1,4)
    else
        other.active = false
    end
    if obj.phase2 ~= nil and not obj.phase2 and obj.current_hp < obj.max_hp / 2 then
        play_track(12)
        shake_camera(0.25)
        obj.phase2 = true
        freeze_time = 30
        boss_finish_obj(obj.x, obj.y, 2)
    else
        shake_camera(0.07)
        freeze_time = other.parent and 3 or 1
    end
    if obj.current_hp <= 0 and not obj.dying then
        obj.dying = true
        obj:die()
    end
end

function create_enemy_bodyblock(enemy, size, offset_y)
    local block = new_gameobject(0,0,-1)
    add_circle_collider(block, size, 5, {})
    function block:update()
        block.x, block.y = enemy.x, enemy.y + offset_y
    end
    return block
end

function create_circle_warning()
    local warning = new_gameobject(0,0,-1)
    warning.active = false
    warning.r = 0
    function warning:update()
        if warning.r < warning.r_max then
            warning.r = warning.r + warning.rate
        else
            warning.r = warning.r_max
        end
    end
    function warning:draw()
        circ(warning.x, warning.y, warning.r, 8)
    end
    return warning
end

function create_circle_explosion()
    local explosion = new_gameobject(0,0,-1)
    explosion.active = false
    add_circle_collider(explosion, 1, 4, {})
    function explosion:draw()
        circfill(explosion.x, explosion.y, explosion.r, 8)
    end
    function explosion:die()
    end
    return explosion
end

function create_projectile()
    local projectile = new_gameobject(0,0,-1)
    add_circle_collider(projectile, 1, 4, {})
    add_rigidbody(projectile)
    deal(projectile, "active,radial_offset,d_rad,cx,cy", {false,1,0.5,64,64})
    function projectile:draw()
        circfill(projectile.x, projectile.y, projectile.r, projectile.plr and 11 or 8)
    end
    function projectile:update()
        if projectile.radial_dist then
            projectile.x, projectile.y = projectile.cx + cos(game_time/70 + projectile.radial_offset)*projectile.radial_dist, projectile.cy + sin(game_time/70 + projectile.radial_offset)*projectile.radial_dist
            projectile.radial_dist = projectile.radial_dist + projectile.d_rad
            if projectile.radial_dist > 56 and projectile.d_rad > 0 then
                projectile.d_rad = -0.5
            end
            if projectile.radial_dist < 1 and projectile.d_rad < 0 then
                projectile.d_rad = 0.5
                projectile.active = false
            end
        end
        die_on_exit(projectile)
    end
    function projectile:die()
        projectile.active = false
        standard_particle_burst(projectile.x, projectile.y)
    end
    return projectile
end

function warn_and_explode_circle(x,y,r_max,warn_time,shake)
    exp_circle_id = exp_circle_id + 1
    start_coroutine(function()
        deal(circle_warning_pool:get_from_pool(),"x,y,r_max,rate,lt,r,active",{x,y,r_max,5,warn_time,0,true})
        sfx"44"
        yield(warn_time)
        local explosion = circle_explosion_pool:get_from_pool()
        deal(explosion, "x,y,r,lt,active,col_radius",{x,y,r_max,5,true,r_max})
        particle_burst(explosion.x, explosion.y, "10,15,20,0.6,3,0.9,8,20")
        shake_camera(shake or 0.25, true)
        sfx"52"
    end,"warn_and_explode"..exp_circle_id)
end

function shoot_projectile(x,y,tx,ty,speed,r,plr)
    local projectile = projectile_pool:get_from_pool()
    sfx"48"
    deal(projectile, "x,y,r,active,plr,col_layer,col_radius,radial_dist",{x,y,r,true,plr,plr and 2 or 4,r})
    projectile.vx, projectile.vy = clamp_vec_to_length(tx - x, ty - y, speed)
    particle_burst(projectile.x, projectile.y, "5,7,12,0.6,3,0.9,8,25", plr and 11 or 8)
end

function standard_particle_charge(x,y,c)
    particle_charge(x, y, 10, 16, 2, 3, 0.8, c or 8, 10)
end

function state_selector(boss)
    local states = split(boss.states)
    boss.state = boss.state + 1
    if boss.state > #states then
        boss.state = 1
    end
    start_coroutine(boss[states[boss.state]],"bossattack"..boss.state)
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

function create_boss(x, y, spr, big, hp, name, bodyblock_size, collider_size)
    play_track(0)
    plr_stats.can_leave_room = false
    local boss = new_gameobject(x, y, spr, big)
    current_boss = boss
    add_circle_collider(boss, collider_size or 9, 3, {2})
    deal(boss,"body_block,phase2,max_hp,current_hp,col_on_collision_enter",{create_enemy_bodyblock(boss, bodyblock_size or 8, 4),false,hp,hp,boss_collision})
    healthbar(boss, 4, 120, 120, 4, name)
    flash_camera(7,5)
    sfx"49"
    return boss
end

function ape_boss(x, y)
    if plr_stats.beat_boss_1 then
        return
    end
    local boss = create_boss(x, y, 25, 2, 800, "dhriti, mechanical ape")
    create_shadow(boss, 14, 5, 0, 6)
    add_animator(boss)
    add_animation(boss, "idle", "25,26,27,28")
    add_animation(boss, "pre_slam", "29")
    add_animation(boss, "pre_slam2", "30")
    add_animation(boss, "slam", "31,32,33", 3, "idle")
    add_animation(boss, "dive1", "34,35")
    add_animation(boss, "dive2", "36,37")
    add_animation(boss, "underground", "-1")
    change_animation(boss, "idle")
    
    local post_attack_time = 30
    boss.standing_slam =
        function()
            local tx, ty = boss.x, boss.y + 6
            local s_slam_radius = boss.phase2 and 48 or 32
            change_animation(boss, "pre_slam")
            standard_particle_charge(tx, ty)
            yield(30)
            change_animation(boss, "pre_slam2")
            local extra_time = (boss.phase2 and 10 or 0)
            warn_and_explode_circle(tx, ty, s_slam_radius, 30+extra_time, 0.3)
            yield(30+extra_time-2)
            change_animation(boss, "slam")
            yield(post_attack_time)
            state_selector(boss)
        end
    boss.directed_slam =
        function()
            local phase2 = boss.phase2
            local d_slam_radius,d_slam_warning_time,d_inter_slam_time,warn_time_add,num_directed_slam_volleys = phase2 and 16 or 20,phase2 and 15 or 25,phase2 and 7 or 21,phase2 and 10 or 5,phase2 and 3 or 2
            for k2 = 1,num_directed_slam_volleys do
                change_animation(boss, "pre_slam")
                standard_particle_charge(boss.x, boss.y)
                yield(d_slam_warning_time)
                change_animation(boss, "pre_slam2")
                local dx, dy = clamp_vec_to_length(plr.x - boss.x, plr.y - boss.y, d_slam_radius)
                for k = 1,6 do
                    warn_and_explode_circle(boss.x + dx*(k-1),boss.y + dy*(k-1),d_slam_radius,d_slam_warning_time + warn_time_add, 0.15)
                    yield(phase2 and 2 or 3)
                end
                yield(phase2 and 5 or 6)
                change_animation(boss, "slam")
                yield(d_slam_warning_time + d_inter_slam_time)
            end
            state_selector(boss)
        end
    boss.panning_slam_dir = 1
    boss.panning_slams =
        function()
            local tx = boss.panning_slam_dir > 0 and 8 or 128 - 8
            for k = 1,4 do
                local ty = 32
                for k2 = 1,3 do
                    warn_and_explode_circle(tx, ty,16, 30, 0.1)
                    ty = ty + 32
                end
                tx = tx + 32 * boss.panning_slam_dir
                yield(31)
            end
        end
    local dive_targets = split("32,32,96,96,32,96,96,32,64,64")
    local panning_slam_dirs = split("-1,1,-1,1,-1")
    local dive_index = 1
    boss.dive =
        function()
            for k = 1,2 do
                standard_particle_charge(boss.x, boss.y, 5)
                yield(15)
            end
            for k = 1,4 do
                change_animation(boss, "dive"..(flr((k-1)/2)+1), true)
                standard_particle_burst(boss.x, boss.y + (4-k), 5)
                sfx(44+k%2)
                yield(6)
                boss.flip = not boss.flip
            end
            standard_particle_burst(boss.x, boss.y, 5)
            boss.flip = false
            change_animation(boss, "underground")
            yield(15)
            boss.dive_target_x, boss.dive_target_y = dive_targets[dive_index*2-1], dive_targets[dive_index*2]
            boss.diving = true
            boss.body_block.active = false
            boss.panning_slam_dir = panning_slam_dirs[dive_index]
            dive_index = dive_index + 1
            if dive_index > 5 then
                dive_index = 1
            end
            if boss.phase2 then
                start_coroutine(boss.panning_slams, "panning_slams")
                yield(15)
            end
            yield(60)
            boss.diving = false
            boss.body_block.active = true
            change_animation(boss, "slam")
            sfx"52"
            shake_camera(0.2, 0)
            standard_particle_burst(boss.x, boss.y, 5)
            yield(post_attack_time/2)
            state_selector(boss)
        end
    boss.diving = false
    boss.dive_target_x, boss.dive_target_y = 0,0
    function boss:update()
        if boss.diving then
            boss.x,boss.y = lerp(boss.x, boss.dive_target_x, 0.1),lerp(boss.y, boss.dive_target_y, 0.1)
        end
        show_boss_finish_on_death(boss)
    end
    function boss:die()
        boss_death(boss)
        plr_stats.beat_boss_1 = true
    end
    boss.state = 0
    boss.states = "standing_slam,dive,directed_slam"
    go(boss)
    return boss
end

function wizard_boss(x, y)
    if plr_stats.beat_boss_2 then
        return
    end
    local boss = create_boss(x, y, 44, 2, 825, "shriv, the living weapon", 7)
    create_shadow(boss, 13, 4, 0, 7)
    add_animator(boss)
    add_animation(boss, "idle", "44,45,46,47,48,49,50,51")
    add_animation(boss, "tp", "52,53,54", 3, "flame")
    add_animation(boss, "flame", "55,56,57,58,59")
    change_animation(boss, "idle")
    boss.projectile_volley =
        function()
            local num_projectiles = boss.phase2 and 10 or 5
            local projectile_speed = boss.phase2 and 2.5 or 3
            local inter_shot_time = boss.phase2 and 4 or 12
            for k = 1,2 do
                standard_particle_charge(boss.x, boss.y)
                sfx"53"
                yield(20)
            end
            for k = 1,num_projectiles do
                shake_camera(0.07)
                particle_burst(boss.x, boss.y, "10,8,12,0.6,3,0.9,8,10")
                shoot_projectile(boss.x, boss.y, plr.x, plr.y, projectile_speed, 3)
                yield(inter_shot_time)
            end
            yield(45)
            state_selector(boss)
        end

    boss.teleport =
        function(tx, ty)
            standard_particle_charge(boss.x, boss.y)
            yield(20)
            standard_particle_charge(boss.x, boss.y, 1)
            change_animation(boss, "tp")
            yield(30)
            trail_from_to(boss, boss.x, boss.y, tx, ty, 8)
            boss.x, boss.y = tx, ty
            yield(15)
            shake_camera(0.3)
            sfx"52"
            particle_burst(boss.x, boss.y, "10,8,12,0.75,3,0.9,1,10")
            change_animation(boss, "idle")
            yield(10)
        end

    boss.teleport_to_edge =
        function()
            local tx = boss.x > 64 and 28 or 100
            local ty =  (rnd() > 0.5 and tx > 29) and 20 or 92
            boss.teleport(tx, ty)
            state_selector(boss)
        end

    boss.teleport_to_center =
        function()
            boss.teleport(64, 56)
            state_selector(boss)
        end

    local explosion_locations = split("28,18,64,18,100,18,28,56,64,56,100,56,28,88,64,88,100,88")
    boss.explosion_volley =
        function()
            local num_explosions = boss.phase2 and 5 or 3
            local explosion_time = boss.phase2 and 60 or 45
            standard_particle_charge(boss.x, boss.y)
            yield(25)
            for k2 = 1,2 do
                local dist = 10000
                local ind = 1
                for k = 1,9 do
                    local dist2 = sq_dist(plr.x, plr.y, explosion_locations[k*2-1], explosion_locations[k*2])
                    if dist2 < dist then
                        ind = k
                        dist = dist2
                    end
                end
                local inds = {ind}
                for k = 1,num_explosions-1 do
                    inds[k+1] = flr(rnd(9))+1
                end
                for k = 1,num_explosions do
                    local true_ind = inds[k]
                    warn_and_explode_circle(explosion_locations[true_ind*2-1],explosion_locations[true_ind*2],24,explosion_time,0.15)
                end
                yield(explosion_time*2)
            end
            yield(40)
            state_selector(boss)
        end

    boss.radial_projectiles =
        function()
            local num_projs = 6
            for k = 1,2 do
                sfx(boss.phase2 and 56 or 45)
                standard_particle_charge(boss.x, boss.y)
                yield(30)
            end
            particle_burst(boss.x, boss.y,"10,8,12,0.75,3,0.9,8,10")
            if boss.phase2 then
                local laser_dir = rnd() > 0.5 and "x" or "y"
                for k = -1,1,2 do
                    shoot_arena_laser(laser_dir, k*0.75)
                end
            else
                for k = 1,num_projs do
                    local proj = projectile_pool:get_from_pool()
                    deal(proj, "x,y,radial_dist,vx,vy,r,radial_offset,active,d_rad,col_layer,col_radius,plr", {64,56,1,0,0,3,k/num_projs,true,0.5,4,3})
                end
                sfx"48"
                yield(30)
            end
            yield(210)
            state_selector(boss)
        end
    function boss:update()
        show_boss_finish_on_death(boss)
    end
    function boss:die()
        boss_death(boss)
        plr_stats.beat_boss_2 = true
    end
    boss.state = 0
    boss.states = "teleport_to_edge,projectile_volley,teleport_to_edge,projectile_volley,teleport_to_edge,explosion_volley,teleport_to_center,radial_projectiles"
    go(boss)
    return boss
end

function create_sword()
    local sword = new_gameobject(0,0,-1)
    sword.active = false
    add_circle_collider(sword, 9, 4, {})
    function sword:update()
        sword.x, sword.y = sword.compute_pos(18)
        for k = 1,6 do
            local tx, ty = sword.compute_pos(20 - (k-3)*5)
            particle_burst(tx, ty, "1,5,7,0.5,2,0.9,8,5")
        end
        if sword.swinging then
            sword.time = sword.time + sword.spin_speed
        end
    end
    sword.compute_pos =
        function(radius)
            radius = radius or 20
            return sword.cx + cos(sword.time) * radius, sword.cy + sin(sword.time) * radius
        end
    function sword:draw()
        for k = 1,6 do
            local tx, ty = sword.compute_pos(20 - (k-3)*5)
            circfill(tx, ty, 4+sin(game_time/8)*2, 8)
        end
    end
    function sword:die()
        particle_burst(sword.x, sword.y, "10,7,12,0.65,3,0.9,8,15")
    end
    return sword
end

function shoot_arena_laser(dir, speed)
    local laser = arena_laser_pool:get_from_pool()
    laser:shoot(dir, dir=="x" and "y" or "x", speed)
end

function create_arena_laser()
    local gm = new_gameobject(0,0,-1)
    add_rigidbody(gm)
    gm.active = false
    gm.hitboxes = {}
    for k = 1,8 do
        local hitbox = new_gameobject(0,0,-1)
        add_circle_collider(hitbox, 8, 4, {})
        add_rigidbody(hitbox)
        hitbox.active = false
        function hitbox:die()
            hitbox.active = false
            particle_burst(hitbox.x, hitbox.y, "5,5,10,0.6,3,0.9,8,10")
        end
        function hitbox:update()
            die_on_exit(hitbox)
        end
        gm.hitboxes[k] = hitbox
    end
    function gm:update()
        die_on_exit(gm)
    end
    function gm:shoot(dir_str, other_coord, speed)
        for k = 1,8 do
            local hitbox = gm.hitboxes[k]
            hitbox[other_coord] = (k-0.5)*16
            hitbox[dir_str] = speed > 0 and 0 or 128
            hitbox["v"..dir_str] = speed
            hitbox["v"..other_coord] = 0
            hitbox.active = true
            shake_camera(0.05)
        end
        gm[other_coord] = 64
        gm[dir_str] = speed > 0 and 0 or 128
        gm["v"..dir_str] = speed
        gm["v"..other_coord] = 0
        gm.active = true
        sfx"54"
    end
    function gm:draw()
        if gm.hitboxes[1].vy ~= 0 then
            rectfill(-10,gm.y-(8+sin(game_time/5)*2), 138, gm.y + (8+sin(game_time/5)*2), 8)
        else
            rectfill(gm.x-(8+sin(game_time/5)*2), -10, gm.x + (8+sin(game_time/5)*2), 138, 8)
        end
    end
    function gm:die()
        gm.active = false
        for k = 1,8 do
            gm.hitboxes[k].active = false
        end
    end
    return gm
end

function create_fake_boss(x, y, noflash)
    local boss = new_gameobject(x,y,60)
    boss.flip = true
    add_animator(boss)
    add_animation(boss, "idle", "60,60,61,62,61,62,61,60,60,60,61,60,60,60")
    change_animation(boss, "idle")
    create_shadow(boss, 6, 3, 0, 4)
    if not noflash then
        flash_camera(7,5)
    end
end

function go_to_finalboss_phase2()
    map_x = 96
    map_y = 48
    plr_stats.current_hp, plr_stats.num_heals = plr_stats.max_hp, plr_stats.max_num_heals
    load_level = true
end

function final_boss_transition_cutscene(x, y)
    plr.x, plr.y = 24, y
    create_fake_boss(x, y)
    local lines = {
            {"      "},
            {"why bring the machines\nto the fissure?  "},
            {"this fissure is a stain\non this land.", 2},
            {"brought about by a\ncataclysm, of my own\nweakness...     "},
            {"it is a symbol of\nfailure.     "},
            {"my machines work to\nseal this fissure.     "},
            {"but life has returned\nto this fissure!   ", 1},
            {"impossible.       ", 2},
            {"only two lives remain\nin this fissure."},
            {"and when i finish with\nyou... "},
            {"only one shall remain.         "}
        }
    local fcn = go_to_finalboss_phase2
    if plr_stats.beat_boss_3_phase2 then
        lines = {
            {"                         ",2},
            {"of course...     "},
            {"you have come to\npunish me for my\nfailure...for\nthis fissure."},
            {"fine.       \nfinish me off.    "},
            {"no...       ", 1},
            {"i'm here to show you...       "},
            {"that beauty has bloomed\nwithin this fissure.           "}
        }
        fcn = function()
            map_x, map_y, load_level = 112, 0, true
        end
        stop_music()
    else
        play_track(44)
    end
    run_cutscene(
        "6,40,32,40",
        "4,14", lines,
        fcn
    )
end

function ending_cutscene(x, y)
    play_track(36)
    ending = true
    run_cutscene(
        "6,40,6,40",
        "7,14", {
            {"you show vishwa the bold\nsapling...                               "},
            {"you show him the noble \nmushroom and the frog....                 "},
            {"you show him the resilience\nof this new life.                     "},
            {"                                                                  "},
            {"vishwa understands.                                              "},
            {"he looks up, through the\ngreat ravine, at the sun.                "},
            {"indeed, life has returned\nto the fissure.                         ", 2},
            {"           the end                                           ", 1}
        },
        run
    )
    local map_xs, map_ys = split("0,64,16,16,16,80,96"),split("32,16,16,0,32,48,0")
    start_coroutine(function()
        for k = 1,7 do
            num_game_objects,num_col_objects,num_phys_objs, num_shadows = 0,0,0,0
            create_fake_boss(76, 96, true)
            create_player(52, 96)
            plr.dying = true
            map_x, map_y = map_xs[k], map_ys[k]
            read_map()
            yield(143 + (k<4 and 1 or -1))
        end
    end, "cool_cutscene")
end

function sword_boss_phase1(x, y)
    sword_boss(x, y, false)
end

function sword_boss_phase2(x, y)
    sword_boss(x, y, true)
end

function sword_boss(x, y, phase2)
    if plr_stats.beat_boss_3 and not phase2 then
        create_fake_boss(x, y)
        run_cutscene(
            "32,36",
            "14",
            {
                {"        "},
                {"let us finish this.         "}
            }, go_to_finalboss_phase2
        )
        stop_music()
        return
    end
    local boss = create_boss(x, y, 60, nil, phase2 and 850 or 600, phase2 and "vishwa, the mechanist" or "???", 4, 6)
    play_track(phase2 and 52 or 0)
    boss.flip = true
    add_animator(boss)
    add_animation(boss, "idle", "60,60,61,62,61,62,61,60,60,60,61,60,60,60")
    add_animation(boss, "slam", "63,63,64,65", 3, "idle")
    add_animation(boss, "prep_quick_pulse", "66")
    add_animation(boss, "quick_pulse", "67,68,69", 3, "idle")
    add_animation(boss, "prep_sword_up", "74")
    add_animation(boss, "sword_slash_up", "74,75,76,77", 3, "idle")
    add_animation(boss, "prep_sword_down", "70")
    add_animation(boss, "sword_slash_down", "70,71,72,73", 3, "idle")
    add_animation(boss, "jumped", "-1")
    add_animation(boss, "float", "79,80,81,82,82,82,79,82,82,82")
    change_animation(boss, "idle")
    create_shadow(boss, 6, 3, 0, 4)
    boss.true_phase2 = phase2
    boss.phase2 = nil

    local function dash_to_position(tx,ty)
            boss.spr, boss.flip = 78, tx < boss.x
            trail_from_to(boss, boss.x, boss.y, tx, ty, 8)
            boss.x, boss.y = tx, ty
            sfx"46"
        end
    
    boss.sword_t_dir = 1
    boss.sword_slash =
        function()
            local initial_dir = 1
            local num_slashes = boss.true_phase2 and 1 or 2
            local p_phase2 = boss.true_phase2
            for k = 1,num_slashes do
                local tx, ty = clamp_vec_to_length(plr.x - boss.x, plr.y - boss.y, 16)
                if sq_dist(plr.x, plr.y, boss.x, boss.y) > 256 or k == 1 then
                    dash_to_position(mid(28, plr.x + tx*boss.sword_t_dir, 100), mid(36, plr.y + ty*boss.sword_t_dir,76))
                    yield(p_phase2 and 10 or 15)
                end
                boss.sword_t_dir = -boss.sword_t_dir
                local plr_angle = atan2(plr.x - boss.x, plr.y - boss.y)
                boss.flip = plr.x < boss.x
                local sword = sword_pool:get_from_pool()
                sword.swinging = false
                sword.time = plr_angle + initial_dir * 0.3
                sword.cx, sword.cy = boss.x, boss.y
                sword.x, sword.y = sword.compute_pos()
                particle_burst(sword.x, sword.y, "6,7,10,0.7,2,0.9,8,10")
                sfx"58"
                shake_camera(0.05)
                sword.active = true
                yield(15)
                local swing_dir = (boss.flip == (initial_dir==1)) and "up" or "down"
                change_animation(boss, "prep_sword_"..swing_dir)
                sword.swinging = true
                sword.spin_speed = initial_dir / 30
                yield(3)
                sword.spin_speed = initial_dir / 100
                yield(3)
                sword.spin_speed = 0
                yield(2)
                change_animation(boss, "sword_slash_"..swing_dir)
                sfx"59"
                sword.spin_speed = -initial_dir / 10
                initial_dir = -initial_dir
                yield(7)
                sword.active = false
                yield(p_phase2 and 8 or 18)
            end
            yield(p_phase2 and 0 or 20)
            state_selector(boss)
        end

    local projectile_spawners = {}
    local projectile_positions = split("28,36,100,36,100,76,28,76")
    for k = 1,4 do
        local gm = new_gameobject(projectile_positions[k*2-1],projectile_positions[k*2],60)
        add_animator(gm)
        add_animation(gm, "idle", "60,60,61,62,61,62,61,60,60,60,61,60,60,60")
        add_animation(gm, "prep_quick_pulse", "66")
        add_animation(gm, "quick_pulse", "67,68,69", 3, "prep_quick_pulse")
        gm.active = false
        projectile_spawners[k] = gm
    end
    boss.projectile_volley =
        function()
            local num_projectiles = boss.true_phase2 and 6 or 4
            for k = 1,4 do
                local spawner = projectile_spawners[k]
                dash_to_position(spawner.x, spawner.y)
                change_animation(spawner, "idle")
                spawner.active, spawner.flip = true, spawner.x > 64
                yield(10)
            end
            dash_to_position(64, 64)
            yield(30)
            standard_particle_charge(boss.x, boss.y)
            sfx"53"
            yield(30)
            for k = 1,4 do
                local spawner = projectile_spawners[k]
                change_animation(spawner, "prep_quick_pulse")
                sfx"53"
                standard_particle_charge(spawner.x, spawner.y)
            end
            yield(30)
            for k = 1,num_projectiles do
                for k2 = 1,4 do
                    local spawner = projectile_spawners[k2]
                    shoot_projectile(spawner.x, spawner.y, plr.x, plr.y, 1, 2)
                    change_animation(spawner, "quick_pulse")
                    if k == num_projectiles then
                        spawner.active = false
                    end
                end
                shake_camera(0.15)
                if k % 2 == 0 then
                    yield(23)
                end
                yield(7)
            end
            yield(90)
            state_selector(boss)
        end

    boss.diving_slams =
        function()
            standard_particle_charge(boss.x, boss.y)
            yield(30)
            trail_from_to(boss, boss.x, boss.y, boss.x, -10, 8)
            sfx"44"
            change_animation(boss, "jumped")
            boss.body_block.active = false
            yield(30)
            local dx = rnd() > 0.5 and 1 or -1
            local dy = -1
            for k = 1,2 do
                warn_and_explode_circle(64 + dx * 24, 64 + 24*dy, 24, 20*2+1)
                yield(20)
                dx = -dx
                dy = -dy
            end
            for k = 1,2 do
                local tx, ty = 64 + dx * 24, 64 + dy * 24
                change_animation(boss, "slam")
                boss.spr = 63
                trail_from_to(boss, tx, -10, tx, ty, 8)
                boss.x, boss.y = tx, ty
                for k2 = 1,4 do
                    local proj = projectile_pool:get_from_pool()
                    deal(proj, "x,y,radial_dist,vx,vy,r,radial_offset,active,cx,cy,d_rad,col_layer,col_radius,plr", {tx,ty,1,0,0,3,k2/4,true,tx,ty,0.5,4,3})
                end
                shake_camera(0.3, true)
                yield(20)
                dx = -dx
                dy = -dy
            end
            dash_to_position(64, 64)
            boss.body_block.active = true
            yield(30)
            warn_and_explode_circle(64,64,boss.true_phase2 and 40 or 30,30)
            yield(30)
            change_animation(boss, "slam")
            shake_camera(0.3, true)
            yield(75)
            state_selector(boss)
        end

    boss.ultimate_lasers =
        function()
            dash_to_position(64, 64)
            yield(30)
            change_animation(boss, "float")
            local dirs = split("y,x")
            local speed = 1.5
            for k = 1,2 do
                sfx"56"
                standard_particle_charge(boss.x, boss.y)
                yield(30)
            end
            for k = 1,8 do
                shoot_arena_laser(dirs[k%2+1], speed)
                speed = k%2 == 0 and -speed or speed
                yield(45)
            end
            yield(30)
            change_animation(boss, "idle")
            yield(30)
            state_selector(boss)
        end
    boss.quick_laser =
        function()
            dash_to_position(boss.x > 64 and 28 or 100, 64)
            yield(15)
            boss.flip = boss.x > 64
            change_animation(boss, "prep_quick_pulse")
            sfx"56"
            standard_particle_charge(boss.x, boss.y)
            yield(15)
            change_animation(boss, "quick_pulse")
            shoot_arena_laser("x", boss.flip and -1.5 or 1.5)
            yield(30)
            state_selector(boss)
        end
    function boss:update()
        if boss.dying and freeze_time <= 0 then
            map_x, map_y = 112, 48
            load_level = true
        end
    end
    function boss:die()
        boss_death(boss)
        local str = phase2 and "beat_boss_3_phase2" or "beat_boss_3"
        plr_stats[str] = true
    end
    boss.state = 0
    if boss.true_phase2 then
        boss.states = "ultimate_lasers,sword_slash,sword_slash,quick_laser,sword_slash,sword_slash,quick_laser,sword_slash,projectile_volley,sword_slash,sword_slash,diving_slams"
    else
        boss.states = "sword_slash,sword_slash,projectile_volley,sword_slash,diving_slams"
    end
    go(boss)
    return boss
end