all_game_objects = {}
num_game_objects = 0
coroutines = {}

function draw_all_gameobjects()
    for k = 1,num_game_objects do
        if all_game_objects[k].active then
            all_game_objects[k]:draw()
        end
    end
end

function update_all_gameobjects()
    for k = 1,num_game_objects do
        if all_game_objects[k].active then
            all_game_objects[k]:update()
        end
    end
end

function new_gameobject(x,y,sp,big)
    local gm = {
        x=x,
        y=y,
        spr=sp,
        active=true,
        flip=false,
        big = big
    }
    function gm:update()
        -- to be implemented by gameobjects
    end
    function gm:draw()
        if gm.big==1 then
            spr(gm.spr,gm.x-8,gm.y-8,2,2,gm.flip)
        elseif gm.big == 2 then
            sspr((gm.spr % 16) * 8,flr(gm.spr / 16) * 8,8,8,gm.x-8,gm.y-8,16,16,gm.flip)
        elseif gm.spr ~= -1 then
            spr(gm.spr,gm.x-4,gm.y-4,1,1,gm.flip)
        end
    end
    num_game_objects = num_game_objects + 1
    all_game_objects[num_game_objects] = gm
    gm.id = num_game_objects
    return gm
end

-- to run a coroutine, define a function that calls 'yield'
-- in the yield value, return how many frames to wait for.
-- then to start it call
-- start_coroutine(my_function, "some_id") and it'll just work
function start_coroutine(fcn, id)
    coroutines[id] = {}
    coroutines[id].fcn = cocreate(fcn)
    coroutines[id].tic = 0
    local status
    status, coroutines[id].tic = coresume(coroutines[id].fcn)
end

function update_coroutines()
    local status
    for id,routine in pairs(coroutines) do
        if costatus(routine.fcn) == 'dead' then
            coroutines[id] = nil
        elseif routine.tic > 0 then
            routine.tic = routine.tic - 1
        else
            status, routine.tic = coresume(routine.fcn)
        end
    end
end