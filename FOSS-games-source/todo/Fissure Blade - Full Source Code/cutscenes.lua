function run_cutscene(locations,colors,lines, finish_fcn,true_loc)
    local cutscene = new_gameobject(0,0,-1)
    if ending then
        ending = cutscene
    end
    deal(cutscene, "locations,colors,lines,txt,color",{split(locations),split(colors),lines,"",7})
    plr.dying = colors ~= "3"
    if true_loc then
        cutscene.locations = true_loc
    end
    function cutscene:draw()
        print("\^o0ff"..cutscene.txt,cutscene.x,cutscene.y,cutscene.color)
    end
    cutscene.run =
        function()
            local speaker = 1
            for k = 1,#cutscene.lines do
                if cutscene.lines[k][2] then
                    speaker = cutscene.lines[k][2]
                end
                local loc = cutscene.locations
                cutscene.x,cutscene.y,cutscene.color= loc[speaker*2-1],loc[speaker*2],cutscene.colors[speaker]
                local line = cutscene.lines[k][1]
                for k2 = 1,#line,3 do
                    cutscene.txt = sub(line,1,k2+1)
                    yield(1)
                end
                yield(#line*1.5)
            end
            finish_fcn()
        end
    start_coroutine(cutscene.run, "run_cutscene")
end