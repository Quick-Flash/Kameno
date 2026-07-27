num_particles_in_pool, num_trails_in_pool = 300, 50
function create_trail()
    local trail = new_gameobject(0,0,1)
    trail.active = false
    
    function trail:spawn(obj,x,y,lt)
        deal(trail,
            "x,y,lt,spr,flip,big,active",
            {x,y,lt,obj.spr,obj.flip,obj.big,true})
    end

    function trail:draw()
        spr(trail.spr,trail.x-4,trail.y-4,1,1,trail.flip,trail.flipy)
    end
    return trail
end

function create_trail_pool()
    trail_pool = create_pool(num_trails_in_pool,create_trail)
end

function trail_from_to(obj,x1,y1,x2,y2,num,lt)
    for k = 1,num do
        local trail = trail_pool:get_from_pool()
        trail:spawn(obj, x1+k/num*(x2-x1),y1+k/num*(y2-y1),(lt or 10)*(0.5+k/num))
    end
end

function trail_on_interval(gm, interval, lt)
    if gm.trail_interval > 0 then
        gm.trail_interval = gm.trail_interval - 1
    else
        trail_pool:get_from_pool():spawn(gm, gm.x, gm.y,lt)
        gm.trail_interval = interval
    end
end

function create_particle()
    local particle = {}
    deal(particle,"x,y,vx,vy,df,r,rf,c,lt,active",{0,0,0,0,1,0,0,0,0,false})
    return particle
end

function create_particle_pool()
    particle_pool = create_pool(num_particles_in_pool, create_particle)
end

function update_particles()
    for k = 1,num_particles_in_pool do
        local particle = particle_pool.pool[k]
        if particle.active then
            particle.vx = particle.vx * particle.df
            particle.vy = particle.vy * particle.df
            particle.r = particle.r * particle.rf
            particle.x = particle.x + particle.vx
            particle.y = particle.y + particle.vy
            particle.lt = particle.lt - 1
            if particle.lt <= 0 then
                particle.active = false
            end
        end
    end
end

function draw_particles()
    for k = 1,num_particles_in_pool do
        local particle = particle_pool.pool[k]
        if particle.active then
            circfill(particle.x, particle.y, particle.r, particle.c)
        end
    end
end

-- args are num,minspd,maxspd,df,r,rf,c,lt
function particle_burst(x,y,args,c2)
    local num,minspd,maxspd,df,r,rf,c,lt = unpack(split(args))
    c = c2 and c2 or c
    for k = 1,num do
        local particle = particle_pool:get_from_pool()
        particle.vx, particle.vy = rand_circle(minspd,maxspd)
        deal(particle,"x,y,df,r,rf,c,lt,active",{x,y,df,r,rf,c,lt,true})
    end
end

function particle_charge(x,y,num,cr,spd,r,rf,c,lt)
    for k = 1,num do
        local particle = particle_pool:get_from_pool()
        local dx, dy = rand_circle(cr/2,cr)
        particle.vx, particle.vy = clamp_vec_to_length(-dx, -dy, spd)
        deal(particle,"x,y,df,r,rf,c,lt,active",{x+dx,y+dy,1,r,rf,c,lt,true})
    end
end