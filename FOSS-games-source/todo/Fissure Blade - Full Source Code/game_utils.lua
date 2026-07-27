all_shadows, num_shadows = {}, 0
function create_shadow(parent, size_x, size_y, offset_x, offset_y)
    local shadow = {}
    function shadow:draw()
        if parent.active then
            local x, y = parent.x+offset_x, parent.y+offset_y
            ovalfill(x-size_x/2,y-size_y/2,x+size_x/2,y+size_y/2,0)
        end
    end
    num_shadows = num_shadows + 1
    all_shadows[num_shadows] = shadow
    return shadow
end

function healthbar(obj, x, y, width, height, name)
    local hp_bar = new_gameobject(0,0,-1)
    local lag_hp = obj.current_hp
    function hp_bar:update()
        lag_hp = lerp(lag_hp, obj.current_hp, 0.2)
    end
    function hp_bar:draw()
        if obj.current_hp > 0 and bg_color == -1 and not title_screen and not plr.dying then
            camera(-x+cam_shake_x,-y+cam_shake_y)
            rectfill(-1,-height/2-1,width+1,height/2+1,0)
            rectfill(0,-height/2,width * (lag_hp / obj.max_hp),height/2,10)
            rectfill(0,-height/2, width * (obj.current_hp / obj.max_hp),height/2,8)
            if obj.num_heals then
                for k = 1,obj.max_num_heals do
                    spr(k <= obj.num_heals and 42 or 43, (k-1)*8, 6)
                end
                for k = 1,4 do
                    spr(k <= plr_stats.ammo and 83 or 84, (k-1)*8, 0)
                end
            else
                print("\^o0ff "..name, -4, -9)
            end
            camera(cam_shake_x, cam_shake_y)
        end
    end
    return hp_bar
end

function standard_particle_burst(x,y,c)
    particle_burst(x, y,"10,7,12,0.7,3,0.9,8,25",c or 8)
end

function draw_all_shadows()
    for k = 1,num_shadows do
        all_shadows[k]:draw()
    end
end

function play_track(index)
    music(index,10,7)
    music_playing = true
end

function stop_music()
    music(-1,300)
    music_playing = false
end