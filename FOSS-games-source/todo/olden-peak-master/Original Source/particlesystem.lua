num_particles_in_pool = 300
num_trails_in_pool = 30

function create_trail()
    local trail = new_gameobject(0,0,1)
    function trail:update()
        trail.lt = trail.lt - 1
        if trail.lt < 0 then
            trail.active = false
        end
    end
    trail.active = false
    
    function trail:spawn(obj,x,y,lt)
        deal(trail,
            {"x","y","lt","spr","flip","big","active"},
            {x,y,lt,obj.spr,obj.flip,obj.big,true})
    end
    return trail
end

function create_trail_pool()
    trail_pool = create_pool(num_trails_in_pool,create_trail)
end

function trail_from_to(obj,x1,y1,x2,y2,num,lt)
    for k = 1,num do
        local trail = trail_pool:get_from_pool()
        trail:spawn(obj, x1+k/num*(x2-x1),y1+k/num*(y2-y1),lt*(0.5+k/num))
    end
end

function create_particle()
    local particle = {
        x=0,
        y=0,
        vx=0,
        vy=0,
        df=1,
        r=0,
        rf = 0,
        c=0,
        lt=0,
        active=false
    }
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

function particle_burst(x,y,num,minspd,maxspd,df,r,rf,c,lt,snow)
    for k = 1,num do
        local particle = particle_pool:get_from_pool()
        particle.vx, particle.vy = rand_circle(minspd,maxspd)
        if snow then
            particle.vx,particle.vy = 0,0.3
        end
        deal(particle,{"x","y","df","r","rf","c","lt","active"},{x,y,df,r,rf,c,lt,true})
    end
end

function particle_charge(x,y,num,cr,spd,r,rf,c,lt)
    for k = 1,num do
        local particle = particle_pool:get_from_pool()
        local dx, dy = rand_circle(cr/2,cr)
        particle.vx, particle.vy = clamp_vec_to_length(-dx, -dy, spd)
        deal(particle,{"x","y","df","r","rf","c","lt","active"},{x+dx,y+dy,1,r,rf,c,lt,true})
    end
end