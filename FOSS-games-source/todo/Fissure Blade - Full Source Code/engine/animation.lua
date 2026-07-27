all_anim_objects,num_anim_objects = {},0

function add_animator(gm)
    local anim = {}
    deal(anim,"state,animations,curr_frame,max_tics,curr_tic,next_anims",{1,{},1,{},0,{}})
    gm.animator, num_anim_objects = anim, num_anim_objects + 1
    all_anim_objects[num_anim_objects] = gm
end

function add_animation(gm, state, frames, max_tic, next_anim)
    local anim = gm.animator
    anim.animations[state],anim.max_tics[state] = split(frames), max_tic or 3
    anim.next_anims[state] = next_anim
end

function change_animation(gm, state, force)
    local anim = gm.animator
    if anim.state ~= state or force then
        anim.state,anim.curr_tic,anim.curr_frame = state,0,1
    end
end

function animate(gm)
    local anim = gm.animator
    anim.curr_tic = anim.curr_tic + 1
    local state = anim.state
    if anim.curr_tic > anim.max_tics[state] then
        anim.curr_tic = 0
        anim.curr_frame = anim.curr_frame + 1
        if anim.curr_frame > #anim.animations[state] then
            if anim.next_anims[state] then
                change_animation(gm, anim.next_anims[state])
            else
                anim.curr_frame = 1
            end
        end
    end
    gm.spr = anim.animations[anim.state][anim.curr_frame]
end

function animate_all()
    for k = 1,num_anim_objects do
        if all_anim_objects[k].active then
            animate(all_anim_objects[k])
        end
    end
end