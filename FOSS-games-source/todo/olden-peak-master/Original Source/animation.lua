all_anim_objects,num_anim_objects = {},0

function add_animator(gm)
    local anim = {
        state=1,
        animations={},
        curr_frame=1,
        max_tics={},
        curr_tic=0,
        next_anims = {},
        fcns = {}
    }
    gm.animator = anim
    num_anim_objects = num_anim_objects + 1
    all_anim_objects[num_anim_objects] = gm
end

function add_animation(gm, state, frames, max_tic, next_anim, fcn)
    local anim = gm.animator
    anim.animations[state] = split(frames)
    anim.max_tics[state] = max_tic
    if next_anim then
        anim.next_anims[state] = next_anim
        anim.fcns[state] = fcn
    end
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
    if anim.curr_tic > anim.max_tics[anim.state] then
        anim.curr_tic = 0
        anim.curr_frame = anim.curr_frame + 1
        if anim.curr_frame > #anim.animations[anim.state] then
            if anim.next_anims[anim.state] then
                if anim.fcns[anim.state] then
                    anim.fcns[anim.state](gm)
                end
                change_animation(gm, anim.next_anims[anim.state])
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