all_phys_objs, num_phys_objs = {}, 0

-- flag 1 is solid for any reason
-- flag 1 + 2 is water, so flag==3 means solid water
function map_collision(x, y, flag)
    local map_x, map_y = map_x + flr(x / 8), map_y + flr(y / 8)
    local map_ind = mget(map_x, map_y)
    return fget(map_ind, flag), fget(map_ind)
end

-- physics adds the fields vx, vy, ax, ay to the input rigidbody
-- we no longer create a new table because it costs too many tokens
function add_rigidbody(gm, initial_vx, initial_vy)
    deal(gm, "vx,vy,collide_with_map", {initial_vx or 0, initial_vy or 0, false})
    num_phys_objs = num_phys_objs + 1
    all_phys_objs[num_phys_objs] = gm
end

function update_physics(gm)
    if gm.collide_with_map then
        local remainder_x,remainder_y = gm.vx,gm.vy
        local dx, dy = sgn(remainder_x), sgn(remainder_y)
        local size = gm.col_radius + 1

        while remainder_x ~= 0 do
            local hit_top_side, top_side_flag = map_collision(gm.x + size*dx, gm.y)
            local hit_bottom_side, bottom_side_flag = map_collision(gm.x + size*dx, gm.y + size-1)
            if (hit_top_side or hit_bottom_side) and not ((top_side_flag == 3 or bottom_side_flag == 3) and (gm.can_enter_water or gm.in_water)) then
                remainder_x = 0
                break
            else
                if abs(remainder_x) < 1 then
                    dx = remainder_x
                end
                gm.x = gm.x + dx
                remainder_x = remainder_x - dx
            end
        end
        local y_size = dy < 0 and (size - 2) or (size + 2)
        while remainder_y ~= 0 do
            -- was gm.x+2 or -2 before
            local hit_left_vert, left_vert_flag = map_collision(gm.x, gm.y + y_size*dy)
            local hit_right_vert, right_vert_flag = map_collision(gm.x, gm.y + y_size*dy)
            if (hit_left_vert or hit_right_vert) and not ((left_vert_flag == 3 or right_vert_flag == 3) and (gm.can_enter_water or gm.in_water)) then
                remainder_y = 0
                break
            else
                if abs(remainder_y) < 1 then
                    dy = remainder_y
                end
                gm.y = gm.y + dy
                remainder_y = remainder_y - dy
            end
        end
    else
        gm.x,gm.y = gm.x + gm.vx,gm.y + gm.vy
    end
end

function update_all_physics()
    for k = 1,num_phys_objs do
        if all_phys_objs[k].active then
            update_physics(all_phys_objs[k])
        end
    end
end