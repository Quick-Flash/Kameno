function run_cutscene(locations,colors,lines, finish_fcn)
    local cutscene = new_gameobject(0,0,-1)
    deal(cutscene, {"locations","colors","lines","txt","color"},{locations,colors,lines,"",7})
    function cutscene:draw()
        print(cutscene.txt,cutscene.x,cutscene.y,cutscene.color)
    end

    cutscene.run =
        function()
            local speaker
            for k = 1,#cutscene.lines do
                if cutscene.lines[k].speaker then
                    speaker = cutscene.lines[k].speaker
                end
                cutscene.color = cutscene.colors[speaker]
                local loc = cutscene.locations[speaker]
                cutscene.x,cutscene.y= loc.x,loc.y
                local line = cutscene.lines[k].line
                for k2 = 1,#line,2 do
                    cutscene.txt = sub(line,1,k2+1)
                    yield(1)
                end
                yield(#line*1.5)
            end
            finish_fcn()
        end
    start_coroutine(cutscene.run, "run_cutscene")
end