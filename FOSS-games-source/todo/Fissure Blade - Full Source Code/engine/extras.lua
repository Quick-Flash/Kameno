-- This file contains all functions that we aren't using in the current project
-- but are useful in other projects.

-- they can't simply be commented because that implicates the compressed size of the game
-- so here the are

-- mathutils stuff

-- 30 tokens, comment/uncomment if needed
function lerp_angle(current, target, dt)
    d_angle = (target - current) % 1
    if d_angle > 0.5 then
        d_angle = d_angle - 1
    end
    -- if you run into weird issues here, mod the return result by 1
    return current + d_angle * dt
end

-- 21 tokens, comment/uncomment if needed
function wrap(mi,val,ma)
    return val > ma and mi or (val < mi and ma or val)
end

function print_wavy(text, x, y)
    for k = 1,#text do
        print(sub(text,k,k), x + (k-1)*4, sin((game_time + k)/20)*3 + y, 7)
    end
end

-- TheRoboz's sprite rotation code
--97 tokens with Scaling and arbitrary size
-- note: sprite must be in the map. For now I will make sprites be in the same part of the map as the spritesheet
-- the mx and my represent the 'center' of the map tile. So if your tile is at 1,1, then you need to pass in 1.5 1.5
-- also you need 'padding' equal to the side length of the sprite (so for 8x8 sprites, you need 1 tile of padding around all sides)
function pd_rotate(x, y, rot, mx, my, w, flip, scale)
    scale = scale or 1
    w = w * scale * 4

    local cs, ss = cos(rot) * .125 / scale, sin(rot) * .125 / scale
    local sx, sy = mx + cs * -w, my + ss * -w
    local hx = flip and -w or w

    local halfw = -w
    for py = y - w, y + w do
        tline(x - hx, py, x + hx, py, sx - ss * halfw, sy + cs * halfw, cs, ss)
        halfw = halfw + 1
    end
end

snowfall_tic = 1
function snowfall()
    snowfall_tic = snowfall_tic - 1
    if snowfall_tic < 0 then
        snowfall_tic = 1
        particle_burst(rand_btwn(16,128),rand_btwn(0,16),"1,1,1,1,0.5,1,7,500,-0.5,4")
    end
end

-- alternate particle burst for snowfall / rainfall
-- args are num,minspd,maxspd,df,r,rf,c,lt,fx,fy
function particle_burst(x,y,args,c2)
    local num,minspd,maxspd,df,r,rf,c,lt,fx,fy = unpack(split(args))
    c = c2 and c2 or c
    for k = 1,num do
        local particle = particle_pool:get_from_pool()
        if fx then
            particle.vx, particle.vy = fx, fy
        else
            particle.vx, particle.vy = rand_circle(minspd,maxspd)
        end
        deal(particle,"x,y,df,r,rf,c,lt,active",{x,y,df,r,rf,c,lt,true})
    end
end

function draw_colliders()
    for k = 1,num_col_objects do
        local gm = all_col_objects[k]
        if gm.active then
            circ(gm.x, gm.y, gm.col_radius,11)
        end
    end
end