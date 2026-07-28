buttons={}
function init_buttons()
    for k = 0,5 do
        buttons[k] = {
            pressed=false,
            last_frame=false
        }
    end
end

function update_buttons()
    for k = 0,5 do
        buttons[k].last_frame = buttons[k].pressed
        buttons[k].pressed = btn(k)
    end
end

function get_btn_pressed(k)
    return buttons[k].pressed and not buttons[k].last_frame
end

function get_btn_held(k)
    return buttons[k].pressed
end

function get_btn_released(k)
    return not buttons[k].pressed and buttons[k].last_frame
end