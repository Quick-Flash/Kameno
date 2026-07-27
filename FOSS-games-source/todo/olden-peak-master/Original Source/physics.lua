all_phys_objs = {}
num_phys_objs = 0

function add_rigidbody(gm, initial_vx, initial_vy, initial_ax, initial_ay)
    local rb = {
        vx=initial_vx or 0,
        vy=initial_vy or 0,
        ax=initial_ax or 0,
        ay=initial_ay or 0
    }
    num_phys_objs = num_phys_objs + 1
    all_phys_objs[num_phys_objs] = gm
    gm.rigidbody = rb
    return rb
end

function update_physics(gm)
    local rb = gm.rigidbody
    rb.vx = rb.vx + rb.ax
    rb.vy = rb.vy + rb.ay
    gm.x = gm.x + rb.vx
    gm.y = gm.y + rb.vy
end

function update_all_physics()
    for k = 1,num_phys_objs do
        if all_phys_objs[k].active then
            update_physics(all_phys_objs[k])
        end
    end
end