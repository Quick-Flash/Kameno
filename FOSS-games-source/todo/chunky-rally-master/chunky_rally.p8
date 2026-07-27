
--cHUNKY rALLY pico-8 VERSION
--BY TAXICOMICS
--init
function _init()
poke(0x5f34,0x2)
music(0,0,7)
my_pal()
cartdata("chunky_rally")
scan_map()
load_game()
--draw_function=draw_title
--update_function=print
--boot_timer=time()+3
init_menu()
--start_race(1,"pinter")
end

-->8
--draw
function _draw()
    draw_function()
end

function draw_game()
    cls(3)
    player_camera()
    map()
    render_particles()
    draw_player()
        for i in all(trees) do
                draw_tree(i.x,i.y,i.size,i.height)
        end
--    draw_objects()
    draw_race()
--    --draw rain
--    for i=1,20 do
--        local pos_x=rnd(127)
--        local pos_y=rnd(127)
--        line(pos_x,pos_y,pos_x-2,pos_y-2,1)
--    end
    draw_hud()
end
-->8
--update
function _update60()
--    update_game()
--    update_menu()
    update_function()
    cpu_usage=stat(1)
end
-->8
--helper
function my_pal()
palt(0,false)
palt(14,true)
end

function get_bars(progress)
    local str=""
    for i=1,5 do
        if progress*5>=i then
            str=str.."\16"
        else
            str=str.."_"
        end
    end
    return str
end

function fade(progress)
    for xx=0,15 do
        for yy=0,15 do
            circfill(xx*8+4,yy*8+4,8*(1-progress)+sin((yy)/15),0)
        end
    end
end

--modified from theroboz - thank you!
function rspr(my_spr,x,y,my_rot,my_scale)
        local scale=my_scale or 1
        local my_flip=false
  local rot=my_rot
  local w=1
        local mx,my=127.5,.5
        mset(mx,my,my_spr)
  scale=scale or 1
  w*=scale*4
  local cs, ss = cos(rot)*.125/scale,sin(rot)*.125/scale
  local sx, sy = mx+cs*-w, my+ss*-w
  local hx = my_flip and -w or w

  local halfw = -w
  for py=y-w, y+w do
    tline(x-hx, py, x+hx, py, sx-ss*halfw, sy+cs*halfw, cs, ss)
    halfw+=1
  end
end


--table copy by jon ericsson
function deepcopy(orig)
    local orig_type = type(orig)
    local copy
    if orig_type == 'table' then
        copy = {}
        for orig_key, orig_value in next, orig, nil do
            copy[deepcopy(orig_key)] = deepcopy(orig_value)
        end
        setmetatable(copy, deepcopy(getmetatable(orig)))
    else -- number, string, boolean, etc
        copy = orig
    end
    return copy
end

function printm(t,y,c,screen_width,x_offset)
local screen_width=screen_width or 128
local text_length=print(t,0,-123123)
print(t,(screen_width/2)-text_length/2+(x_offset or 0),y,(c or 7))
end

--this takes a non string seconds variable and returns a string. so 183 seconds returns "00:03:03"
function prog_print(text,x,y,progress,color1,color2)
    local length=print(text,0,-1000,color2)
    print(text,x,y,color2)

    clip(x+(length*progress),y,480,270)
    print(text,x,y,color1)
    clip(x+(length*progress),y,1,7)
        print(text,x,y,7)
    clip()
end

function dist(x1,y1,x2,y2)
return abs(x1-x2)+abs(y1-y2)
end

function spr_frames(frames,x,y,speed,flip_x_bool,flip_y_bool)
    local nr_of_frames=#frames
    local this_frame=flr((time()*speed)%nr_of_frames)+1
    spr(frames[this_frame],x,y,flip_x_bool,flip_y_bool)
end

function col(x,y,user_corners,flag)
    local corners=user_corners or {{2,2},{14,2},{14,14},{2,14}}
    for i in all(corners) do
        local tile=mget((x+i[1])/8,(y+i[2])/8)
        if fget(tile,6) then
                mset((x+i[1])/8,(y+i[2])/8,2)
                if tile==99 then
                    current_race.start_time-=crash_penalty_time
                    new_particle(x,y,0,-3,1,"\f8-"..crash_penalty_time,3)
                end
            for j=1,15 do
                new_particle(x+i[1],y+i[2],(rnd(2)-1)*1.5,(-rnd(2)+1)*1.5,.1+rnd(.5),rnd({-85,-86,-70,-71}),3)
            end
        end
        if fget(tile,flag or 0 or 6) then
            return atan2(x-i[1],y-i[2])
        end
    end
    return false
end

function sec_to_string(seconds)
    local millisecs=seconds%1
    millisecs*=1000
    millisecs=flr(millisecs/10)
    if millisecs<10 then
        millisecs=tostr("0"..millisecs)
    end
    local minutes=flr(seconds/60)
    minutes=minutes%60
    local seconds=flr(seconds%60)
    if seconds<10 then
        seconds=tostr("0"..seconds)
    end
    if minutes<10 then
        minutes=tostr("0"..minutes)
    end
    return minutes..":"..seconds.."'"..millisecs
end

function draw_tree(x,y,size,height)
    if (x>player.cx-8 and y>player.cy-8) and x<player.cx+136 and y<player.cy+136 then
        local tree_height=height
        local distance,offset=0,0
        local distance=(dist(x,y,(player.cx+64),player.cy+64)/25)
        local offset=atan2(x-(player.cx+64),y-(player.cy+64))

        local offset_x=cos(offset)*distance
        local offset_y=sin(offset)*distance
        circfill(x,y,5,2)
        for i=1,tree_height do
            local my_col=2
            local my_rad=5
            local pos_x=x+offset_x*i-4
            local pos_y=y+offset_y*i-4
            if i==tree_height then
--                my_rad=15
--                my_col=11
                sspr(8,48,16,16,pos_x-size/3,pos_y-size/3,size,size)
--                sspr(8,48,16,16,pos_x-8,pos_y-8,32,32)
--                spr(97,pos_x-8,pos_y-8,2,2)
            else
--                spr(96,pos_x,pos_y)
            circfill(x+offset_x*i,y+offset_y*i,my_rad-i,my_col)
            end
        end

    end
end

