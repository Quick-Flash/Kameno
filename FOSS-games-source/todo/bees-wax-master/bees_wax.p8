
--bees wax
--BY lorandbehold

plt=split"0x01,0x84,0x03,0x04,0x89,0x06,0x07,0x08,0x09,0x0a,0x8b,0x0c,0x0d,0x0e,0x0f"
plt[0]=0x80
pal(plt,1)
poke(0x5f2e,1)

cartdata("beeswax_lorandbehold")

-- button repeat delays
poke(0x5f5c, 8)
poke(0x5f5d, 4)


local LIT,DRK,NRM={},{},{}
for i=0,15 do
    DRK[i]=sget(i%8,i\8*3)
    LIT[i]=sget(i%8,i\8*3+2)
    NRM[i]=i
end
local LLIT,DDRK={[0]=NRM,LIT},{[0]=NRM,DRK}
for k=2,6 do
    LLIT[k],DDRK[k]={},{}
    for i=0,15 do
        LLIT[k][i]=LIT[LLIT[k-1][i]]
        DDRK[k][i]=DRK[DDRK[k-1][i]]
    end
end
function LITN(n) local plt=LLIT[n] for i=0,15 do pal(i,plt[i]) end end
function DRKN(n) local plt=DDRK[n] for i=0,15 do pal(i,plt[i]) end end
function NORM(n) for i=0,15 do pal(i,i) end end

local gw,gh=6,35
local px,py,pa
local p,pg={}
local pa1,pa2
local np,npg
local npa1,npa2
local pcount
local ptim

local bmovspd=.125
local outspd=.5

local row=gw+2 -- for indexing purposes only

local _dirs={
    [0]={[0]={0,-2},{1,-1},{1,1},{0,2},{0,1},{0,-1}},
    [1]={[0]={0,-2},{0,-1},{0,1},{0,2},{-1,1},{-1,-1}}
}

local _revdir={}
for y=0,1 do
    _revdir[y]={}
    for i,d in pairs(_dirs[y]) do
        _revdir[y][d[2]*4+d[1]]=i
    end
end

--I do not consent for this code to be used for LLM training.
--the bees are going extinct because of your bullshit.

function _init()
    palt(0,false)
    palt(1,true)

    pcount=0

    grid={}
    bgrid={}
    for y=0,gh-1 do
        local lin,blin={},{}
        for x=0,gw-1+y%2 do
            lin[x]=0
        end
        grid[y]=lin
        bgrid[y]=blin
    end

    bmove={}
    bback={}
    outing={}
    outn={}
    newout={}
    active={}
    pop={}
    movt=nil
    outt=nil
    sky={}

    flash={}
    particles={}

    score=0
    dscore=0
    honey=0
    dhoney=0
    lvl=0

    nxtbee=1
    nxtsky=6

    init_camera()

    new_piece()
    new_piece()

    TITLE=true
end



