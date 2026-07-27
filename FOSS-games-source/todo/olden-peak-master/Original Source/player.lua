plr = {}
plr_speed = 2
roll_speed = 3.25
jump_gravity = 0.7
fall_gravity = 1
move_x = 0
move_y = 0
slash_btn = 4
jump_btn = 5
jump_speed = 6
max_roll_tap_time = 9
plr_stats = {}
function init_plr_stats()
    plr_stats = {
        current_health=20,
        max_health=20,
        current_stamina=12,
        max_stamina=12,
        sword_damage=10,
        current_xp=0,
        max_xp=25,
        level=1,
        current_flasks = 3,
        max_flask = 3,
        boss_fight = false, -- whether or not we're in a boss fight
        beat_boss_1 = false,
        beat_boss_2 = false,
        beat_final_boss_phase1 = false,
        saw_final_boss_cutscene = false,
        beat_final_boss = false,
        frozen = false,
        checkpoint_x=64,
        checkpoint_y=32,
        elite128=false,
        elite16=false,
        elite64=false
    }
end
init_plr_stats()
stamina_start_recharge_time = 12
attack_stamina_cost = 4
roll_stamina_cost = 4
stamina_recharge_speed = 0.3
level_up_xp_increase = 1.3
plr_spawn_dir = 4 -- 0 is left, 1 is right, 2 is up, 3 is down, 4 is checkpoint (death)
plr_spawn_dir_map = {11,12,13,14,116}
tut_texts = {
    [96]="\139\145 to move\nx to jump",
    [112]="double-tap \139 or \145\nto roll. c to attack\nactions cost stamina",
    [128]="hold \148 to view stats\npress \131 to use health flask"
}
function tutorial(x,y)
    world_space_text(tut_texts[map_index_x+map_index_y],x,y)
end

function increase_attack_damage(elite)
    plr_stats.sword_damage = plr_stats.sword_damage + (elite and 1 or 2)
    local txt = world_space_text("attack damage increased", 18, 48)
    local txt2 = {}
    if elite then
        txt2 = world_space_text("elite slain", 44, 38)
    end
    yield(90)
    txt.active = false
    txt2.active = false
end

function spawn_checkpoint(x,y)
    local checkpoint = new_gameobject(x,y,116)
    add_circle_collider(checkpoint,6,6,{})
end

function get_checkpoint()
    plr_stats.checkpoint_x=map_index_x
    plr_stats.checkpoint_y=map_index_y
    local wrd = "checkpoint"
    local gm = new_gameobject(0,0,-1)
    gm.txt = ""
    local tx, ty = plr.x, plr.y
    function gm:draw()
        print(gm.txt,tx-20,ty-20,10)
    end
    for k = 1,10 do
        gm.txt=sub(wrd,1,k)
        yield(3)
    end
    yield(30)
    gm.active = false
end

function death_routine()
    stop_music()
    yield(30)
    local gm = new_gameobject(0,0,-1)
    function gm:draw()
        rectfill(0,50,128,62,0)
        print("you died",48,52,8)
        if gm.bog then
            rectfill(0,70,128,86,0)
            print("press c to retry\nfrom checkpoint",32,72,8)
        end
    end
    yield(45)
    gm.bog = true
    plr_stats.boss_fight = false
    plr.can_respawn = true
end

function spawn_player(x, y, map_spr)
    if map_spr == plr_spawn_dir_map[plr_spawn_dir+1] then
        create_player(x, y)
        if map_spr == 116 then
            play_track(0)
            standard_flash()
        end
    end
    if map_spr == 116 then
        spawn_checkpoint(x,y)
    end
end

function map_collision(x, y, desired_flag)
    local map_x, map_y = map_index_x + flr(x / 8), map_index_y + flr(y / 8)
    return fget(mget(map_x, map_y)) == desired_flag
end

function map_entry_exit(x,y)
    local dx = 0
    local dy = 0
    if x > 128 then
        dx = 16
        plr_spawn_dir = 1
    elseif x < 0 then
        dx = -16
        plr_spawn_dir = 0
    elseif y > 128 then
        dy = 16
        plr_spawn_dir = 3
    elseif y < 0 then
        dy = -16
        plr_spawn_dir = 2
    end
    if dx ~= 0 or dy ~= 0 then
        map_index_x = map_index_x + dx
        map_index_y = map_index_y + dy
        load_level = true
    end
