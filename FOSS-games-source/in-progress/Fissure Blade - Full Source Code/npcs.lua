-- uses the X position as the index into the dialogue
-- (map_x % 16) * 8 + 4 = index
npc_lines = {
    [20] = "insects form a community\nbeneath the noble mushrooms.",
    [28] = "a large flower bathes in the\nthin sunbeams of the fissure.",
    [36] = "noble mushrooms sprout\ntogether, always connected.",
    [60] = "somehow in this dark cave\na small sapling has sprouted.",
    [68] = "a sapling grows, hoping to\nsomeday provide shade in\nthis fissure.",
    [84] = "the flowers here have been\ntorn up.",
    [92] = "golden flowers bloom near\nthe water.",
    [100] = "brave mushrooms grow at\nthe edge of their cave,\nstronger together.",
    [108] = "a frog eyes you curiously\nfrom beneath the mushrooms.",
    [116] = "a tiny sapling has sprouted,\nenjoying the sunlight."
}
function create_npc(x, y)
    local gm = new_gameobject(x, y, -1)
    add_circle_collider(gm, 16, 2, {1})
    if (x == 84 or x == 124) and not ending then
        stop_music()
    end
    gm.col_on_collision_enter = function()
        if not gm.saw_text then
            local txt = npc_lines[x]
            local x_len = print(txt, 0, 0)
            run_cutscene("","3", {{"\^o0ff"..txt.."                                        "},{" "}}, nil, {mid(2,x-x_len,128-x_len),y+8})
            gm.saw_text = true
        end
    end
end