function add_tree(x,y)
    local t={height=ceil(rnd(3))+1,x=x*8+4,y=y*8+2,size=16+rnd(tree_size_variety_range)}
    add(trees,t)
end

function stack_spr(stack,x,y,angle,scale)
    local counter=0
    for i in all(stack) do
        rspr(i,x,y-counter,angle,scale or 1)
        counter+=1
    end
end
-->8
--player
function unlock_levels()
    for i=1,#race_db do
        local time_to_check=save.times[race_db[i].save_data_id]
        if i<#race_db and time_to_check<race_db[i].times.bronze and time_to_check!=0 then
            race_db[i+1].unlocked=true
        end
    end
end

function save_game()
    --save all the slots for races
    for i=1,#race_db do
        dset(i,save.times[i])
    end
    unlock_levels()
    is_not_first_rodeo=save.times[1]!=0
end

function load_game()
    for k,_ in pairs(car_db) do
        add(save.cars,k)
    end
    for i=1,#race_db do
        add(save.times,dget(i))
    end
    is_not_first_rodeo=save.times[1]!=0
    if is_not_first_rodeo then
        show_tutorial=false
    end
    unlock_levels()
end

function new_player(which_car)
    player={
        car=which_car,
        angle=-.25,
        heading=-.25,
        crash_sfx_timer=0,
        x=64,
        y=64,
        cx=0,cy=0,
        speed=0,
        col_box=car_db[which_car].col_box,
        respawn_timer=0,
        check_engine_light=0,
    }
    player.cx=player.x-64
    player.cy=player.y-64
end

function draw_player()
    draw_car(player)
end

function player_camera()
    --camera controls
    local map_x_size=128*8
    local map_y_size=128*8
    local deadzone = .8
    if current_race.state!="finished" then
        local focus_x=flr(player.x+.5)+sin(player.angle)*(player.speed*camera_look_ahead_multiplier)
        local focus_y=flr(player.y+.5)+cos(player.angle)*(player.speed*camera_look_ahead_multiplier)
        local target_cx = mid(0, focus_x - window_size.x/2, map_x_size*16 - window_size.x)
        local target_cy = mid(0, focus_y - window_size.y/2, map_y_size*16 - window_size.y)
        if (abs(target_cx-player.cx)>deadzone)player.cx += (target_cx - player.cx) * camera_easing_factor
        if (abs(target_cy-player.cy)>deadzone)player.cy += (target_cy - player.cy) * camera_easing_factor
    end
    camera(player.cx,player.cy)
end

function update_player()
    update_car(player)
--    if btn(restart_btn) and current_race.state=="running" then
--        if player.respawn_timer==0 then
--            player.respawn_timer=time()+respawn_timer_cd
--        elseif time()>player.respawn_timer then
--            restart_race()
--        end
--    else
--        player.respawn_timer=0
--    end
    if current_race.state=="finished" then
        if  btnp(handbrake_btn) then
            if time()>end_reveal_timer-end_reveal_timer_cd*.1 then
                init_menu()
                menu.choice="race"
                redraw_race_choice=true
                menu.fade_in_timer=time()-.1
                --save_game()
            end
        elseif btnp(accelerate_btn) then
            if(time()>end_reveal_timer-end_reveal_timer_cd*.1)restart_race()
        end
    end
end

function get_player_unstuck()
 for x=-9,9 do
     for y=-9,9 do
         if col(player.x+x,player.y-y,player.col_box) then
             player.x=player.x+x
             player.y=player.y+y
         end
         return
     end
 end
end

function draw_hud()
camera()
local text_preface="\^o0ff\fo"
local text_preface_big="\^o0ff\fo\^w\^t"
--respawn button
if current_race.state=="countdown" then
    local remaining=flr((current_race.countdown-time())+1)
    printm(text_preface_big..remaining,60,8)
--what to display after a race
elseif current_race.state=="finished" then
    draw_game_over_screen()
else
    local start_y=window_size.y-7
    --display speed
    local speed=player.speed/5
    local length=print(text_preface..abs(flr(speed*hud_speed_5_equals)).."kM/h",0,-1000)
    print(text_preface..abs(flr(speed*hud_speed_5_equals)).."kM/h",window_size.x-length,start_y,7)
    --display laps
    print(text_preface.."lAP "..current_race.lap.."/"..current_race.total_laps,2,start_y,7)
--    spr(gui_numbers[current_race.lap+1],34,start_y)
--    spr(gui_numbers[race_db[current_race.name].laps+1],54,start_y)
    --show time left
    printm(text_preface_big..sec_to_string(time()-current_race.start_time),0,7)
    local time_left=current_race.time_to_beat-(time()-current_race.start_time)
    local time_left_pos_y=12

    if time_left>0 then
        printm("\^o0ff\f3-"..sec_to_string(time_left),time_left_pos_y)
    else
        time_left=(time()-current_race.start_time)-current_race.time_to_beat
        printm("\^o0ff\f8+"..sec_to_string(time_left),time_left_pos_y)
    end

end
--show controls
--    print("cpu usage: "..(stat(1)*100).."%",2,121,8)
    if(show_tutorial and current_race.state!="finished")printm("\^o0ff❎ to drift 🅾️ to accelerate",110)
end
-->8
--cars