end

function consume_stamina(consume_amount)
    if plr_stats.current_stamina <= 0 then
        return false
    else
        plr_stats.current_stamina = plr_stats.current_stamina - consume_amount
        plr.stamina_recharge_time = stamina_start_recharge_time
        return true
    end
end
function plr_iframes()
    yield(45)
    plr.invincible = false
end
function hurt(damage)
    plr.hurt = true
    plr.rigidbody.vx = 0
    plr.rigidbody.vy = -3
    plr.invincible = true
    sfx(2)
    shake_camera(0.4)
    flash_camera(8,2)
    start_coroutine(plr_iframes, 'iframes')
    change_animation(plr, 5, true)
    plr_stats.current_health = plr_stats.current_health - damage
    if plr_stats.current_health <= 0 and not plr.dead then
        plr_stats.current_health = 0
        plr.dead = true
        start_coroutine(death_routine, "plr_death")
    end
end
function roll(plr, left)
    plr.rigidbody.vx = left and -roll_speed or roll_speed
    change_animation(plr, 6)
    plr.rolling = true
    plr.double_tapping = false
end
function detect_doubletap(plr, roll_dir) -- 1 is right, 0 is left
    if get_btn_pressed(roll_dir) then
        if plr.roll_dir ~= roll_dir then
            plr.double_tapping = false
        end
        plr.roll_dir = roll_dir
        if not plr.double_tapping then
            plr.roll_tap_time = max_roll_tap_time
            plr.double_tapping = true
        elseif consume_stamina(roll_stamina_cost) then
            roll(plr, roll_dir == 0)
        end
    end
end
function plr_gain_xp(xp_amount)
    plr_stats.current_xp = plr_stats.current_xp + xp_amount
    if plr_stats.current_xp >= plr_stats.max_xp then
        local rollover = plr_stats.current_xp - plr_stats.max_xp
        deal(plr_stats, 
            {"level","max_health","current_health","max_stamina","current_xp","max_xp"},
            {plr_stats.level + 1,plr_stats.max_health + 2,plr_stats.max_health,plr_stats.max_stamina + 2,0,ceil(plr_stats.max_xp * level_up_xp_increase)})
        -- plr_stats.level = plr_stats.level + 1
        -- plr_stats.max_health = plr_stats.max_health + 2
        -- plr_stats.current_health = plr_stats.max_health
        -- plr_stats.max_stamina = plr_stats.max_stamina + 2
        -- plr_stats.current_xp = 0
        -- plr_stats.max_xp = ceil(plr_stats.max_xp * level_up_xp_increase)
        local tx = plr.x-28
        particle_burst(plr.x, plr.y, 20, 6, 10, 0.8, 3, 0.9, 12, 30)
        moving_fading_text("  level up!  \nhp+stamina up!", mid(0,tx,100), plr.y, 0, -1.5, 60, true)
        plr_gain_xp(rollover)
    end
end
function plr_heal()
    for k = 1,2 do
        standard_particle_charge(plr.x,plr.y)
        change_animation(plr, 6+k, true)
        sfx(7)
        yield(15)
    end
    sfx(6)
    change_animation(plr, 9, true)
    particle_burst(plr.x, plr.y, 10, 1, 3, 0.85, 2, 0.9, 8, 20)
    shake_camera(0.2)
    plr.healing = false
    plr_stats.current_health = plr_stats.max_health
    plr_stats.current_flasks = plr_stats.current_flasks - 1
