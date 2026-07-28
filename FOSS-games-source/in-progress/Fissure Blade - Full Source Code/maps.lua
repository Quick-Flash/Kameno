map_x, map_y = 0, 48
map_map = {}
deal(map_map, "25,43,44,103,60,61,62,63",{ape_boss,create_npc,wizard_boss,checkpoint,sword_boss_phase1,final_boss_transition_cutscene,sword_boss_phase2,ending_cutscene})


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

function is_top_layer(map_spr)
    return map_spr >= 103 and map_spr <= 107
end

function pre_read_map()
    for x = 0,127 do
        for y = 0,63 do
            map_spr = mget(x, y)
            if map_map[map_spr] or map_spr > 118 or is_top_layer(map_spr) then
                cache_map_obj(x, y, map_spr)
                local map_fill_tile = 116
                if x >= 48 and x <= 80 then
                    map_fill_tile = 114
                elseif x > 80 then
                    map_fill_tile = 102
                end
                mset(x, y, map_fill_tile)
            end
        end
    end
end

function read_map()
    if not ending then
        create_player(plr_stats.entry_x, plr_stats.entry_y)
    end
    if not music_playing then
        play_track(24)
    end
    for x = 0,15 do
        for y = 0,15 do
            local tx, ty = map_x + x, map_y + y
            local map_spr = get_from_cache(tx, ty)
            local gx, gy = x*8+4,y*8+4
            if map_map[map_spr] then
                map_map[map_spr](gx, gy)
            elseif map_spr > 118 or is_top_layer then
                local gm = new_gameobject(gx, gy, map_spr)
                if map_spr > 118 then
                    create_enemy_bodyblock(gm, 6, -2)
                end
            end
        end
    end
    plr:post_create()
end