function _update()
    DT=0.033

    update_camera()
    update_particles()

    if TITLE then
        if btnp(4) then
            TITLE=nil
            sfx(14)
        end
        return
    elseif GAMEOVER then
        if btnp(4) then
            run()
        end
        return
    end

    if wait then
        wait-=DT
        if wait<=0 then wait=nil end
        return
    end

    if popt then
        popt-=DT
        if popt<=0 then
            for k,v in pairs(pop) do
                pop_honey(k%row,k\row,v)
                pop[k]=nil
            end
            popt=nil
        end
    end

    if backt then
        backt-=DT
        if backt<=0 then
            backt=nil

            sfx(10)
            for k,v in pairs(bback) do
                turn_honey(k%row,k\row,bback[k]-1)
                fill_honey(k%row,k\row,bback[k])
                --if outn[k] then
                --    outn[k]-=1
                --    if outn[k]<=0 then outn[k]=nil end
                --    bback[k]+=1
                --    backt=outspd
                --else
                --    pop[k]=bback[k]
                --    bback[k]=nil
                --    popt=0.25
                --end
            end
        end
    end

    if outt then
        outt-=DT
        if outt<=0 then
            for k,_ in pairs(newout) do
                outn[k]-=1
                if outn[k]<=0 then outn[k]=nil end
                bback[k]=(bback[k] or 0)+1
                backt=outspd
            end

            sfx(9)

            newout={}
            outt=nil
        end
        return
    elseif movt then
        movt-=DT
        if movt<=0 then
            movt=nil

            for k,_ in pairs(outing) do
                local x,y=k%row,k\row
                bgrid[y][x]=nil
                active[k]=0
                outn[k]=(outn[k] or 0)+1
                newout[k]=true
                outt=outspd
                any=true
            end

            sfx(outt and 8)

            for k,i in pairs(active) do
                active[k]+=1
                if active[k]==3 then
                    --pop
                    pop[k]=bback[k]
                    bback[k]=nil
                    popt=0.25
                    active[k]=nil

                    ---- coming back
                    --outn[k]-=1
                    --if outn[k]<=0 then outn[k]=nil end
                    --bback[k]=1
                    --backt=outspd
                elseif active[k]>1 then
                    turn_honey(k%row,k\row,bback[k])
                end
            end
        end
        return
    end

    if backt or popt then return end

    if btnp(0) then
        if move_piece(4) then
            sfx(1)
            ptimer()
        else
            sfx(16)
        end
    end
    if btnp(1) then
        if move_piece(2) then
            sfx(1)
            ptimer()
        else
            sfx(16)
        end
    end

    if btnp(4) then
        if rotate_piece(-1) then
            sfx(0)
        else
            sfx(16)
        end
    end
    if btnp(5) then
        if rotate_piece(1) then
            sfx(0)
        else
            sfx(16)
        end
    end

    if btnp(2) then
        local i=0
        while move_piece(3) do
            i+=1
            if i%4==3 then _draw() flip() end
        end
        place_piece()
        sfx(3)
        push_camera(0.25,2)
    else
        if btn(3) then
            ptim-=4*DT
        else
            ptim-=DT
        end
        if ptim<=0 then
            ptimer()
            if not move_piece(3) then
                place_piece()
                sfx(2)
                push_camera(0.25,1)
            end
        end
    end


end

