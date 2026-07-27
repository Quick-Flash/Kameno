load_level,final_screen,title_screen = true,false,true
play_track(20)
function _init()
    pre_read_map()
    init_buttons()
    create_particle_pool()
end

function _update()
    snowfall()
    if final_screen then
        if get_btn_pressed(slash_btn) then
            -- reset the game
            run()
            -- uncomment this if we have weird issues related to game resets. I think the game should reset fine
            -- on the web, but if it doesn't, this is probably the culprit.
            -- final_screen,map_index_x,map_index_y,load_level,title_screen=false,80,0,true,true
        end
    elseif title_screen then
        if get_btn_pressed(5) then
            title_screen,map_index_x,map_index_y,plr_spawn_dir,load_level=false,64,32,4,true
            init_plr_stats()
        end
    end
    if load_level then
        load_level = false
        reset()
        read_map()
    else
        update_buttons()
        update_all_gameobjects()
        update_colliders()
        update_all_physics()
        update_coroutines()
        update_particles()
    end
end

function _draw()
    cls()
    draw_background()
    if final_screen then
        print("\n       thanks for playing       \n        by abhi sundu        \n\n       press c to reset       ",0,64,7)
    elseif title_screen then
        print("\n\n           olden peak           \n\n\n\n\n\n\n         by abhi sundu         \n        press x to begin        ",0,34,7)
    else
        map(map_index_x, map_index_y)
        animate_all()
        draw_all_gameobjects()
    end
    draw_particles()
    camera_fx()
end

function reset()
    all_game_objects = {}
    num_game_objects = 0
    all_col_objects = {}
    num_col_objects = 0
    all_phys_objs = {}
    num_phys_objs = 0
    coroutines = {}
    create_trail_pool()
end

-- test code