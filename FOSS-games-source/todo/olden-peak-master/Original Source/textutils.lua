function moving_fading_text(text, x, y, vx, vy, lt, stop_after_a_bit)
    local txt = new_gameobject(x, y, 0)
    add_rigidbody(txt, vx, vy)
    txt.lt = lt
    function txt:update()
        txt.lt = txt.lt - 1
        if stop_after_a_bit and txt.lt < lt *0.75 then
            txt.rigidbody.vx = 0
            txt.rigidbody.vy = 0
        end
        if txt.lt <= 0 then
            txt.active = false
        end
    end

    function txt:draw()
        print(text, txt.x, txt.y, 12)
    end
    return txt
end

function world_space_text(text,x,y)
    local txt = new_gameobject(x,y,-1)
    function txt:draw()
        print(text,x,y,4)
    end
    return txt
end