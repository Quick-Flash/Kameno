game_time,freeze_time,bg_color,load_level,title_screen,current_boss = 0,0,-1,true,true,{x=64,y=0}
palt(15, true)
palt(0,false)
difficulty = "normal"
function change_difficulty(lr)
    difficulty = difficulty == "normal" and "easy" or "normal"
    menuitem(1, difficulty .. " mode", change_difficulty)
    return true
end
menuitem(1, difficulty .. " mode", change_difficulty)
function _init()
    init_buttons()
    create_particle_pool()
    create_trail_pool()
    create_enemy_attack_pools()
    reset_plr_stats()
    pre_read_map()
end

function _update()
    if freeze_time > 0 then
        freeze_time = freeze_time - 1
    else
        if load_level then
            load_level = false
            reset()
            read_map()
        else
            if ending then
                ending:update()
            end
            update_buttons()
            if title_screen then
                if get_btn_pressed(5) then
                    title_screen,map_x,map_y,load_level = false,0,48,true
                end
            else
                update_all_gameobjects()
                update_colliders()
                update_all_physics()
                update_coroutines()
                update_particles()
                animate_all()
            end
        end
        game_time = game_time + 1
    end
end

function _draw()
    cls(0)
    camera(cam_shake_x,cam_shake_y)
    main_draw()
    if ending then
        ending:draw()
    end
    if map_x == 0 and map_y == 48 and not title_screen then
        print("\^o0ff ".."                 tap x-slash\n                 hold x-shoot\n                 requires ammo\ntap z-dash\nhold z-heal", 4, 24, 7)
    end
    camera_fx()
end

function main_draw()
    map(map_x, map_y)
    if bg_color ~= -1 then
        cls(bg_color)
    end
    draw_all_shadows()
    draw_all_gameobjects()
    draw_particles()
    if title_screen then
        print("\^o0ff ".."\n\n         fissure blade         \n\n\n\n\n\n\n         by abhi sundu         \n        press x to begin        ",0,34,7)
    end
end

function reset()
    exp_circle_id = 0
    all_game_objects,num_game_objects,all_col_objects,num_col_objects,all_phys_objs,num_phys_objs,all_shadows,num_shadows,coroutines,game_time,bg_color = {},0,{},0,{},0,{},0,{},0,-1
    create_trail_pool()
    create_enemy_attack_pools()
end