car_db={
    pinter={
        sprites={69,64,65,66,67,68},
        scale=2,
        engine="electric",
        acceleration=.4,--1=the quickest,0=doesn't move
        max_speed=1.6,--4==160km/h  3==120km/h  2==80km/h 1==40km/h
        break_mulitplier=.95,--.99 slowest break, .1=fastest break(way too hard)
        difficulty=.3,--1=very,0=not
        turn_speed=.9,--how quickly the car turns(1=very quick,.5=average)
        grip=.4,--1 is good grip, .1 is very very low grip(like on ice)
        col_box={{0,-8},{-4,-5},{4,-5},{-4,0},{4,0},{-4,8},{4,8},{0,8}},
    },
    cabrio={
        sprites={69,64,72,73,74},
        scale=2,
        engine="electric",
        acceleration=.5,--1=the quickest,0=doesn't move
        max_speed=1.8,--4==160km/h  3==120km/h  2==80km/h 1==40km/h
        break_mulitplier=.95,--.99 slowest break, .1=fastest break(way too hard)
        difficulty=.5,--1=very,0=not
        turn_speed=.9,--how quickly the car turns(1=very quick,.5=average)
        grip=.4,--1 is good grip, .1 is very very low grip(like on ice)
        col_box={{0,-8},{-2,-5},{2,-5},{-4,0},{4,0},{-4,8},{4,8},{0,8}},
    },
    scooby={
        sprites={69,64,88,89,90,91},
        scale=2,
        engine="electric",
        acceleration=.5,--1=the quickest,0=doesn't move
        max_speed=2,--4==160km/h  3==120km/h  2==80km/h 1==40km/h
        break_mulitplier=.95,--.99 slowest break, .1=fastest break(way too hard)
        turn_speed=.9,--how quickly the car turns(1=very quick,.5=average)
        difficulty=.8,--1=very,0=not
        grip=.4,--1 is good grip, .1 is very very low grip(like on ice)
        col_box={{0,-8},{-2,-5},{2,-5},{-4,0},{4,0},{-4,8},{4,8},{0,8}},
    },
--    tadpole={
--        sprites={81,82,83},
--        scale=1,
--        engine="electric",
--        acceleration=1,--1=the quickest,0=doesn't move
--        max_speed=2.2,--4==160km/h  3==120km/h  2==80km/h 1==40km/h
--        break_mulitplier=.95,--.99 slowest break, .1=fastest break(way too hard)
--        turn_speed=.9,--how quickly the car turns(1=very quick,.5=average)
--        difficulty=1,--1=very,0=not
--        grip=.5,--1 is good grip, .1 is very very low grip(like on ice)
--        col_box={{0,-8},{-.3,-3},{.3,-3},{-.5,8},{.5,8},{0,8}},
--    },
    motorbike={
        sprites={115,115,110,126},
        scale=1,
        engine="electric",
        acceleration=1,--1=the quickest,0=doesn't move
        max_speed=2.2,--4==160km/h  3==120km/h  2==80km/h 1==40km/h
        break_mulitplier=.95,--.99 slowest break, .1=fastest break(way too hard)
        turn_speed=.9,--how quickly the car turns(1=very quick,.5=average)
        difficulty=1,--1=very,0=not
        grip=.5,--1 is good grip, .1 is very very low grip(like on ice)
        col_box={{0,-8},{-.3,-3},{.3,-3},{-.5,8},{.5,8},{0,8}},
    },
}

function draw_car(who)
        local sprites=car_db[who.car].sprites
        --hinder cobblestoning
        local pos_x=flr(who.x+.5)
        local pos_y=flr(who.y+.5)
        stack_spr(sprites,pos_x,pos_y,who.heading+.25,car_db[who.car].scale)
end


function update_car(who)
    local car=car_db[who.car]
    --play appropriate motor sound
    local progress=abs(player.speed/car.max_speed)
    local this_motor_sfx=flr(progress*#motor_sfx[car_db[player.car].engine])+1
    sfx(motor_sfx[car_db[player.car].engine][this_motor_sfx])
    --calculate it's collision box
    player.col_box=get_rotated_collision_box(player)
    --check for collision
    local vec_x=sin(who.angle)*who.speed
    local vec_y=cos(who.angle)*who.speed
    try_move_or_collide(who,vec_x,0)
    try_move_or_collide(who,0,vec_y)
--    try_move_or_collide(who,vec_x,vec_y)
    --check tile below
    local tile_x=flr(player.x/8)
    local tile_y=flr(player.y/8)
    local tile_below=mget(tile_x,tile_y)

    local offset_x=sin(who.heading)*7
    local offset_y=cos(who.heading)*7
    --handle the drifting
    if abs(who.heading-who.angle)>drift_threshold and who.speed>drift_speed_threshold then
            local tire_nr=2
            new_skids(player.x+player.col_box[tire_nr][1],player.y+player.col_box[tire_nr][2])
            new_skids(player.x+player.col_box[tire_nr+1][1],player.y+player.col_box[tire_nr+1][2])
        if rnd(1)<.25 and abs(who.heading-who.angle)>drift_big_threshold then
            sfx(drift_sfx)
            --add smoke particles
            local tire_nr=2
            add_smoke(player.x+player.col_box[tire_nr+1][1],player.y+player.col_box[tire_nr+1][2],-sin(who.heading)/3,-cos(who.heading)/3)
            add_smoke(player.x+player.col_box[tire_nr][1],player.y+player.col_box[tire_nr][2],-sin(who.heading)/3,-cos(who.heading)/3)
        end
--        add_skids(who)
    end
    --acceleration
    if current_race.state=="running" then
        if btn(accelerate_btn) or btn(⬆️) or (btn(handbrake_btn) and who.speed<handbrake_realbreak_threshold)then
            local my_acceleration=(car.acceleration*max_acceleration)
            if btn(accelerate_btn) or btn(⬆️) then
                who.speed=min(who.speed+my_acceleration*(1-(player.speed/car.max_speed)),car.max_speed)
            elseif btn(handbrake_btn) and who.speed<handbrake_realbreak_threshold then
                if who.speed>reverse_threshold then
                who.speed=max(who.speed-who.speed/30,-max_revers_speed)
                else
                who.speed=max(who.speed-my_acceleration/2,-max_revers_speed)
                end
            end
            if my_acceleration>acceleration_smoke_threshold and rnd(1)<.25 and player.speed<acceleration_smoke_speed_threshold then
--save the tire position for skids
                    local tire_nr=2
                    new_skids(player.x+player.col_box[tire_nr][1],player.y+player.col_box[tire_nr][2])
                    new_skids(player.x+player.col_box[tire_nr+1][1],player.y+player.col_box[tire_nr+1][2])
            end
        else
            who.speed*=drag_when_not_accelerating
        end
        --breaking
        if (btn(handbrake_btn) and who.speed>reverse_threshold and who.speed<handbrake_realbreak_threshold)then
            who.speed*=car.break_mulitplier
            --save the tire position for skids
            local tire_nr=2
            new_skids(player.x+player.col_box[tire_nr][1],player.y+player.col_box[tire_nr][2])
            new_skids(player.x+player.col_box[tire_nr+1][1],player.y+player.col_box[tire_nr+1][2])
        end
        --handbrake enhances steering
        local handbranke_turn_multiplier=1
        if btn(handbrake_btn) then
            who.speed*=handbrake_brake_multiplier
            handbranke_turn_multiplier=handbrake_steer_multiplier
            if btn(accelerate_btn) then
                if rnd(1)<.2 then
                        local tire_nr=2
                        add_smoke(player.x+player.col_box[tire_nr+1][1],player.y+player.col_box[tire_nr+1][2],-sin(who.heading)/3,-cos(who.heading)/3)
                        add_smoke(player.x+player.col_box[tire_nr][1],player.y+player.col_box[tire_nr][2],-sin(who.heading)/3,-cos(who.heading)/3)
                    sfx(drift_sfx)
                end
            end
        end
        --steering
        local force=0
        if btn(⬅️) or btn(➡️) then
            if btn(⬅️) then
                force=255
            else
                force=-255
            end
        end
        local my_turn_impulse=(max_turn_impulse*car.turn_speed)*(force/256)
        local steer_impulse=(my_turn_impulse*who.speed)*handbranke_turn_multiplier
        local test_heading=who.heading-steer_impulse
        local test_box=get_rotated_collision_box(player,test_heading)
        local test2_heading=who.heading-steer_impulse-steer_impulse
        local test2_box=get_rotated_collision_box(player,test2_heading)
        if abs(who.speed)>low_speed_steer_gate and not col(who.x,who.y,test_box) then
            who.heading-=steer_impulse
            if who.speed<low_speed_steer_enhancement_threshold and not col(who.x,who.y,test2_box) then
                who.heading-=steer_impulse
            end
        end
    end--end of race state check
    --convert heading to angle
    if who.heading!=who.angle then
        local difference=who.heading-who.angle
        local turning_effect=((heading_easing_value * car.grip))-- /min(2,who.speed))
        who.angle+=difference*turning_effect
    end
