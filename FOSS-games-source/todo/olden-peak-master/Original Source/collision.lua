all_col_objects,num_col_objects,collision_map = {},0,{}

-- layers
-- 1 is player
-- 2 is player attack
-- 3 is enemy
-- 4 is hurter
-- 5 is enemy_boundary
-- 6 is checkpoint

function default_collision(gm1,gm2)
    -- no op, to be used for all collision methods
end

function add_circle_collider(gm, radius, layer, layers_to_collide)
    local col = {
        radius = radius,
        layer = layer,
        layers_to_collide = layers_to_collide,
        on_collision = default_collision,
        on_collision_enter = default_collision,
        on_collision_exit = default_collision,
        static=#layers_to_collide==0
    }
    gm.collider = col
    num_col_objects = num_col_objects + 1
    all_col_objects[num_col_objects] = gm
    collision_map[gm.id] = {}
end

function circle_circle_collision(gm1, gm2)
    if (abs((gm2.x-gm1.x)^2) + abs((gm2.y-gm1.y)^2)) < (gm1.collider.radius + gm2.collider.radius)^2 then
        gm1.collider.on_collision(gm1,gm2)
        return true
    end
    return false
end

function update_colliders()
    -- iterate over all objects
    for k = 1,num_col_objects do
        local gm = all_col_objects[k]
        if gm.active and not gm.collider.static then -- avoid running collision for objects with no layers to collide
            -- iterate over all other objects
            for k2 = 1,num_col_objects do
                if k2 ~= k then -- prevent this object from colliding with itself
                    local gm2 = all_col_objects[k2]
                    if gm2.active then
                        -- check if this second object is in a colliding layer
                        if layer_is_to_be_collided_with(gm2.collider.layer, gm.collider.layers_to_collide) then
                            local col = circle_circle_collision(gm, gm2)
                            
                            -- collision occurred for the first time this frame
                            if col and not collision_map[gm.id][gm2.id] then
                                gm.collider.on_collision_enter(gm, gm2)
                            end
                            if not col and collision_map[gm.id][gm2.id] then
                                gm.collider.on_collision_exit(gm,gm2)
                            end
                            collision_map[gm.id][gm2.id] = col
                        end
                    elseif not gm2.active and collision_map[gm.id][gm2.id] then -- also detect going inactive as exiting
                        gm.collider.on_collision_exit(gm,gm2)
                        collision_map[gm.id][gm2.id] = false
                    end
                end
            end
        end
    end
end

-- 28 tokens, comment this out if we dont need it
-- function draw_colliders()
--     for k = 1,num_col_objects do
--         local gm = all_col_objects[k]
--         if gm.active then
--             circ(gm.x, gm.y, gm.collider.radius,11)
--         end
--     end
-- end

function layer_is_to_be_collided_with(layer, layers_to_collide)
    for k = 1,#layers_to_collide do
        if layer == layers_to_collide[k] then
            return true
        end
    end
    return false
end