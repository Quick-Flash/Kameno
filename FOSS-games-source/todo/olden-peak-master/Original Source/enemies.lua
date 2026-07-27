function enemy_hp_bar(enemy)
    local hp_bar = new_gameobject(0,0,-1)
    hp_bar.showing = false
    hp_bar.show_time = 60
    
    function hp_bar:update()
        hp_bar.x = enemy.x
        hp_bar.y = enemy.y - 6
        hp_bar.show_time = hp_bar.show_time - 1
        if hp_bar.show_time <= 0 then
            hp_bar.active = false
        end
    end

    function hp_bar:show()
        hp_bar.active = true
        hp_bar.show_time = 60
    end

    function hp_bar:draw()
        local tx = hp_bar.x - 6
        line(tx, hp_bar.y-1, tx, hp_bar.y+1,8)
        tx = hp_bar.x + 6
        local hp = enemy.hp > 0 and enemy.hp or 0
        line(tx, hp_bar.y-1, tx, hp_bar.y+1,8)
        line(hp_bar.x-6,hp_bar.y,hp_bar.x-6+11*hp/enemy.max_hp,hp_bar.y,8)
    end
    hp_bar.active = false
    return hp_bar
end

function enemy_hurt(enemy, plr_attack)
    if plr_attack.collider.layer == 2 then
        if enemy.invincible then
            return
        end
        function enemy_iframes()
            yield(7)
            enemy.invincible = false
        end
        enemy.invincible = true
        start_coroutine(enemy_iframes, "enemy_iframes"..enemy.id)
        enemy.hp = enemy.hp - plr_stats.sword_damage
        enemy.x = enemy.x + (plr_attack.flip and -enemy.knockback or enemy.knockback)
        enemy.hp_bar:show()
        particle_burst(enemy.x + (plr_attack.x > enemy.x and 4 or -4), enemy.y, 10, 4,6,0.75,2,0.8,12,10)
        sfx(1)
        shake_camera(0.2,false,true)
        if enemy.hp <= 0 then
            enemy.hp_bar.show_time = 20
            plr_gain_xp(enemy.xp_drop)
            moving_fading_text("+"..enemy.xp_drop.."xp", enemy.x, enemy.y, 0, -0.5, 30, true)
            enemy:die()
        end
    end
end
function create_basic_enemy(x,y, hp, xp_drop, contact_damage,knockback, big)
    local enemy = new_gameobject(x,y,54,big)
    deal(enemy, 
        {"max_hp","hp","hp_bar","invincible","xp_drop","knockback","custom_die"},
        {hp      ,hp  ,enemy_hp_bar(enemy),false,xp_drop,knockback or 2,function() end}
    )
    -- enemy.max_hp = hp
    -- enemy.hp = hp
    -- enemy.hp_bar = enemy_hp_bar(enemy)
    -- enemy.invincible = false
    -- enemy.xp_drop = xp_drop
    -- enemy.knockback = knockback or 2
    -- enemy.custom_die = function() end
    add_circle_collider(enemy,big and 8 or 4, 3, {2,5})
    add_rigidbody(enemy)
    if contact_damage then
        local contact_hitbox = new_gameobject(x, y, -1)
        contact_hitbox.damage = contact_damage
        add_circle_collider(contact_hitbox, big and 5 or 3, 4, {})
        function contact_hitbox:update()
            contact_hitbox.x = enemy.x
            contact_hitbox.y = enemy.y
        end
        enemy.hitbox = contact_hitbox
    end

    function enemy:die()
        if enemy.hitbox then
            enemy.hitbox.active = false
        end
        enemy.active = false
        enemy.custom_die()
    end

    function enemy_flip_bounds(enemy, other)
        if other.collider.layer == 5 then
            local vx = enemy.rigidbody.vx
            if sgn(vx) == sgn(other.x - enemy.x) then
                enemy.rigidbody.vx = -vx
                enemy.flip = not enemy.flip
            end
        end
    end


    enemy.collider.on_collision_enter = 
        function(enemy, other)
            if other.collider.layer == 2 then
                enemy_hurt(enemy, other)
            end
        end

    return enemy
end

function basic_mover_enemy(x,y,hp,xp_drop,contact_damage,knockback,speed)
    local enemy = create_basic_enemy(x, y, hp, xp_drop, contact_damage,knockback)
    enemy.rigidbody.vx = speed
    enemy.collider.on_collision_enter =
        function(enemy, other)
                enemy_hurt(enemy, other)
                enemy_flip_bounds(enemy, other)
        end
    return enemy
end

function enemy_contact_bat_ghost(x,y,sp)
    local bat = sp == 69
    local enemy = basic_mover_enemy(x,y,bat and 16 or 22,bat and 3 or 4,6,4,bat and 0.7 or 0.5)
    enemy.flip = true
    add_animator(enemy)
    add_animation(enemy, 1, bat and "69,70" or "54,64",5)
end


function pulse_explosion(enemy,x,y)
    enemy.warning:warn(x,y)
    yield(15)
    region_warning(x,y,16,15):warn(x,y)
    yield(15)
    create_circle_explosion(x,y,14,5,7)
    if map_index_x == 16 then
        standard_shockwave(x,y+3,3,7)
    end
end

function enemy_shooter_crawler(x,y,sp)
    local not_elite = sp > 70
    if not not_elite and plr_stats["elite"..(map_index_x+map_index_y)] then
        return
    end
    local enemy = basic_mover_enemy(x,y+1,not_elite and 38 or 120,not_elite and 7 or 35,6,0,not_elite and 0.35 or 1.25)
    enemy.warning = generic_warning(0,0)
    enemy.flip = true
    enemy.start_x = x
    add_animator(enemy)
    add_animation(enemy, 1, not_elite and "80,81" or "65,66", 5)
    add_animation(enemy, 2, not_elite and "80,81" or "65,66", 2)
    change_animation(enemy,2)
    function enemy:update()
        if enemy.x > 128 or enemy.x < 0 then
            enemy.x = enemy.start_x
        end
    end
    enemy.move_and_shoot = 
        function()
            yield(not_elite and rand_btwn(10,100) or 50)
            while(true) do
                yield(not_elite and 75 or 50)
                local speed = enemy.rigidbody.vx
                enemy.rigidbody.vx = 0
                enemy.flip = plr.x > enemy.x
                change_animation(enemy,1)
                if not_elite then
                    double_warn(enemy, 15)
                    create_projectile(enemy.x,enemy.y,(enemy.flip and 4 or -4),0,60,3,60,6)
                else
                    pulse_explosion(enemy, enemy.x, enemy.y)
                end
                yield(not_elite and 30 or 50)
                change_animation(enemy,2)
                enemy.flip = speed > 0
                enemy.rigidbody.vx = speed
            end
        end
    enemy.custom_die = 
        function()
            coroutines["shooter"..enemy.id] = nil
            if not not_elite then
                plr_stats["elite"..(map_index_x+map_index_y)] = true
                start_coroutine(function() increase_attack_damage(true) end, "elite_slain")
            end
        end
    start_coroutine(enemy.move_and_shoot, "shooter"..enemy.id)
end

function enemy_boundary(x,y)
    local boundary = new_gameobject(x,y,-1)
    add_circle_collider(boundary, 4, 5, {})
    return boundary
end