end
function player_update()
    if plr_stats.frozen then
        return
    end
    if plr.dead then
        change_animation(plr,10)
        if plr.can_respawn and get_btn_pressed(slash_btn) then
            map_index_x = plr_stats.checkpoint_x
            map_index_y = plr_stats.checkpoint_y
            plr_spawn_dir = 4
            plr_stats.frozen = false
            load_level = true
        end
    end
    -- movement input
    if plr.hurt then
        move_x = 0
    end
    if not plr.attacking and not plr.healing and not plr.rolling and not plr.hurt then
        move_x = 0
        for k=0,1 do
            if get_btn_held(k) then
                move_x = plr_speed * (k == 0 and -1 or 1)
            end
        end
        if move_x > 0 then
            plr.flip = false
        elseif move_x < 0 then 
            plr.flip = true
        end
        if get_btn_pressed(jump_btn) and (plr.grounded or (plr_stats.beat_boss_1 and plr.jumps > 0)) then
            change_animation(plr, 4, true)
            plr.rigidbody.vy = -jump_speed
            plr.rigidbody.ay = jump_gravity
            plr.jumps = plr.jumps - 1
            if plr.jumps == 0 then
                particle_burst(plr.x,plr.y,10,6,9,0.6,2,0.9,7,10)
            end
        end

        -- heal input
        if plr_stats.current_flasks > 0 and get_btn_pressed(3) then
            change_animation(plr, 7, true)
            move_x = 0
            plr.healing = true
            start_coroutine(plr_heal, "plr_heal")
        end
    end

    -- attack input
    if get_btn_pressed(slash_btn) and not plr.attacking and not plr.healing and not plr.rolling and not plr.hurt and consume_stamina(attack_stamina_cost) then
        sfx(0)
        change_animation(plr,3,true)
        plr.attacking = true
        plr.atk_obj.offset = plr.flip and -8 or 8
        change_animation(plr.atk_obj, 1, true)
        plr.atk_obj.flip = plr.flip
        plr.atk_obj.active = true
        if plr.grounded then
            move_x = 0
        end
    end
    if plr.attacking and plr.grounded then
        move_x = 0
    end
    if not plr.rolling and not plr.hurt and not plr.attacking and not plr.healing and not plr.hurt then
        detect_doubletap(plr, 1)
        detect_doubletap(plr, 0)
    end
    if plr.double_tapping then
        plr.roll_tap_time = plr.roll_tap_time - 1
        if plr.roll_tap_time <= 0 then
            plr.double_tapping = false
        end
    end
    if not plr.rolling then
        plr.rigidbody.vx = move_x
    end
    if plr.grounded and not plr.healing and not plr.rolling and not plr.attacking and plr.rigidbody.ay == 0 and not plr.hurt then
        change_animation(plr, move_x == 0 and 1 or 2)
    end
    local dir_x, dir_y = sgn(plr.rigidbody.vx), sgn(plr.rigidbody.vy)

    plr.viewing_map = get_btn_held(2)
    -- collision with the map
    -- x collision
    if map_collision(plr.x+dir_x*5, plr.y+2, 1) or map_collision(plr.x+dir_x*5, plr.y-2, 1) then -- used to be 4.5 threshold, changed to 5 to prevent wall clip jumping
        plr.rigidbody.vx = 0
    end

    -- y collision
    local on_ground = false
    for k = 0,plr.rigidbody.vy,sgn(plr.rigidbody.vy) do
        local ty = plr.y+dir_y*4+k
        local offset_x = dir_y > 0 and 3 or 2
        if map_collision(plr.x+offset_x,ty,1) or map_collision(plr.x-offset_x,ty,1) then
            plr.rigidbody.vy = 0
            if dir_y > 0 then
                plr.rigidbody.ay = 0
                plr.grounded = true
                plr.jumps = 2
                plr.y = flr(ty/8)*8-3
                on_ground = true
            end
            break
        elseif map_collision(plr.x+offset_x,ty,2) or map_collision(plr.x-offset_x,ty,2) then
            -- spike collision
            hurt(plr_stats.current_health > 5 and 5 or (plr_stats.current_health - 1))
            load_level = true
            break
        end
    end
    if not on_ground then
        plr.rigidbody.ay = fall_gravity
        plr.grounded = false
    end

    -- restore stamina
    if plr.stamina_recharge_time == 0 and plr_stats.current_stamina < plr_stats.max_stamina then
        plr_stats.current_stamina = plr_stats.current_stamina + stamina_recharge_speed
        if plr_stats.current_stamina >= plr_stats.max_stamina then
            plr_stats.current_stamina = plr_stats.max_stamina
        end
    else
        plr.stamina_recharge_time = plr.stamina_recharge_time - 1
        if plr.stamina_recharge_time <= 0 then
            plr.stamina_recharge_time = 0
        end
    end

    -- entering and exiting levels
    if plr_stats.boss_fight then
        plr.x = mid(2,plr.x,126)
        plr.y = mid(2,plr.y,126)
    else 
        map_entry_exit(plr.x, plr.y)
    end

    -- clamp max vertical speed
    if plr.rigidbody.vy > 8 then
        plr.rigidbody.vy = 8
    end
end

