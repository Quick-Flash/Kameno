function create_projectile(x,y,vx,vy,sp,r,lt,damage)
    local projectile = new_gameobject(x,y,sp)
    projectile.flip = vx < 0
    projectile.damage = damage
    add_rigidbody(projectile,vx,vy)
    add_circle_collider(projectile,r,4,{})
    projectile.lt = lt
    function projectile:update()
        projectile.lt = projectile.lt - 1
        if projectile.lt < 0 then
            projectile.active = false
        end
        if projectile.x > 128 or projectile.x < 0 or projectile.y > 128 or projectile.y < 0 then
            projectile.active = false
        end
    end
    sfx(4)
    return projectile
end

function generic_warning(x,y)
    local warning = new_gameobject(x,y,-1)
    warning.r = 10
    function warning:update()
        warning.r = warning.r - 1
        if warning.r < 0 then
            warning.active = false
        end
    end

    function warning:draw()
        circ(warning.x, warning.y, warning.r, 8)
    end
    
    function warning:warn(x,y)
        sfx(3)
        deal(warning, {"x","y","active","r"},{x,y,true,8})
    end
    warning.active = false
    return warning
end

function double_warn(enemy,time,anims)
    for k = 1,2 do
        enemy.warning:warn(enemy.x,enemy.y)
        if anims then
            change_animation(enemy, anims[k])
        end
        yield(time)
    end
end

function orbit_anchor(gm,anchor,radius,start_angle,rotate_rate)
    if not gm.angle then
        gm.angle = start_angle
    end
    gm.x = anchor.x + radius*cos(gm.angle)
    gm.y = anchor.y + radius*sin(gm.angle)
    gm.angle = gm.angle + rotate_rate
end

function standard_flash()
    flash_camera(7,5)
    sfx(8)
end