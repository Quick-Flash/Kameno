all_col_objects,num_col_objects,collision_map = {},0,{}

function default_collision(gm1,gm2)
end

function add_circle_collider(gm, radius, layer, layers_to_collide)
    deal(gm, "col_radius,col_layer,col_layers_to_collide,col_on_collision,col_on_collision_enter,col_on_collision_exit,col_static", {radius,layer,layers_to_collide,default_collision,default_collision,default_collision,#layers_to_collide==0})
    num_col_objects = num_col_objects + 1
    all_col_objects[num_col_objects] = gm
    collision_map[gm.id] = {}
end

function circle_circle_collision(gm1, gm2)
    if sq_dist(gm1.x, gm1.y, gm2.x, gm2.y) < (gm1.col_radius + gm2.col_radius)^2 then
        gm1.col_on_collision(gm1,gm2)
        return true
    end
    return false
end

function update_colliders()
    for k = 1,num_col_objects do
        local gm = all_col_objects[k]
        if gm.active and not gm.col_static then
            for k2 = 1,num_col_objects do
                if k2 ~= k then
                    local gm2 = all_col_objects[k2]
                    local gm_id, gm2_id = gm.id, gm2.id
                    if gm2.active then
                        if layer_is_to_be_collided_with(gm2.col_layer, gm.col_layers_to_collide) then
                            local col = circle_circle_collision(gm, gm2)
                            if col and not collision_map[gm_id][gm2_id] then
                                gm.col_on_collision_enter(gm, gm2)
                            end
                            if not col and collision_map[gm_id][gm2_id] then
                                gm.col_on_collision_exit(gm,gm2)
                            end
                            collision_map[gm_id][gm2_id] = col
                        end
                    elseif not gm2.active and collision_map[gm_id][gm2_id] then
                        gm.col_on_collision_exit(gm,gm2)
                        collision_map[gm_id][gm2_id] = false
                    end
                end
            end
        end
    end
end

function layer_is_to_be_collided_with(layer, layers_to_collide)
    for k = 1,#layers_to_collide do
        if layer == layers_to_collide[k] then
            return true
        end
    end
    return false
end