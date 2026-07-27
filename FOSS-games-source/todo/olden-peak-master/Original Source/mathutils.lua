function rand_btwn(low, high)
    return low + rnd(high - low)
end

function rand_circle(min_radius, max_radius)
    local radius = rand_btwn(min_radius, max_radius)
    local angle = rnd(1)
    x = radius * cos(angle)
    y = radius * sin(angle)
    return x,y
end

function clamp_vec_to_length(x, y, targetLength)
    local magnitude = sqrt(x^2 + y^2)
    x = x / magnitude
    y = y / magnitude
    return x*targetLength, y*targetLength
end

-- assign properties to objects to avoid over-using dot indexing and equals signs
-- this function is for token saving
function deal(obj,props,values)
    for k=1,#props do
        obj[props[k]]=values[k]
    end
end

function create_pool(poolsize, fcn)
    local poolobj = {
        size = poolsize,
        pool = {}
    }
    for k = 1,poolsize do
        poolobj.pool[k] = fcn()
    end
    function poolobj:get_from_pool()
        local obj
        for k = 1,poolobj.size do
            obj = poolobj.pool[k]
            if not obj.active then
                break
            end
        end
        return obj
    end
    return poolobj
end