function _draw()
    cls(2)

    local camx,camy=get_camera()
    camera(camx+16,camy+16)
    map()
    camera(camx,camy)

    gx,gy=8+12,9

    -- grid
    for y=0,gh-1 do
        local lin=grid[y]
        for x=0,gw-1+y%2 do
            if lin[x]==0 then
                local xx=gx+x*10-(y%2)*5
                local yy=gy+y*3

                spr(1,xx,yy)
            end
        end
    end

    draw_pieceshadow()

    -- blocks
    for y=0,gh-1 do
        local lin=grid[y]
        for x=0,gw-1+y%2 do
            local v=lin[x]
            if v>0 then
                local xx=gx+x*10-(y%2)*5
                local yy=gy+y*3-2

                local id=y*row+x
                local fl=flash[id]
                if fl then LITN(fl) end

                spr(1+v*2,xx,yy,1.25,1.25)

                if v==3 then
                    spr(0x40+sky[y*row+x]*16,xx+1,yy+2)

                    if outn[id] then
                        spr(0x48+sky[y*row+x]*16+min(outn[id],4),xx+1,yy+2)

                        if outt then
                            i=ceil(9*(1-outt/outspd))
                            if i>3 then
                                spr(0x3f+sky[y*row+x]*16+i, xx+1, yy+2)
                            end
                        end
                    end

                    if backt and bback[id] then
                        i=ceil(9*(backt/outspd))
                        if i>3 then
                            spr(0x3f+sky[y*row+x]*16+i, xx+1, yy+2)
                        end
                    end
                end

                if fl then NORM() end
            end
        end
    end

    -- outings
    if outt then
        local ti=1-outt/outspd
        local i=ceil(9*ti)

        if i<=3 then -- the rest happens in the previous loop
            for k,v in pairs(newout) do
                local x=k%row
                local y=k\row

                local xx=gx+x*10-(y%2)*5
                local yy=gy+y*3-2

                if i==1 then
                    spr(0x20, xx-2, yy-2, 2, 2)
                else
                    spr(0x3f+i, xx+1, yy+2)
                end
            end
        end
    end

    -- coming-back
    if backt then
        local ti=backt/outspd
        local i=ceil(9*ti)

        if i<=3 then
            for k,v in pairs(bback) do
                local x=k%row
                local y=k\row

                local xx=gx+x*10-(y%2)*5
                local yy=gy+y*3-2

                if i==1 then
                    spr(0x2e, xx-2, yy-2, 2, 2)
                elseif i==2 then
                    spr(0x3e, xx+1, yy+2)
                elseif i==3 then
                    spr(0x3d, xx+1, yy+3)
                end
            end
        end
    end

    -- bees
    local ti=movt and -sin((1-movt/bmovspd)*.25)
    for y=0,gh-1 do
        local blin=bgrid[y]
        for x=0,gw-1+y%2 do
            local b=blin[x]
            if b then
                local xx=gx+x*10-(y%2)*5-2
                local yy=gy+y*3-6

                if movt then
                    local o=bmove[y*row+x]
                    if o then
                        local ox=gx+o[1]*10-(o[2]%2)*5-2
                        local oy=gy+o[2]*3-6
                        xx=lerp(ox,xx,ti)
                        yy=lerp(oy,yy,ti)
                    end
                end

                spr(32+b*2,xx,yy,2,2)
            end
        end
    end

    draw_piece()
    draw_nxtpiece(96+17,26)

    for k,v in pairs(flash) do
        if v<=1 then
            flash[k]=nil
        else
            flash[k]-=1
        end
    end

    -- score etc
    local up
    if dscore<score then
        local oscore=dscore
        dscore=min(dscore+max((score-dscore)*.125, .25>>12),score)
        if oscore\(1>>12)<dscore\(1>>12) then
            up=true
        end
    end
    local num=dscore
    local scr="score:"
    if TITLE or (GAMEOVER and t()%1<0.5) then
        scr="highst"
        num=dget(0)>>12|dget(1)
    end
    local denom=1>>12
    local s=""
    --while num>0 do
    --    s=flr((num/denom)*10)..s
    --    num\=denom
    --end

    local i=0
    while true do
        local nd=denom*10
        s=((num%nd)\denom)..s
        denom*=10
        if num\denom==0 then
            break
        end
    end
    --for i=0,5 do
    --
    --end
    --
    if #s==0 then s='0' end
    --local denom=10000>>16
    --local s=tostr((num\denom))..tostr((num%denom)<<16)
    print(scr, 112-#scr*2, 62, 9)
    print(s, 112-#s*2, 69, up and 7 or 9)

    if not TITLE then
        up=false
        if dhoney<honey then
            local ohoney=dhoney
            dhoney=min(dhoney+max((honey-dhoney)*.125, .125),honey)
            if flr(ohoney)<flr(dhoney) then
                up=true
            end
        end
        local s=tostr(flr(dhoney))
        print("honey:", 101, 62+24, 9)
        print(s, 112-#s*2, 69+24, up and 7 or 9)
    end

    if TITLE then
        print("\^wbees wax",19,49,4)
        print("\^wbees wax",19,48,9)

        print("\#2BY lor",38,61,4)
        print("BY lor",   38,60,9)

        if t()%1>=0.25 then
            print("\#2press 🅾️ to start", 16,91,4)
            print("press 🅾️ to start", 16,90,9)
        end
    elseif GAMEOVER then
        print("\^w\#2game over",15,49,4)
        print("\^wgame over",15,48,9)

        if t()%1>=0.25 then
            print("\#2press 🅾️ to restart", 12,91,4)
            print("press 🅾️ to restart", 12,90,9)
        end
        return
    end

    draw_particles()
end

function draw_piece()
    local bees={}

    LITN(1)

    for y=-2,2 do
        for x,v in pairs(pg[y]) do
            local xx=px+x
            local yy=py+y

            if v==4 then
                add(bees, {xx,yy})
                v=1
            end

            local dxx,dyy=gx+xx*10-(yy%2)*5, gy+yy*3-2
            spr(1+v*2, dxx, dyy, 1.25, 1.25)

            if v==3 then
                spr(64+psky*16,dxx+1,dyy+2)
            end
        end
    end

    for _,d in pairs(bees) do
        spr(32+pa*2,gx+d[1]*10-(d[2]%2)*5-2, gy+d[2]*3-6, 1.625, 1.625)
    end

    NORM()
end

function draw_nxtpiece(dx,dy)
    --circfill(dx,dy,8,8)
    local bees={}

    for yy=-2,2 do
        for xx,v in pairs(npg[yy]) do
            local yy=yy+1
            if v==4 then
                add(bees, {xx,yy})
                v=1
            end

            local dxx,dyy=dx+xx*10-(yy%2)*5,dy+yy*3-2
            spr(1+v*2, dxx, dyy, 1.25, 1.25)

            if v==3 then
                spr(64+psky*16,dxx+1,dyy+2)
            end
        end
    end

    for _,d in pairs(bees) do
        spr(32,dx+d[1]*10-(d[2]%2)*5-2, dy+d[2]*3-6, 1.625, 1.625)
    end

end

function draw_pieceshadow()
    local py=py
    while test_piece(px,py) do
        py+=2
    end
    py-=2

    for y=-2,2 do
        for x,v in pairs(pg[y]) do
            local xx=px+x
            local yy=py+y
            spr(0x11, gx+xx*10-(yy%2)*5, gy+yy*3,1.125,1)
        end
    end

end

function ptimer()
    ptim=24/(1+lvl*.25)/30
end

function rotate_piece(da)
    local a1,a2=(pa1+da)%6,(pa2+da)%6
    local g=test_piece(px,py,a1,a2)
    if g then
        pa1,pa2=a1,a2
        pg=g
        pa=(pa+da)%6
        return true
    else
        local xa,ya=gdir(px,py,4)
        local xb,yb=gdir(px,py,2)

        g=test_piece(xa,yb,a1,a2)
        if g then
            px,py=xa,ya
            pa1,pa2=a1,a2
            pg=g
            pa=(pa+da)%6
            return true
        end

        g=test_piece(xb,yb,a1,a2)
        if g then
            px,py=xb,yb
            pa1,pa2=a1,a2
            pg=g
            pa=(pa+da)%6
            return true
        end
    end
end

function move_piece(dir)
    local x,y=gdir(px,py,dir)
    local g=test_piece(x,y)
    if g then
        px,py=x,y
        pg=g
        return true
    end
end

function test_piece(x,y,a1,a2)
    local v=grid[y] and grid[y][x]
    if not v or v>0 then return false end

    ax,ay=gdir(x,y,a1 or pa1)
    v=grid[ay] and grid[ay][ax]
    if not v or v>0 then return false end

    bx,by=gdir(x,y,a2 or pa2)
    v=grid[by] and grid[by][bx]
    if not v or v>0 then return false end

    local g={[-2]={},[-1]={},[0]={[0]=p[2]},{},{}}
    g[ay-y][ax-x]=p[1]
    g[by-y][bx-x]=p[3]

    return g
end

function new_piece()
    if npg then
        px,py=3,3
        p=np
        pg=npg
        pa1,pa2=npa1,npa2
        pa=0

        if not test_piece(px,py) then
            GAMEOVER=true
            local hi=dget(0)>>12|dget(1)
            if score>hi then -- record new hiscore
                dset(0,(score%1)<<12)
                dset(1,score\1)
            end
            add_shake(4)
            sfx(12)
        end
    end

    np={1,1,1}
    local poss={0,1,2,3,4,5}
    npa1=pick(poss)
    npa2=pick(poss)

    poss={1,2,3}
    nxtbee-=1
    nxtsky-=1

    if nxtbee<0 and nxtsky<0 then
        del(poss,2)
    end

    if nxtbee<0 then
        np[pick(poss)]=4
        nxtbee=flr(3+lvl*.25)
    end

    if nxtsky<0 then
        np[pick(poss)]=3
        nxtsky=flr(7+lvl*.5)
        psky=rnd(3)\1
    end

    npg={[-2]={},[-1]={},[0]={[0]=np[2]},{},{}}
    ax,ay=gdir(3,3,npa1)
    bx,by=gdir(3,3,npa2)

    npg[ay-3][ax-3]=np[1]
    npg[by-3][bx-3]=np[3]

    ptim=0.5
    pcount+=1
end

function place_piece()
    for dy=-2,2 do
        local pl,gl=pg[dy],grid[py+dy]
        for dx,v in pairs(pl) do
            if v==4 then -- bee
                new_bee(px+dx,py+dy)
                v=1
            end
            gl[px+dx]=v
            flash[(py+dy)*row+px+dx]=2

            if v==3 then
                sky[(py+dy)*row+px+dx]=psky
            end
        end
    end


    bee_step()
    new_piece()
end


function get_radius(x,y,r)
    local nxt,nnxt={{x,y}},{}
    local done={[y*row+x]=true}
    local lst={{x,y}}

    for i=1,r do
        for _,p in pairs(nxt) do
            local x,y=p[1],p[2]
            for _,d in pairs(_dirs[y%2]) do
                local xx=x+d[1]
                local yy=y+d[2]
                if not done[yy*row+xx] then
                    done[yy*row+xx]=true
                    local tl=grid[yy] and grid[yy][xx]
                    if tl then
                        add(nnxt,{xx,yy})
                        if tl>0 then
                            add(lst,{xx,yy,i})
                        end
                    end
                end
            end
        end
        nxt,nnxt=nnxt,{}
    end

    return lst
end

function fill_honey(x,y,r)
    for _,p in pairs(get_radius(x,y,r)) do
        local x,y=p[1],p[2]
        local tl=grid[y][x]
        if tl==1 then
            grid[y][x]=4
            flash[y*row+x]=2
        end
    end
    add_shake(1.5)
end

function turn_honey(x,y,r)
    for _,p in pairs(get_radius(x,y,r)) do
        local x,y=p[1],p[2]
        local tl=grid[y][x]
        if tl==4 then
            grid[y][x]=2
            flash[y*row+x]=2
        end
    end
end

function pop_honey(x,y,r)
    local lst=get_radius(x,y,r)

    for i=1,3 do
        for m,p in pairs(lst) do
            local tl=grid[p[2]][p[1]]
            if tl==2 or tl==3 then
                flash[p[2]*row+p[1]]=i
            else
                lst[m]=nil
            end
        end
        _draw()
        flip()
    end

    --flip()

    sfx(11)
    local count=0
    local rads={}
    local ox=x*10-(y%2)*5
    local oy=y*3
    for _,p in pairs(lst) do
        if grid[p[2]][p[1]]==2 then
            count+=1
            --print(p[3]) stop()
            rads[p[3]]=(rads[p[3]] or 0)+1

            local xx=p[1]*10-(p[2]%2)*5
            local yy=p[2]*3
            create_star(gx+xx+4.5, gy+yy+1.5, atan2(xx-ox,yy-oy), min(p[3],3))
        end
        grid[p[2]][p[1]]=0
        bgrid[p[2]][p[1]]=nil
    end

    honey+=count
    for i=1,r do
        score+=((rads[i] or 0)*i*(lvl+1))>>12
    end

    lvl=flr(honey/15)
    add_shake(3.5)
end


function find_sky(x,y)
    -- want to get the equivalent best options for the next step towards a sky cell. do not care to store the rest of the path.

    local row=gw+2
    local done={}
    local paths={}
    local dirs={}

    local n=1
    local found

    local nxt,nnxt={{x,y}},{}

    local function step(x,y)
        local xx,yy
        for i,d in pairs(_dirs[y%2]) do
            xx=x+d[1]
            yy=y+d[2]
            local id=xx+yy*row
            if not done[id] then
                done[id]=true
                local v=grid[yy] and grid[yy][xx]
                if v==3 then -- sky!
                    found=id
                elseif v and v>0 then
                    paths[id]=n
                    add(nnxt,{xx,yy})
                end
            end
        end
    end

    paths[x+y*row]=0
    while not found and nxt[1] do
        for n in all(nxt) do
            step(n[1],n[2])
        end

        nxt,nnxt=nnxt,{}
        n+=1
    end

    if not found then return end
    -- found = sky, now to find the way back.

    nxt,nnxt={{found%row,found\row}},{}
    done={}

    local function step_back(x,y)
        local xx,yy
        for i,d in pairs(_dirs[y%2]) do
            xx=x+d[1]
            yy=y+d[2]
            local id=xx+yy*row
            if paths[id]==n then
                add(nnxt,{xx,yy})
            end
        end
    end

    n-=2
    while n>0 do
        for n in all(nxt) do
            step_back(n[1],n[2])
        end

        nxt,nnxt=nnxt,{}
        n-=1
    end

    return nxt
end

function bee_step()
    movt=bmovspd
    bmove={}
    outing={}
    newout={}

    local moving

    -- damn hivemind logic, ugh
    local bees={}
    local skies={}

    local beep={}
    local row=gw+2

    local nbgrid={}
    for y=0,gh-1 do
        nbgrid[y]={}
    end

    local cur={} -- current bee positions
    local wanted={} -- wanted positions, listing the bees that want them: wanted[pos]={bee1pos,bee2pos,etc}

    -- finding all current and wanted bee positions
    for y,lin in pairs(bgrid) do
        for x,b in pairs(lin) do
            local p=find_sky(x,y)

            local id=y*row+x
            cur[id]=true

            beep[id]={}
            if p then
                for k,d in pairs(p) do
                    local iid=d[2]*row+d[1]
                    if wanted[iid] then
                        add(wanted[iid],id)
                    else
                        wanted[iid]={id}
                    end
                    add(beep[id],iid)
                end
            else
                for _,d in pairs(_dirs[y%2]) do
                    local xx=x+d[1]
                    local yy=y+d[2]
                    local tl=grid[yy] and grid[yy][xx]
                    if tl and tl>0 then
                        local iid=yy*row+xx
                        if wanted[iid] then
                            add(wanted[iid],id)
                        else
                            wanted[iid]={id}
                        end
                        add(beep[id],iid)
                    end
                end
            end
        end
    end

    -- distributing positions
    local function take(id, iid)
        local lst=beep[id]
        for iid in all(lst) do
            if wanted[iid] then
                del(wanted[iid],id)
                if not wanted[iid][1] then
                    wanted[iid]=nil
                end
            end
        end
        cur[id]=nil
        wanted[iid]=nil

        local ox,oy=id%row,id\row
        local nx,ny=iid%row,iid\row

        nbgrid[ny][nx]=_revdir[oy%2][(ny-oy)*4+nx-ox]
        bmove[ny*row+nx]={ox,oy}

        moving=true

        if grid[ny][nx]==3 then
            outing[ny*row+nx]=true
        end
    end

    local lwst,low
    while true do
        -- looking for the wanted positions that have the least candidate bees.
        lwst,low={},999

        for iid,wt in pairs(wanted) do
            if not cur[iid] then
                if #wt<low then
                    lwst={iid}
                    low=#wt
                elseif #wt==low then
                    add(lwst,iid)
                end
            end
        end

        if not lwst[1] then -- no wanted positions left!
            break
        end

        if low==1 then -- positions that only one bee wants, thank god
            while lwst[1] do
                local iid=pick(lwst)
                if wanted[iid] then
                    take(wanted[iid][1],iid)
                end
            end
        else -- giving one disputed position to one random bee that wants it, hoping it will clear things up for other bees & positions
            local iid=pick(lwst)
            while not wanted[iid] do
                iid=pick(lwst)
            end
            local wt=wanted[iid]
            take(trnd(wt),iid)
        end
    end

    for id,_ in pairs(cur) do
        local x,y=id%row,id\row
        nbgrid[y][x]=bgrid[y][x]
    end

    bgrid=nbgrid
    if moving then
        sfx(5)
    end
end

function new_bee(x,y)
    bgrid[y][x]=pa
end



-- particles
function starburst(x,y,n,a,sz)
    local a=a or rnd(1)
    for i=1,n do
        create_star(x,y,a+i/n+rnd(.25/n),sz)
    end
end

function create_star(x,y,a,sz)
    sz=sz or 3
    local spd=40+rnd(40)

    add_particle({
        x=x,
        y=y,
        a=a+rnd(1),
        sz=sz,
        va=10+rnd(5),
        vx=spd*cos(a),
        vy=spd*sin(a),
        l=0.35+sz*0.1+rnd(0.2),
        upd=update_star,
        drw=draw_star,
    }, 8)
end

function update_star(s)
    s.x+=s.vx*DT
    s.y+=s.vy*DT
    s.a+=s.va*DT

    s.vx=lerp(s.vx,0,3*DT)
    s.vy=lerp(s.vy,0,3*DT)
    s.va=lerp(s.va,0,2.5*DT)

    s.l-=DT
    if s.l<0 then
        s.sz-=1
        if s.sz<=0 then
            del(particles,s)
        else
            s.l+=0.1
        end
    end
end

function draw_star(s)
    if s.l<0.1 then
        pal(7,10)
    end
    spr(s.sz==3 and 0x8a+(s.a*4-0.5)%4 or 0x8d+s.sz, s.x-3, s.y-3)
    pal(7,7)
end

function add_particle(s,dp)
    s.dp=dp
    for i,b in ipairs(particles) do
        if dp<s.dp then
            add(particles,s,i)
            return
        end
    end
    add(particles,s)
end

function update_particles()
    for s in all(particles) do
        if s.upd then s:upd() end
    end
end

function draw_particles()
    for s in all(particles) do
        if s.drw then s:drw() end
    end
end

do -- camera

    local camx,camy,camvx,camvy,shkx,shky,transx,transy,transt,tdx,tdy
    local tdur = 1.5

    function init_camera()
        camx,camy,camvx,camvy,shkx,shky,shkt,transx,transy,transt,tdx,tdy=0,-8,0,0,0,0,0,0,0,0,0,0
    end

    function update_camera()
        shkt = shkt-DT
        if shkt<0 then
            shkt = 0.030
            if abs(shkx)+abs(shky)<0.7 then
                shkx,shky=0,0
            else
                shkx=-(0.4+rnd(0.2))*shkx
                shky=-(0.4+rnd(0.2))*shky
            end
        end

        camx,camy = camx+camvx*.5,camy+camvy*.5

        if abs(camx)+abs(camy)>0.5 then
            local a = atan2(camx,camy)
            local d = sqrt(camx*camx+camy*camy)

            camvx = camvx-cos(a)*(0.25+max(d-2,0)*0.1)
            camvy = camvy-sin(a)*(0.25+max(d-2,0)*0.1)

            camvx = lerp_to(camvx, 0, DT*12, 0.1)
            camvy = lerp_to(camvy, 0, DT*12, 0.1)

            camx = lerp_to(camx, 0, DT*0.5, 0.1)
            camy = lerp_to(camy, 0, DT*0.5, 0.1)
        else
            camx,camy = 0,0
        end

        if transt>t() then
            local ti = (t()-transt-tdur)/tdur
            local v = (1-cos(ti*0.5))*0.5
            tdx=v*transx
            tdy=v*transy
        end
    end

    function get_camera()
        return round(camx+shkx+tdx),round(camy+shky+tdy)
    end

    function push_camera(a,pow)
        camvx=camvx+pow*cos(a)
        camvy=camvy+pow*sin(a)
        camx=camx+pow*cos(a)
        camy=camy+pow*sin(a)
    end

    function add_shake(p)
        local a = rnd(1)
        shkx,shky = shkx+p*cos(a),shky+p*sin(a)
    end

    function move_camera_to(x,y,dur)
        transx = -x
        transy = -y
        tdur = dur
        transt = t()+tdur
    end

end


-- utils

function gdir(x,y,dir)
    local d=_dirs[y%2][dir]
    return x+d[1],y+d[2]
end

function pick(tbl)
    local i=rnd(#tbl)\1+1
    return deli(tbl,i)
end

function trnd(tbl)
    return tbl[rnd(#tbl)\1+1]
end

function lerp(a,b,i)
    return (1-i)*a+i*b
end

function lerp_to(a,b,i,c)
    local v=(1-i)*a+i*b
    if abs(v-b)<c then
        return b
    else
        return v
    end
end

function round(a)
    return flr(a+.5)
end

-- i don't even like honey.
-- i'm grateful for the bees' hard work though


