camera_shake_mag,camzx,camzy,cam_flash_countdown,cam_flash_countdown_max,cam_flash_color,cam_flashing = 0,false,false,0,0,0,false
cam_shake_x, cam_shake_y = 0,0
function camera_fx()
    if cam_flashing then
        p_flash()
    end
    if camera_shaking then
        p_shake()
    else
        camera(0, 0)
        cam_shake_x, cam_shake_y = 0,0
    end
end

function p_shake()
    local x_shake = (16 - rnd(32)) * camera_shake_mag * (camzx and 0 or 1)
    local y_shake = (16 - rnd(32)) * camera_shake_mag * (camzy and 0 or 1)

    camera_shake_mag = camera_shake_mag * 0.8
    if (camera_shake_mag < 0.05) then
        camera_shake_mag, camera_shaking, camzx, camzy = 0, false, false, false
    end
    cam_shake_x, cam_shake_y = x_shake, y_shake
end

function p_flash()
    rectfill(0,0,128,128,cam_flash_color)
    if(cam_flash_countdown == 0) then
        cam_flashing = false
    else
        cam_flash_countdown = cam_flash_countdown - 1
    end
end

function flash_camera(color, time)
    cam_flash_countdown, cam_flash_color, cam_flashing = time, color, true
  end
  
function shake_camera(magnitude, zx, zy)
    camera_shake_mag, camera_shaking, camzx, camzy = camera_shake_mag + magnitude, true, zx or false, zy or false
end