function create_player(x, y)
    plr = new_gameobject(x, y, 1)
    deal(plr,
        {"dead","can_respawn","grounded","attacking","healing","hurt","rolling","double_tapping","viewing_map","invincible","jumps","atk_obj","stamina_recharge_time"},
        {false,false     ,true   ,false    ,false  ,false,false ,false         ,false      ,false     ,2  ,create_atk_obj(),0}
    )
    -- plr.dead = false
    -- plr.can_respawn = false
    -- plr.grounded = true
    -- plr.attacking = false
    -- plr.healing = false
    -- plr.hurt = false
    -- plr.rolling = false
    -- plr.double_tapping = false
    -- plr.viewing_map = false
    -- plr.invincible = false
    -- plr.jumps = 2
    -- plr.atk_obj = create_atk_obj()
    -- plr.stamina_recharge_time = 0
    plr_ui()
    add_circle_collider(plr, 3, 1, {4,6})
    plr.collider.on_collision_enter =
        function(plr, other)
            if other.collider.layer == 4 and not plr.rolling and not plr.invincible and not plr.dead then
                hurt(other.damage)
            end
            if other.collider.layer == 6 then
                if (plr_stats.checkpoint_x ~= map_index_x or plr_stats.checkpoint_y ~= map_index_y) then 
                    start_coroutine(get_checkpoint, "get_checkpoint")
                end
                plr_stats.current_health = plr_stats.max_health
                plr_stats.current_flasks = plr_stats.max_flask
                particle_burst(plr.x, plr.y, 10, 1, 3, 0.85, 2, 0.9, 8, 20)
            end
        end

    add_rigidbody(plr)
    add_animator(plr)
    add_animation(plr, 1, "1,1,1,2,3,2,1,1,1,1,1,1",2) -- idle
    add_animation(plr, 2, "4,5,6,16,17,18",2) -- run
    add_animation(plr, 3, "19,20,21,22",2,1,
        function()
            plr.attacking = false
        end
    ) -- attack
    add_animation(plr, 4, "32", 10) -- jump
    add_animation(plr, 5, "33,34,33,34", 4, 1,
        function()
            deal(plr,
                {"hurt","attacking","rolling","healing"},
                {false , false     , false   , false}
            )
            -- plr.hurt = false
            -- plr.attacking = false
            -- plr.rolling = false
            -- plr.healing = false
        end
    ) -- hurt
    add_animation(plr, 6, "35,36,37,38,48,49",1,1,
        function()
            plr.rolling = false
        end
    ) -- roll
    add_animation(plr, 7, "50",10) -- heal1
    add_animation(plr, 8, "51",10) -- heal2
    add_animation(plr, 9, "52,53",2,1,
        function()
            plr.healing = false        
        end
    ) -- heal2
    add_animation(plr,10,"-1",20) -- dead

    function plr:update()
        player_update()
    end
end

function create_atk_obj()
    local atk_obj = new_gameobject(plr.x, plr.y, 32, 1)
    add_animator(atk_obj)
    add_animation(atk_obj, 1, "71, 73, 75", 1, 1,
        function()
            atk_obj.active = false
        end)
    atk_obj.offset = 0
    function atk_obj:update()
        atk_obj.x = plr.x + atk_obj.offset
        atk_obj.y = plr.y - 1
    end
    add_circle_collider(atk_obj, 8, 2, {})
    atk_obj.active = false
    return atk_obj
end

function plr_ui()
    local ui_obj = new_gameobject(6, 6, -1)

    function draw_resource(y, color, current_value, max_value)
        if current_value < 0 then
            current_value = 0
        end
        line(1,y,1,y+4,color)
        rectfill(1,y+1,1+current_value*2,y+3,color)
        local tipX = 1+max_value*2
        line(tipX,y,tipX,y+4,color)
    end
    
    function ui_obj:draw()
        draw_resource(0,8,plr_stats.current_health,plr_stats.max_health)
        draw_resource(6,3,plr_stats.current_stamina,plr_stats.max_stamina)
        spr(101, 0, 11)
        print(plr_stats.current_flasks.."/"..plr_stats.max_flask,7,13,7)
        if plr.viewing_map then
            rectfill(70,0,128,20,0)
            print("player lvl:"..plr_stats.level, 72, 1, 7)
            print("xp:"..plr_stats.current_xp.."/"..plr_stats.max_xp,72, 7, 7)
            print("attack dmg:"..plr_stats.sword_damage,72,13,7)
        end
    end
end