function rand_btwn(low, high)
    return low + rnd(high - low)
end

function lerp(current, target, dt)
    return current + (target - current) * dt
end

function sq_dist(x1,y1,x2,y2)
    return (x1-x2)^2 + (y1-y2)^2
end

function rand_circle(min_radius, max_radius)
    local radius, angle = rand_btwn(min_radius, max_radius), rnd(1)
    x, y = radius * cos(angle), radius * sin(angle)
    return x,y
end

function clamp_vec_to_length(x, y, targetLength)
    local magnitude = sqrt(x^2 + y^2)
    x, y = x / magnitude, y / magnitude
    return x*targetLength, y*targetLength
end


function deal(obj,props,values)
    props = split(props)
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

function die_on_exit(obj)
    if obj.x < 0 or obj.x > 128 or obj.y < 0 or obj.y > 128 then
        obj:die(obj.x, obj.y)
    end
end