local slash_anim_speed = 3
local plr_speed,dash_speed,atk_cooldown,atk_time,dash_time,hurt_time,dash_cooldown,slash_obj_offset,water_entry_time,max_iframes,heal_charge_time,shoot_charge_time = 1.5,11,3*slash_anim_speed,3*slash_anim_speed,7,24,15,6,3,45,60,5
plr = nil
plr_stats = {}
function reset_plr_stats()
    deal(plr_stats, "current_hp,max_hp,beat_boss_1,beat_boss_2,beat_boss_3,beat_boss_3_phase2,ammo,entry_x,entry_y,checkpoint_x,checkpoint_y,checkpoint_map_x,checkpoint_map_y,max_num_heals,num_heals,can_leave_room", {25,25,false,false,false,false,4,64,64,0,0,0,0,3,3,true})
end
function plr_collision(plr, other)
    if other.col_layer == 5 and plr.dash_time <= 0 then
        local dx, dy = clamp_vec_to_length(other.x - plr.x, other.y - plr.y, flr(other.col_radius + plr.col_radius))
        plr.x = other.x - dx
        plr.y = other.y - dy
    end
end
function map_entry_exit(x, y)
    local dx, dy = 0, 0
    if x > 128 then
        dx,x = 16,6
    elseif x < 0 then
        dx,x = -16,122
    elseif y > 128 then
        dy,y = 16,6
    elseif y < 0 then
        dy,y = -16,122
    end
    if dx ~= 0 or dy ~= 0 then
        map_x,map_y,plr_stats.entry_x,plr_stats.entry_y,load_level = map_x + dx,map_y + dy,x,y,true
    end
end

function plr_collision_enter(plr, other)
    if other.col_layer == 4 and plr.dash_time <= 0 and plr.iframes <= 0 then -- get hit
        plr_stats.current_hp = plr_stats.current_hp - (difficulty == "normal" and 7 or 4)
        flash_camera(8,2)
        plr.iframes = max_iframes
        plr.hurt_time = hurt_time
        change_animation(plr, "hurt")
        sfx"49"
        if plr_stats.current_hp <= 0 then
            stop_music()
            plr.dying, bg_color, plr.vx, plr.vy = true, 8, 0, 0
            start_coroutine(
                function()
                    yield(90)
                    flash_camera(7,5)
                    yield(4)
                    flash_camera(0,30)
                    yield(29)
                    map_x, map_y = plr_stats.checkpoint_map_x, plr_stats.checkpoint_map_y
                    deal(plr_stats, "entry_x,entry_y,can_leave_room", {plr_stats.checkpoint_x, plr_stats.checkpoint_y, true})
                    flash_camera(7,5)
                    yield(3)
                    load_level = true
                end,
            "plr_death")
        end
    end
end