end

function try_move_or_collide(who,vector_x,vector_y)
    local collision=col(who.x+vector_x,who.y+vector_y,player.col_box)
    if not collision then
        --if no collision occured just move them where they want to go
        who.x+=vector_x
        who.y+=vector_y
        player.check_engine_light=0
    else
        --shall we play the crash sound?
        if who.crash_sfx_timer==0 or time()>who.crash_sfx_timer then
            sfx(crash_sfx)
            who.crash_sfx_timer=time()+crash_sfx_timer_cd
        end

        --if a collision occured reduce their speed
        who.speed*=collision_speed_influence
        if player.check_engine_light==0 then
            player.check_engine_light=time()+check_engine_light_cd
        end
        add_smoke(who.x+(rnd(10)-5),who.y+(rnd(10)-5))
    end
end

function get_rotated_collision_box(who,test_heading)
    local new_box=deepcopy(who.col_box)
    local cos_heading = sin(test_heading or who.heading)
    local sin_heading = cos(test_heading or who.heading)
    for xx = 1, #car_db[who.car].col_box do
        local original_local_x = car_db[who.car].col_box[xx][2]
        local original_local_y = car_db[who.car].col_box[xx][1]

        local rotated_local_x = original_local_x * cos_heading - original_local_y * sin_heading
        local rotated_local_y = original_local_x * sin_heading + original_local_y * cos_heading

        new_box[xx][1] = rotated_local_x
        new_box[xx][2] = rotated_local_y
    end
    return new_box
