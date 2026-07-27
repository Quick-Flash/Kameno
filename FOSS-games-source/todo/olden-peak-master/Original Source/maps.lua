map_index_x = 80
map_index_y = 0

-- put all 'map' entities in here
map_map = {
    [11]=spawn_player,
    [12]=spawn_player,
    [13]=spawn_player,
    [14]=spawn_player,
    [15]=enemy_boundary,
    [28]=bull_boss,
    [34]=ending_cutscene,   
    [54]=enemy_contact_bat_ghost,
    [65]=enemy_shooter_crawler,
    [69]=enemy_contact_bat_ghost,
    [80]=enemy_shooter_crawler,
    [103]=wizard_boss,
    [109]=tutorial,
    [116]=spawn_player,
    [118]=final_boss_phase1,
    [119]=final_boss_phase2
}
-- cache objects that we've mapped so that when we remove them with mset, we can still remember them.
map_cache = {}

function cache_map_obj(x,y,map_spr)
    if not map_cache[x] then
        map_cache[x] = {}
    end
    if not map_cache[x][y] then
        map_cache[x][y] = {}
    end
    map_cache[x][y] = map_spr
end

function get_from_cache(x,y)
    if not map_cache[x] or not map_cache[x][y] then
        return -1
    end
    return map_cache[x][y]
end


function draw_background()
    cls(1)
    -- moon
    circfill(64,38,24,7)
    rectfill(-20,56,128,148,0)
    -- curvy mountains
    for k = 0,6 do
        circfill(14+k*24,56,16,0)
    end
    circfill(34,44,16,0)
    circfill(80,44,16,0)
end

snowfall_tic = 8
function snowfall()
    snowfall_tic = snowfall_tic - 1
    if snowfall_tic < 0 then
        snowfall_tic = 8
        particle_burst(rand_btwn(0,128),rand_btwn(0,32),1,1,1,1,rnd(),1,7,300,true)
    end
end

-- iterate over the whole map and cache all dynamic objects in memory, replacing their map tile with 0
function pre_read_map()
    for x = 0,127 do
        for y = 0,63 do
            map_spr = mget(x, y)
            if map_map[map_spr] then
                cache_map_obj(x, y, map_spr)
                mset(x, y, 0)
            end
        end
    end
end

-- iterates over all tiles in the current room, spawning any dynamic objects if necessary
function read_map()
    for x = 0,15 do
        for y = 0,15 do
            local tx, ty = map_index_x + x, map_index_y + y
            local map_spr = get_from_cache(tx, ty)
            if map_map[map_spr] then
                map_map[map_spr](x*8+4,y*8+4, map_spr)
            end
        end
    end
end

music_playing = false
function play_track(index)
    music(index,10,3) -- reserve channels 0 and 1 for music
    music_playing = true
end

function stop_music()
    music(-1)
    music_playing = false
end