all_game_objects, num_game_objects, coroutines = {}, 0, {}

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
            all_game_objects[k]:update_lt()
        end
    end
end

function new_gameobject(x,y,sp,big,lt)
    local gm = {}
    deal(gm,"x,y,spr,active,flip,flipy,big,lt",{x,y,sp,true,false,false,big,lt})
    function gm:update()
    end
    function gm:update_lt()
        if gm.lt then
            gm.lt = gm.lt - 1
            if gm.lt < 0 then
                gm.active = false
            end
        end
    end
    function gm:draw()
        camera(-gm.x+cam_shake_x,-gm.y+cam_shake_y)
        if gm.big==1 then -- this is a sprite that is 16x16
            spr(gm.spr,-8,-8,2,2,gm.flip,gm.flipy)
        elseif gm.big == 2 then -- this is an 8x8 sprite that is to be drawn at 2x scale
            sspr((gm.spr % 16) * 8,flr(gm.spr / 16) * 8,8,8,-8,-8,16,16,gm.flip,gm.flipy)
        elseif gm.spr ~= -1 then -- this is just a regular sprite
            spr(gm.spr,-4,-4,1,1,gm.flip,gm.flipy)
        end
        camera(cam_shake_x, cam_shake_y)
    end
    num_game_objects = num_game_objects + 1
    all_game_objects[num_game_objects] = gm
    gm.id = num_game_objects
    return gm
end

function start_coroutine(fcn, id)
    coroutines[id] = {}
    coroutines[id].fcn = cocreate(fcn)
    coroutines[id].tic = 0
    _, coroutines[id].tic = coresume(coroutines[id].fcn)
end

function update_coroutines()
    for id,routine in pairs(coroutines) do
        if costatus(routine.fcn) == 'dead' then
            coroutines[id] = nil
        elseif routine.tic > 0 then
            routine.tic = routine.tic - 1
        else
            _, routine.tic = coresume(routine.fcn)
        end
    end
end