function create_player(x, y)
    plr = new_gameobject(x, y,1)
    create_shadow(plr, 5, 2, 0, 4)
    add_rigidbody(plr)
    add_circle_collider(plr, 3, 1, {4,5})
    add_animator(plr)
    add_animation(plr, "idle", "1,1,2,3,2,3,2,1,1,1,1,2,1,1,1")
    add_animation(plr, "run_side", "4,5,6,7,8,9", 2)
    add_animation(plr, "run_up", "19,20,21,22,23,24", 2)
    add_animation(plr, "slash1", "10,11,12", slash_anim_speed, "idle")
    add_animation(plr, "slash2", "13,14,15", slash_anim_speed, "idle")
    add_animation(plr, "dash_side", "16")
    add_animation(plr, "dash_down", "17")
    add_animation(plr, "dash_up", "18")
    add_animation(plr, "hurt", "38,38,39,41,40,41,40,41,85,86,86,86,86,86,86,86,86,86,86,86,86", 4)
    change_animation(plr, "idle")
    deal(plr,"heal_charge_time,hurt_time,iframes,trail_interval,slash_index,atk_cooldown,atk_time,dash_time,dash_cooldown,dash_x,dash_y,last_safe_x,last_safe_y,can_enter_water,in_water,just_healed,shoot_charge_time,col_on_collision,col_on_collision_enter,collide_with_map",{0,0,0,0,1,0,0,0,0,0,0,64,64,false,false,false,shoot_charge_time*3,plr_collision,plr_collision_enter,true})
    healthbar(plr_stats,4,4,2*plr_stats.max_hp,1)

    function plr:update()
        if plr.dying then
            return
        end
        local vx, vy, dx, dy = 0,0,0,0
        if plr.dash_time <= 0 and plr.hurt_time <= 0 then
            if get_btn_held(0) then
                dx = -1
                plr.flip = true
            elseif get_btn_held(1) then
                dx = 1
                plr.flip = false
            end
            if get_btn_held(2) then
                dy = -1
            elseif get_btn_held(3) then
                dy = 1
            end
            if dx ~= 0 or dy ~= 0 then
                if plr.atk_time <= 0 then
                    if dy < 0 then
                        change_animation(plr, "run_up")
                    else
                        change_animation(plr, "run_side")
                    end
                end
                vx, vy = clamp_vec_to_length(dx, dy, plr.atk_time > 0 and plr_speed / 4 or plr_speed)
            elseif plr.atk_time <= 0 then
                change_animation(plr, "idle")
            end
            plr.vx, plr.vy = vx, vy

            if get_btn_released(5) and plr.atk_cooldown <= 0 and not plr.just_shot then
                change_animation(plr, "slash"..plr.slash_index)
                sfx(43+plr.slash_index)
                local downSlash = dy > 0 or (dy == 0 and plr.slash_index == 1)
                local ox = dx ~= 0 and dx or (plr.flip and -1 or 1)
                local slash_offset_x, slash_offset_y = clamp_vec_to_length(ox * slash_obj_offset, dy * slash_obj_offset, slash_obj_offset)
                plr.slash_obj:activate(plr.flip, not downSlash, slash_offset_x, slash_offset_y - ((dy == 0 and plr.slash_index == 2) and 3 or 0))
                plr.slash_obj.x, plr.slash_obj.y = plr.x, plr.y
                plr.slash_index = plr.slash_index == 2 and 1 or 2
                plr.atk_cooldown = atk_cooldown
                plr.atk_time = atk_time
                plr.shoot_charge_time = shoot_charge_time*3
            elseif get_btn_held(5) and plr_stats.ammo > 0 then
                decrement_timer(plr, "shoot_charge_time")
                if plr.shoot_charge_time <= 0 then
                    plr_stats.ammo = plr_stats.ammo - 1
                    local tx, ty = current_boss.x, current_boss.y
                    shoot_projectile(plr.x, plr.y, tx, ty, 8, 2, true)
                    change_animation(plr,"slash"..plr_stats.ammo % 2 + 1)
                    deal(plr,"shoot_charge_time,atk_time,just_shot",{shoot_charge_time,shoot_charge_time,true})
                end
            end
            if get_btn_released(5) then
                plr.just_shot = false
            end
        else
            plr.vx, plr.vy = clamp_vec_to_length(plr.dash_x, plr.dash_y, dash_speed * (plr.dash_time) / dash_time)
        end

        if get_btn_held(4) and plr.hurt_time <= 0 and plr_stats.num_heals > 0 then
            plr.heal_charge_time = plr.heal_charge_time + 1
            if plr.heal_charge_time % 15 == 0 then
                standard_particle_charge(plr.x, plr.y, 11)
                sfx"51"
            elseif plr.heal_charge_time >= heal_charge_time then
                standard_particle_burst(plr.x, plr.y, 11)
                freeze_time = 3
                shake_camera(0.2, true)
                plr.heal_charge_time, plr_stats.num_heals, plr_stats.current_hp, plr.just_healed = -30, plr_stats.num_heals - 1, plr_stats.max_hp, true
                sfx"50"
            end
        end

        if get_btn_released(4) and plr.dash_cooldown <= 0 and (dx ~= 0 or dy ~= 0) and plr.hurt_time <= 0 and (plr.heal_charge_time < 15 and not plr.just_healed) then
            local anim = "dash_side"
            if dy > 0 then
                anim = "dash_down"
            elseif dy < 0 then
                anim = "dash_up"
            end
            change_animation(plr, anim, true)
            deal(plr,"dash_cooldown,dash_time,dash_x,dash_y,last_safe_x,last_safe_y,trail_interval",{dash_cooldown,dash_time,dx,dy,plr.x,plr.y,0})
            sfx"46"
        end

        if get_btn_released(4) then
            plr.heal_charge_time,plr.just_healed = 0,false
        end

        decrement_timer(plr, "atk_cooldown")
        decrement_timer(plr, "atk_time")
        plr.can_enter_water = plr.dash_time > (dash_time - water_entry_time)
        if plr.dash_time > 0 then
            trail_on_interval(plr, 0, 3)
            plr.dash_time = plr.dash_time - 1
        end
        decrement_timer(plr, "dash_cooldown")
        decrement_timer(plr, "iframes")
        decrement_timer(plr, "hurt_time")
        local _, curr_map_flag = map_collision(plr.x, plr.y)
        plr.in_water = curr_map_flag == 3
        if plr.in_water and plr.dash_time <= 0 then
            flash_camera(8,3)
            sfx"49"
            plr_stats.current_hp = mid(1, plr_stats.current_hp-4, 1000)
            plr.x, plr.y,plr.in_water = plr.last_safe_x, plr.last_safe_y,false
        end
        if plr_stats.can_leave_room then
            map_entry_exit(plr.x, plr.y)
        else
            plr.x,plr.y = mid(0,plr.x,128),mid(0,plr.y,128)
        end
    end
    function plr:post_create()
        plr.slash_obj = create_slash_obj(plr)
    end
    return plr
end

function decrement_timer(obj, prop)
    if obj[prop] > 0 then
        obj[prop] = obj[prop] - 1
    end
end

function create_slash_obj(parent)
    local slash_obj = new_gameobject(32,32,104,1)
    add_animator(slash_obj)
    add_animation(slash_obj, 1, "108,110", slash_anim_speed)
    add_circle_collider(slash_obj, 10, 2, "")
    deal(slash_obj,"active,max_lt,parent",{false,2*slash_anim_speed,parent})
    function slash_obj:update()
        slash_obj.x, slash_obj.y = parent.x + slash_obj.offset_x, parent.y + slash_obj.offset_y
    end
    function slash_obj:activate(flipx, flipy, offset_x, offset_y)
        slash_obj.x, slash_obj.y = parent.x + offset_x, parent.y + offset_y
        slash_obj.offset_x, slash_obj.offset_y = offset_x, offset_y
        slash_obj.lt = slash_obj.max_lt
        change_animation(slash_obj, 1, true)
        slash_obj.flip, slash_obj.flipy = flipx, flipy
        slash_obj.active = true
    end
    return slash_obj
end

function checkpoint(x, y)
    local gm = new_gameobject(x, y, 103)
    add_circle_collider(gm, 16, 2, {1})
    gm.col_on_collision_enter =
        function(_,_)
            deal(plr_stats, "checkpoint_map_x,checkpoint_map_y,current_hp,num_heals,checkpoint_x,checkpoint_y", {map_x,map_y,plr_stats.max_hp,plr_stats.max_num_heals,x,y})
            sfx"50"
            standard_particle_burst(x, y, 11)
            shake_camera(0.1)
        end
end