end
-->8
--races
race_db={
    {
        title="tutorial race",
        points={
            {x=37*8,y=29*8},{x=49*8,y=28*8},
            {x=62*8,y=21*8},{x=66*8,y=14*8},
            {x=55*8,y= 6*8},{x=29*8,y=6*8},
            {x=23*8,y=11*8},{x=24*8,y=22*8},
            },
        times={
            skull=7,
            gold=8,
            silver=10,
            bronze=14},
        laps=1,
        save_data_id=1,
        unlocked=true,
    },
            {
        title="training wheels",
        points={
            {x=99*8,y=25*8},{x=117*8,y=25*8},
            {x=119*8,y=33*8},{x=84*8,y=33*8},
            {x=75*8,y=8*8},{x=96*8,y=11*8},
            {x=121*8,y=15*8},{x=94*8,y=21*8},
            },
        times={
            skull=28,
            gold=30,
            silver=35,
            bronze=40},
        laps=2,
        save_data_id=6,
        unlocked=false,
    },
        {
        title="long race",
        points={
            {x=103*8,y=11*8},{x=61*8,y=6*8},
            {x=23*8,y=11*8},{x=24*8,y=23*8},
            {x=51*8,y=39*8},{x=33*8,y=46*8},
            {x=20*8,y=39*8},
            {x=20*8,y=57*8},
            {x=60*8,y=57*8},{x=73*8,y=36*8},
            {x=107*8,y=34*8},
            {x=115*8,y=34*8},
            {x=120*8,y=28*8},
            {x=93*8,y=21*8},
            {x=122*8,y=14*8},
            },
        times={
            skull=86,
            gold=90,
            silver=105,
            bronze=115},
        laps=3,
        save_data_id=3,
        unlocked=false,
    },
        {
        title="offroad race",
        points={
            {x=29*8,y=60*8},{x=63*8,y=58*8},
            {x=82*8,y=61*8},{x=86*8,y=54*8},
            {x=75*8,y=46*8},{x=81*8,y=25*8},
            {x=65*8,y=6*8},{x=24*8,y=11*8},
            {x=23*8,y=22*8},
            {x=52*8,y=40*8},{x=39*8,y=46*8},
            {x=21*8,y=39*8},{x=15*8,y=51*8},
            },
        times={
            skull=65,
            gold=66,
            silver=70,
            bronze=88},
        laps=3,
        save_data_id=2,
        unlocked=false,
    },
            {
        title="parking eight",
        points={
            {x=99*8,y=42*8},{x=95*8,y=48*8},
            {x=99*8,y=52*8},{x=103*8,y=56*8},
            {x=99*8,y=60*8},{x=95*8,y=56*8},
            {x=99*8,y=51*8},{x=103*8,y=47*8},

            },
        times={
            skull=16,
            gold=17,
            silver=18,
            bronze=20},
        laps=3,
        save_data_id=4,
        unlocked=false,
    },
    {
        title="world tour",
        points={
            {x=103*8,y=11*8},{x=61*8,y=6*8},
            {x=23*8,y=8*8},{x=5*8,y=20*8},
            {x=6*8,y=45*8},{x=5*8,y=54*8},
            {x=29*8,y=60*8},{x=63*8,y=58*8},
            {x=82*8,y=61*8},{x=86*8,y=54*8},
            {x=75*8,y=46*8},{x=82*8,y=36*8},
            {x=95*8,y=39*8},{x=98*8,y=60*8},
            {x=108*8,y=54*8},{x=122*8,y=57*8},
            {x=122*8,y=34*8},
            {x=120*8,y=28*8},
            {x=93*8,y=21*8},
            {x=122*8,y=14*8},
            },
        times={
            skull=73,
            gold=75,
            silver=80,
            bronze=85},
        laps=2,
        save_data_id=5,
        unlocked=false,
    },
}
function update_race()
    if current_race.state=="countdown" then
        if time()>current_race.countdown then
            current_race.state="running"
            --maybe play music
        end
        player_camera()
    elseif current_race.state!="finished" then
        local next_point=((current_race.next_point-1)%#race_db[current_race.name].points)+1
        if next_point>#race_db[current_race.name].points then
            next_point=1
        end
        local point=race_db[current_race.name].points[next_point]
        local distance_to_point=dist(point.x,point.y,player.x,player.y)
        if distance_to_point<checkpoint_collect_distance then
            current_race.next_point+=1
        end
        --are we done with the race?(end of last lap)
        current_race.lap=max(1,flr((current_race.next_point-1.1)/#race_db[current_race.name].points)+1)
        if current_race.lap>race_db[current_race.name].laps then
            end_race()
        end
    end
end

function draw_race()
    if current_race.state=="running" then
            local next_point=((current_race.next_point-1)%#race_db[current_race.name].points)+1
            if next_point>#race_db[current_race.name].points then
                next_point=1
            end
            local point=race_db[current_race.name].points[next_point]
            local dist_to_screen_edge=9
            local point_to_point=race_db[current_race.name].points[((next_point)%#race_db[current_race.name].points)+1]
            local x_pos=mid(player.cx+dist_to_screen_edge,point.x,player.cx+window_size.x-dist_to_screen_edge)
            local y_pos=mid(player.cy+dist_to_screen_edge,point.y,player.cy+window_size.y-dist_to_screen_edge)
            circfill(x_pos,y_pos,8+sin(time())*3,2)
            circfill(x_pos,y_pos,4+sin(time())*3,8)
            local angle=atan2(point_to_point.y-point.y,point_to_point.x-point.x)
            if current_race.lap+1>race_db[current_race.name].laps and point==race_db[current_race.name].points[1] then
                spr(76,x_pos-8,y_pos-8,2,2)
            else
--            line(x_pos,y_pos,x_pos+cos(angle)*10,y_pos+sin(angle)*10,10)
                stack_spr({111,111,111,127},x_pos,y_pos,angle,3)
--                rspr(127,x_pos,y_pos,angle,3)
            end
        end
    if time()<current_race.fade_in then
        local progress=(current_race.fade_in-time())/race_fade_in_cd
        camera()
        fade(1-progress)
        camera(player.cx,player.cy)
    end
end

function draw_game_over_screen()
    --draw background
    fillp(▒)
    rrectfill(8,8,112,112,8,1)
    fillp()
    rrectfill(16,16,96,96,8,1)
    rrect(16,16,96,96,8,12)
    rrect(8,8,112,112,8,0)
    --display which medal the player got
    if current_race.placement!="" and time()>end_reveal_timer then
        printm("\^w\^t"..current_race.placement,32+flr(sin(time())+.5),7)
    end
    --display the race time
    printm("\^o0ff❎ menu 🅾️ to try again",121,7)
    printm("\^o0ff\^w\^t"..sec_to_string(current_race.race_time),60,7)
    --display the medals
    if time()>end_reveal_timer-end_reveal_timer_cd*.75 and end_reveal_counter==0 then
        if current_race.race_time<race_db[current_race.name].times.bronze then
            --bronze
            end_reveal_counter+=1
            sfx(medal_sfx[end_reveal_counter],-1)
        else
            end_reveal_timer=time()
        end
    elseif time()>end_reveal_timer-end_reveal_timer_cd*.5 and end_reveal_counter==1 then
        if current_race.race_time<race_db[current_race.name].times.silver then
            --silver
            end_reveal_counter+=1
            sfx(medal_sfx[end_reveal_counter],-1)
        else
            end_reveal_timer=time()
        end
    elseif time()>end_reveal_timer-end_reveal_timer_cd*.25 and end_reveal_counter==2 then
        if current_race.race_time<race_db[current_race.name].times.gold then
            --gold
            end_reveal_counter+=1
            sfx(medal_sfx[end_reveal_counter],-1)
        else
            end_reveal_timer=time()
        end
    elseif time()>end_reveal_timer and end_reveal_counter==3 then
        if  current_race.race_time<race_db[current_race.name].times.skull then
            --skull
            end_reveal_counter+=1
            sfx(medal_sfx[end_reveal_counter],-1)
        else
            end_reveal_timer=time()
        end
    end
    --medals
        local y_start=20
        --bronze medal
        spr(100,24,y_start,2,2)
        if(end_reveal_counter>0)spr(104,24,y_start,2,2)
        --silver medal
        spr(100,56,y_start,2,2)
        if(end_reveal_counter>1)spr(102,56,y_start,2,2)
        --gold medal
        spr(100,88,y_start,2,2)
        if(end_reveal_counter>2)spr(106,88,y_start,2,2)
        --skull medal
--        spr(167,224,85)
        if(end_reveal_counter>3)spr(108,56,y_start+18,2,2)
--    if current_race.medal then
--        spr(current_race.medal,224,50)
--    end
    if current_race.new_best_and_old_time then
        local time_difference=current_race.new_best_and_old_time-current_race.race_time
        printm("\^o0ff\fb+"..sec_to_string(time_difference),80,7)
        printm("\^o0ffold best:"..sec_to_string(current_race.new_best_and_old_time),88,6)
    end
end

function end_race()
    sfx(goal_sfx,-1)
    end_reveal_timer=time()+end_reveal_timer_cd
    end_reveal_counter=0
    current_race.state="finished"
    --grab stats about the race
    current_race.end_time=time()
    current_race.race_time=current_race.end_time-current_race.start_time
    record_run(current_race.race_time)
    local placement=""
    local preface_placement=""
    local last_time=100000
    local places_prefaces={gold="\fa",silver="\f6",skull="\f7",bronze="\f4"}
    for k,v in pairs(race_db[current_race.name].times) do
        if v<last_time and current_race.race_time<v then
            placement=k
            last_time=v
            current_race.medal=medal_gfx[k]
            preface_placement=places_prefaces[k]
        end
    end
    if placement!="" then
        current_race.placement=preface_placement.."\^o0ffyou got the "..placement.." medal!"
    else
        current_race.placement=""
    end
    --save the data (thank you,xietanu!)
    save_game()

end

function     record_run(race_time)
local this_one=menu.current_item%#race_db+1
local this_entry=race_db[this_one]
if save.times[this_entry.save_data_id]==0 or (save.times[this_entry.save_data_id]!=0 and race_time<save.times[this_entry.save_data_id]) then
    save.times[this_entry.save_data_id]=race_time
end
end

function restart_race()
    --change to presaved track and car
    start_race(race_to_restart,car_to_restart)
end

function start_race(which_race,which_car)
    --music(-1)
    local save_data_id=race_db[which_race].save_data_id
    menuitem(1,"restart race",restart_race)
    menuitem(2,"back to menu",init_menu)
 menuitem(3,"toggle controls",function() show_tutorial=not show_tutorial end)
    sfx(start_sfx,-1)
    update_function=update_game
    draw_function=draw_game
    current_race={
        fade_in=time()+race_fade_in_cd,
        name=which_race,
        next_point=2,
        lap=1,
        state="countdown",
        lap_time=0,
        start_time=time()+3,
        end_time=time(),
        countdown=time()+3,
        new_best_and_old_time=false,
        medal=false,
        total_laps=race_db[which_race].laps,
        time_to_beat=race_db[which_race].times.bronze,
    }
    race_to_restart=which_race
    car_to_restart=which_car
    --apply msets if any are saved
    if race_db[which_race].msets then
        for i in all(race_db[which_race].msets) do
            mset(i[1],i[2],i[3])
        end
    end
    --grab a different best time
    if save.times[save_data_id]!=0 then
        current_race.time_to_beat=save.times[save_data_id]
    end
    state="game"
    particles={}
    skids={}
    race_points={}
    objects={}
    new_player(which_car)
    --set up the race points and put the player on the start point
    player.x=race_db[current_race.name].points[1].x
    player.y=race_db[current_race.name].points[1].y
    --put the car at the right angle
--    player.angle=race_db[current_race.name].starting_angle or -.25
    local heading=atan2(race_db[current_race.name].points[1].y-race_db[current_race.name].points[2].y,race_db[current_race.name].points[1].x-race_db[current_race.name].points[2].x)
    player.heading=heading-.5
    player.angle=heading-.5
    --next step, scan the map
    reload()
--    reload(0x2000,0x2000,0x1000)
    scan_map()
end
-->8
--settings
--sfx
blip_sfx=7
goal_sfx=4
crash_sfx=2
crash_sfx_timer_cd=2
start_sfx=0
drift_sfx=1
medal_sfx={24,25,26,27}
motor_sfx={
    gas={3,4,5,6,},
    electric={4,5,6},--{3,4,5,6,3,4,5,6,3,4,5,6,3,4,5,6,},
}
--game vars
crash_penalty_time=1
checkpoint_collect_distance=40
respawn_timer_cd=1
--car settings
reverse_threshold=.2--means speed
drag_when_not_accelerating=.995
max_speed_influence_for_steering=1.5
max_revers_speed=1.5
max_turn_impulse=.004
max_acceleration=.08
drift_threshold=.03
drift_big_threshold=.08
drift_speed_threshold=.5--was 2
collision_speed_influence=.9
handbrake_steer_multiplier=2--1.6
handbrake_brake_multiplier=.98
heading_easing_value=.08
handbrake_realbreak_threshold=.75
low_speed_steer_enhancement_threshold=1
low_speed_steer_gate=.05
--gfx settings
max_skid_table_size=2000
tree_spawn_chance=.95
tree_size_variety_range=16
grass_tiles={1,17,54}
grass_probability=.1
acceleration_smoke_threshold=.05
acceleration_smoke_speed_threshold=2
camera_look_ahead_multiplier=15
camera_easing_factor=.07--was .1
--controls
accelerate_btn=4
handbrake_btn=5
brake_btn=3
restart_btn=7
--hud settings
show_tutorial=true
hud_speed_5_equals=400
speed_bars_display_factor=2.2
check_engine_light_cd=1
window_size={x=128,y=128}
menu_border_color=5
menu_bg_color=1
menu_cls_color=1
--timer settings
menu_fade_cd=.5
race_fade_in_cd=.5
end_reveal_timer_cd=3
--save
save={
    cars={},
    times={},
}
-->8
--game
function scan_map()
    trees={}
    for xx=0,127 do
        for yy=0,63 do
            local tile=mget(xx,yy)
            if tile==2 and rnd(1)<grass_probability then
                mset(xx,yy,rnd(grass_tiles))
            elseif tile==6 and rnd(1)<.01 then
                mset(xx,yy,55)
            elseif tile==80 and rnd(1)<tree_spawn_chance then
                add_tree(xx,yy)
            end
        end
    end
end

function update_game()
    update_player()
    update_race()
    update_particles()
end
-->8
--particles
function new_particle(pos_x,pos_y,xspeed,yspeed,duration,my_color,radius)
    if cpu_usage<.8 then
--    if pos_x>player.cx-2 and pos_x<player.cx+128 and pos_y>player.cy-2 and pos_y<player.cy+128 and cpu_usage<.8 then
        --to save on perfomance only create new onces if the cpu allows it
         local    p={
            x=pos_x,
            y=pos_y,
            rad=(radius or 1),
            xs=(xspeed or rnd(1)-.5),
            ys=(yspeed or rnd(1)-.5),
            timer=time()+(duration or 1),
            c=(my_color or 25),
            }
            add(particles,p)
    end
end

function update_particles()
    for i in all(particles) do
--        if not col(i.x,i.y,{{-i.rad,-i.rad},{i.rad,-i.rad},{-i.rad,i.rad},{i.rad,i.rad}}) then
--            if i.c==8 then
--            i.xs=0
--            i.ys=0
--            end
--        end
        i.x+=i.xs
        i.y+=i.ys
        local size_factor=1.02
        if type(i.c)!="string" and i.c<32 then
        size_factor=.97
        end
        i.rad*=size_factor
        i.xs*=.9
        i.ys*=.9
        if(i.rad>1)i.rad*=.97
        if time()>i.timer or (cpu_usage>.8 and rnd(1)<.5) or (    i.x<player.cx-2 or i.x>player.cx+128 or i.
        y<player.cy-2 or i.y>player.cy+128)then
            del(particles,i)
        end
    end
end

function draw_skids()
    if #skids>max_skid_table_size then
        deli(skids,1)
        deli(skids,1)
    end
    for i in all(skids) do
        pset(i.x,i.y,0)
    end
end

function new_skids(x,y)
--new_particle(x,y,0,0,55,0,1)
add(skids,{x=x,y=y})
end

function render_particles()
        draw_skids()
    for i in all(particles) do
        if time()>i.timer-.2 then
                    fillp(▒)
        end
        if type(i.c)=="string" then
            local length=print(i.c,0,-1000)
            print("\^o0ff"..i.c,i.x-length/2,i.y,7)
        elseif i.c>-1 then
            if i.c<32 then
                circfill(i.x+1,i.y+1,i.rad,1)
            end
            circfill(i.x,i.y,i.rad,i.c)
        else
            spr(i.c*-1,i.x,i.y)
        end
        fillp()
    end
end

--ready to use particle effects
function add_dirt(x,y,dx,dy,my_color)
    local dist_multiplier=8
    local length=3
        new_particle(x+dx*dist_multiplier,y+dy*dist_multiplier,dx,dy,length,my_color,1)
    for i=1,5 do
        new_particle(x+dx*dist_multiplier+3,y+dy*dist_multiplier+3,dx+rnd(.05)-.25,dy+rnd(.05)-.25,length,my_color,1)
    end

end

function add_debris(x,y,dx,dy,my_color)
    local length=.4
        new_particle(x,y,dx,dy,length,my_color,1)
    for i=1,5 do
        new_particle(x,y,dx+rnd(.5)-.25,dy+rnd(.5)-.25,length,my_color,2)
    end

end

function add_text(x,y,text)
    new_particle(x,y,0,-.5,2,text,3)
end

function add_fire(x,y)
    if rnd(100)<35 then
        new_particle(x,y,rnd(.5)-.25,-rnd(1)+.1,1,8+flr(rnd(3)),2)
    end
end

function add_smoke(x,y,opt_heading_x,opt_heading_y)
        new_particle(x,y,opt_heading_x or rnd(.5)-.25,opt_heading_y or -rnd(1)+.1,.5+rnd(.5),rnd({5,6}),1+rnd(3))
end

function add_color_particles(x,y,my_color,nr,radius)
    for i=1,nr or 10 do
        new_particle(x,y,rnd(.5)-.25,-rnd(.5)+.25,1,my_color,radius or 5)
    end
end


function add_xplode_particles(x,y,force)
local xplosion_force=force or 1
    for i=1,40 do
        new_particle(x+rnd(64)-32,y+rnd(64)-32,rnd(xplosion_force)-xplosion_force/2,-rnd(xplosion_force)+xplosion_force/2,rnd(.5)+.5,rnd({9,10,25,6,22}),16)
    end
end




-->8
--menu
function draw_title()
    printm("\^o1ffmade with love by taxicomics",120,10)
    progress=(boot_timer-time())/3
    spr_frames({168,169,170,169,168,168},176,80,2.2)
    if time()> boot_timer then
--    if btnp(4) or keyp("space") or time()> boot_timer then
        init_menu()
    end
end



function init_menu()
state="menu"
menuitem(1)
menuitem(2)
redraw_race_choice=true
update_function=update_menu
draw_function=draw_menu
if my_race then
    del(race_db,my_race)
end
this_is_a_test_drive=false
--play music
if not menu then
    menu={
        block=false,
        current_item=0,
        chosen_car=0,
        fade_timer=0,
        choice="main",
        fade_in_timer=time()+menu_fade_cd
    }
else
    menu.fade_timer=0
    menu.fade_in_timer=time()+menu_fade_cd
    menu.block=false
    menu.choice="main"
end
end

function draw_menu()
local this_race_nr=menu.current_item%#race_db+1
--if(show_tutorial)spr(161,20,200)spr(163,350,200)
--car stuff
if menu.choice=="main" then
    cls(3)
    map(91,39,-4)

    circfill(64,64,60+(.5+sin(time()/2))*3,0 | 0x1800)
    circ(64,64,60+(.5+sin(time()/2))*3,1)
    printm("\^w\^t\^o1ffcHUNKY rALLY",8,7)
    printm("\^#pICO-8 EDITION",22,7)
    local racer_y_height=74
    local who={
        x=64+sin(time()/2)*35,
        y=racer_y_height+cos(time()/2)*35,
        heading=atan2(cos(time()/2),sin(time()/2))-.55,
        car="pinter",
    }
    circ(64,racer_y_height,42,0)
    circ(64,racer_y_height,40,0)
    circ(64,racer_y_height,30,0)
    circ(64,racer_y_height,32,0)
    sfx(4,-1)
    circfill(who.x+rnd(5)-sin(who.heading)*13,who.y+rnd(5)-cos(who.heading)*13,1+rnd(3),rnd({5,6,13}))
    draw_car(who)
    stack_spr({96,96,96,96,96},64,50)
    spr(97,56,32,2,2)
    stack_spr({96,96,96,96,96},64,120)
    spr(97,56,106,2,2)
elseif menu.choice=="car" then
    cls(menu_cls_color)
    local chosen_menu_car=(menu.chosen_car%#save.cars)+1
    local what_car=car_db[save.cars[chosen_menu_car]]
    local y_start=70
    --draw car backgrounds
    local car_display_x=64
    local car_display_y=32
    circfill(car_display_x,car_display_y,18,6)
    circfill(car_display_x,car_display_y-2,18,7)
    --show cars and info
    local speed=time()/2
    if menu.fade_timer!=0 then
        speed=time()*2
    end
    if is_not_first_rodeo then
        printm("\^o0ff⬅️                         ➡️",y_start,7)
    end
    stack_spr(what_car.sprites,car_display_x,car_display_y,speed,what_car.scale*2)
    printm("\^o0ff\^u"..save.cars[chosen_menu_car],y_start-2,7)
    printm("\^o0ffdifficulty    :"..get_bars(what_car.difficulty),y_start+12,6)
    printm("\^o0ff speed            :"..get_bars(what_car.max_speed/speed_bars_display_factor),y_start+20,6)
    printm("\^o0ff acceleration    :"..get_bars(what_car.acceleration),y_start+28,6)
    printm("\^o0ff grip            :"..get_bars(what_car.grip),y_start+36,6)
end--of car choice
if menu.choice=="race" then
    if redraw_race_choice then
        redraw_race_choice=false
        cls(menu_cls_color)
        --show races and info
        for x=this_race_nr,this_race_nr do
            local y_start=70
            local     preface="\^o1ff"
            --print all race names
            if is_not_first_rodeo then
                printm("\^o0ff⬅️                         ➡️",y_start,7)
            end
            printm("\^o0ff\^u"..race_db[this_race_nr].title,y_start-2,7)
            draw_level_map(x)
            --then info on chosen race
            if this_race_nr==x and preface=="\^o1ff" and race_db[this_race_nr].unlocked then
                --draw medals
                local medal_x_pos=88
                --displaying medals
                local sprite=100
                if save.times[race_db[x].save_data_id]!=0 and save.times[race_db[x].save_data_id]<=race_db[x].times.bronze then
                    sprite=104
                    if save.times[race_db[x].save_data_id]<race_db[x].times.skull then
                        sprite=108
                    elseif save.times[x]<race_db[race_db[x].save_data_id].times.gold then
                        sprite=106
                    elseif save.times[x]<race_db[race_db[x].save_data_id].times.silver then
                        sprite=102
                    end
                end
                spr(sprite,medal_x_pos,y_start+24,2,2)

                local info_to_print={}
                add(info_to_print,"\^o0ff"..race_db[x].laps.." laps")
                add(info_to_print,"\^o0ff\fa"..sec_to_string(race_db[x].times.gold))
                add(info_to_print,"\^o0ff\f6"..sec_to_string(race_db[x].times.silver))
                add(info_to_print,"\^o0ff\f4"..sec_to_string(race_db[x].times.bronze))
                --display personal bests
                if save.times[race_db[x].save_data_id]!=0 then
                    add(info_to_print,"\^o0ffpersonal best")
                    add(info_to_print,"\^o0ff"..sec_to_string(save.times[race_db[x].save_data_id]))
                else
                                add(info_to_print,"\^o0ffno medal earned")
                    add(info_to_print,"\^o0ffyet. good luck!")
                end
                --print all the info
                for i=1,#info_to_print do
                    local x_offset=64+flr(i/5)*128
                    local y_offset=-flr(i/5)*32
                    printm(info_to_print[i],y_start+i*8+y_offset,7,x_offset)
                end
                menu.block=false
--                if (save.times[x]==0 or save.times[x]>race_db[x].times.bronze) and save.cars[chosen_menu_car]!="pinter" then
--                    menu.block=true
--                    printm("\^o0ffyou need to finish with\n    the pinter first",80,8)
--                end
            else
                spr(78,56,80,2,2)
                printm("\^o0fftHIS lEVEL IS lOCKED",98,8)
            end
        end
    end --redraw_race_choice end
end--of race choice
local text="\^o0ff❎ go back 🅾️ confirm"
if menu.choice=="main" then
text="\^o0ff🅾️ to start racing!"
end
printm(text,120,7)
--fader
if menu.fade_timer!=0 then
    local progress=((menu.fade_timer-time())/menu_fade_cd)
     fade(progress)
elseif menu.fade_in_timer!=0 then
    if time()>menu.fade_in_timer then
        menu.fade_in_timer=0
    else
        local progress=((menu.fade_in_timer-time())/menu_fade_cd)
        fade(1-progress)
    end
end
end

function draw_level_map(x)
--draw track shape
                local y_start=0
                rrectfill(1,3+y_start,126,61,8,3)
                rrect(1,3+y_start,126,61,8,7)
                for xx=2,125 do
                    for yy=2,62 do
                        if fget(mget(xx,yy),7) then
                            pset(xx,yy+y_start,5)
                        end
                    end
                end
                local first=true
--                local j=race_db[x].points[1]
                local j=race_db[x].points[#race_db[x].points]
                for i in all(race_db[x].points) do
                    circfill(i.x/8,i.y/8+y_start,2,8)
                    color(2)
                    if first then
                        line(i.x/8,i.y/8+y_start,j.x/8,j.y/8+y_start)
                    end
                    line(i.x/8,i.y/8+y_start)
                    first=false
                end
end

function update_menu()
--fading
local this_race_nr=menu.current_item%#race_db+1
if menu.fade_timer!=0  then
    if time()>menu.fade_timer then
        start_race(this_race_nr,save.cars[(menu.chosen_car%#save.cars)+1])
    end
elseif menu.fade_in_timer==0 then
--controls
    if btnp(5) then
        if menu.choice=="car" then
            menu.choice="race"
        elseif menu.choice=="race" then
            menu.choice="main"
        end
        sfx(blip_sfx)
    elseif btnp(4)  and not menu.block then
        if menu.choice=="race" and race_db[this_race_nr].unlocked then
            menu.choice="car"
            redraw_race_choice=true
        elseif menu.choice=="main" then
            menu.choice="race"
            redraw_race_choice=true
        elseif menu.choice=="car" then
            menu.fade_timer=time()+menu_fade_cd
        end
        sfx(blip_sfx)
    elseif btnp(0) then
        if menu.choice=="race" and is_not_first_rodeo then
            menu.current_item-=1
            redraw_race_choice=true
        elseif menu.choice=="car" then
            menu.chosen_car-=1
        end
        sfx(blip_sfx)
    elseif btnp(1) then
        if menu.choice=="race" and is_not_first_rodeo then
            menu.current_item+=1
            redraw_race_choice=true
        elseif menu.choice=="car" then
            menu.chosen_car+=1
        end
        sfx(blip_sfx)
    end
    --force the pinter
    if not is_not_first_rodeo then
        for i=1,#save.cars do
            if save.cars[i]=="pinter" then
                menu.chosen_car=i-1
            end
        end
    end
end
end
