--hOT wAX BY rEMY >O<
--POSTJAM VERSION

cartdata("hotwax_remy")

--for i=0,3 do -- wipe save /!\
--	dset(i,0)
--end

--DEV = true

--logs={}

function _init()
	t,DIFF,TITLE,DIRS=0,1,true,{[0]={-1,0}, {1,0}, {0,-1}, {0,1}}
	--GAMEOVER,TITLE=0
	init_colors()
	
	PLT=split"0x8c,0x88,0x03,0x89,0x8a,0x06,0x07,0x08,0x09,0x0a,0x0b,0x0c,0x0d,0x0e,0x0f"
	PLT[0]=0x80
	
	for i=0,3 do
		for j=0,15 do
			pal(j,PLT[DDRK[i][j]],1)
		end
		flip()
	end
	poke(0x5f2e,1)
	
	init_circles()
	
	init_pieces()
	
	init_game()
	music(0,nil,8)
end

function _update()
	dt = SLOW and 0.005 or 0.03
	t+=dt
	update_game()
end

function _draw()
	--pal(PLT,1)

	local n=min(t\.12,3)
	for j=0,15 do
		pal(j,PLT[DDRK[3-n][j]],1)
	end

	draw_game()
	
	--if btn(4,1) then
	--	rectfill(0,0,24,6,0)
	--	print(stat(1),0,0,7)
	--end
	--
	--draw_logs()
	
	--cls()
	--for i=0,255 do
	--	local a=0x6000+(i%64)+(i\64)*8*64
	--	poke(a,i)
	--	poke(a+64,i)
	--	poke(a+2*64,LIGHT0[i])
	--	poke(a+3*64,LIGHT0[i])
	--	poke(a+4*64,LIGHT1[i])
	--	poke(a+5*64,LIGHT1[i])
	--end
end



function init_game()
	BURNIN,GPN,player=ptbl(split"169,159",{{0,2},{0,2}}),{},ptbl(
		split"lvl,prog,score,qscore",
		split"1,0,0,0"
	)
	
	--for y=0,19 do
	--	for x=0,9 do
	--		--bset(x,y,0)
	--		--gset(x,y,0)
	--		rem_tile(x,y)
	--	end
	--end
	
	init_camera()
	new_turn()
	--new_piece(player)
	
	--GAMEOVER=t
end

local _holddown
function update_game()
	update_camera()
	update_particles()

	if TITLE then
		if btnp(4) then
			for i=0,20 do
				update_fires()
			end
		
			TITLE=nil
			sfx(4)
		end
		
		local dd=btnp(1) and 1 or btnp(0) and -1 or 0
		DIFF=mid(DIFF+dd,1,3)
		if dd~=0 then sfx(5) end
		player.lvl=split"1,10,15"[DIFF]
	
	elseif GAMEOVER then
	elseif wait then
		wait -=dt
		if wait <= 0 then
			wait = nil
		end
	elseif playing then

		player.tim = player.tim-1
		
		local dx = btnp(0) and -1 or btnp(1) and 1 or 0
		local da = btnp(4) and -1 or btnp(5) and 1 or 0
		
		local dy = player.tim<0 and 1 or 0
		
		if btnp(2) then -- drop
			dropping,dy,playing = true,2
			sfx(10)

		elseif btn(3) then -- lower
			if not _holddown or _holddown<=0 then
				sfx(_holddown or 8)
				_holddown,dy=2,1
			else
				_holddown-=1
			end
		else
			_holddown=nil
		end
		
		attempt_move(dx,dy,da)
		
		--	if btnp(5,1) then
		--		player.cur=8
		--	end
		--	if btnp(4,1) then
		--		player.cur=0
		--	end
			
	elseif dropping then
		attempt_move(0,2,0)
	
	elseif bombing then
		check_bombs()
		burning,bombing = true
	
	elseif burning then
		if update_fires() then
			--burning = nil
			--falling = true
			wait = wait or 0.25
		else
			falling,burning = true
		end
		
	elseif falling then
		if update_gravity() then
			-- wait?
			wait=0.05
		else
			check_snuf()
			check_catch()
			new_turn()
		end
	end
end

function draw_game()
	cls()
	GFX_FLAMES = {}
	
	CAMX,CAMY = get_camera()
	camera(-CAMX,-CAMY)
	
	draw_particles(nil,3)
	
	draw_board(8,-1)
	if (playing or dropping) and not TITLE then
		draw_fpiece(player.cur,8+player.x*8,player.y*6-1,player.a)
	end
	
	draw_ui()
	
	draw_particles(4,9)
	
	draw_fire()
	
	draw_particles(10)
	
	--for a,v in pairs(BURNIN) do
	--	local x,y=a%9,a\9
	--	circfill(8+x*8+4,y*6+2,3,11)
	--end
end



function end_turn()
	place(player)
	
	--update_fires()
	--while update_gravity() do end
	
	bombing,burning,dropping,playing = true
end

function new_turn()
	if player.prog >= 12 then
		player.lvl += 1
		player.prog -= 12
		sfx(18)
		LVLUP=t
	end

	new_piece(player)

	playing,locking,dropping,falling,burning = true
end


function attempt_move(dx,dy,da)
	if dx+dy*2+da*8==0 then return end
	--local chg

	if dx~=0 then
		if check_move(dx,0,0) then
			player.x += dx
			sfx(8)
		else
			sfx(9)
		end
	end
	
	if da~=0 then
		local res,ddx = check_move(0,0,da)
		if res then
			player.a+=da
			player.x+=ddx or 0
			--chg = true
			sfx(player.cur ~= 0 and 6)
		else
			sfx(9)
		end
	end
	
	if dy~=0 then
		if check_move(0,1,0) then
			player.y += check_move(0, dy, 0) and dy or 1
			timer()
			--chg = true
		else
			push_camera(-0.25, dropping and 4 or 0)
			end_turn()
		end
	end
	
	check_lock()
end

function check_move(dx,dy,da,rec)
	local x,y,a,pce = player.x+dx,player.y+dy,(player.a+da)%4,player.cur
	local d = PIECES[pce]
	
	--local xa,xb=d.xa,d.xb
	--local ya,yb=d.ya,d.yb
	
	local xa,ya,xb,yb = get_piece_bounds(pce,a)
	local dx,dy=flr(-(xa+xb)*.5),flr(-(ya+yb)*.5)
	x+=dx
	y+=dy
	
	local function nope()
		if da~=0 and not rec then
			if check_move(-1,0,da,true) then return true,-1 end
			if check_move( 1,0,da,true) then return true, 1 end
			return false
		else
			return false
		end
	end
	
	for yy=0,3 do
		local my=y+yy
		for xx=0,3 do
			local tl = get_piece_pt(pce, a, xx, yy)
			if tl~=0 then
				local mx=x+xx
				if my>=20 or mx<0 or mx>=9 or bget(mx,my)~=0 then
					return nope()
				end
			end
		end
	end
	
	return true
end

function place(p)
	local pce,a,x,y = p.cur,p.a,p.x,p.y
	
	if pce==0 then
		sfx(spread_fire(p.x, p.y)>0 and 12 or 15)
		return
	end
	
	sfx(dropping and 7 or 11)
	
	local xa,ya,xb,yb = get_piece_bounds(pce,a)
	local dx,dy=flr(-(xa+xb)*.5),flr(-(ya+yb)*.5)
	x+=dx
	y+=dy
	
	local over
	
	local g,n = get_gn(),0
	
	local lst={}
	
	for yy=0,3 do
		local my=y+yy
		
		for xx=0,3 do
			local tl = get_piece_pt(pce, a, xx, yy)
			if tl~=0 then
				if (yy<0) then over = true end
			
				local mx=x+xx
				--local tl=mget(pmx+xx,pmy+yy)
				--if tl~=0 then
				bset(mx,my,tl)
				gset(mx,my,g)
				--catch_fire(mx,my,tl)
				lst[my*9+mx]=tl
				n=n+1
				--end
				
				local bl=gget(mx,my+1)
				if my==19 or bl~=0 and bl~=g then
					dust_clouds(8+mx*8, my*6+5, 8, 0, 2+irnd(2))
				end
			end
		end
	end
	
	for i,tl in pairs(lst) do
		catch_fire(i%9,i\9,tl)
	end
	
	GPN[g]=n
	
	check_snuf()
	
	return not over
end

function new_piece(p)

	p.cur = p.nxt or irnd(#PIECES-1)+1
	p.a = p.nxta or irnd(4)

	p.nxtfire = (p.nxtfire or 6)-1
	p.nxtbomb = (p.nxtbomb or 20)-1
	
	if p.nxtfire == 1 then
		p.nxt = 0
	elseif p.nxtbomb==1 then
		p.nxt = #PIECES
		p.nxta=0
	else
		p.nxt = irnd(#PIECES-1)+1
		if p.nxt==p.cur then -- NES Tetris style baby
			p.nxt=irnd(#PIECES-1)+1
		end
		p.nxta=irnd(4)
	end
	
	if p.cur==0 then
		p.nxtfire = 5+p.lvl\2
	elseif p.cur == #PIECES then -- bomb
		p.nxtbomb=20
	end
	if p.nxtbomb==p.nxtfire then p.nxtfire+=1 end
	
	--local pd=PIECES[p.cur]
	
	--p.cur=0
	
	local xa,ya,xb,yb = get_piece_bounds(p.cur,p.a)
	local dx,dy=flr(-(xa+xb)*.5),flr(-(ya+yb)*.5)
	
	local yy
	for y=0,3 do
		for x=0,3 do
			if get_piece_pt(p.cur,p.a,x,y)~=0 then
				yy=y
				break
			end
		end
		if yy then break end
	end
	--log(yy)
	p.x,p.y = 4,-yy-dy
	
	timer()
	
	while not check_move(0,0,0) do
		p.y-=1
		GAMEOVER=t
		music(3)
	end
end

function timer()
	--player.tim = 32-player.lvl*2
	player.tim = 32/(1+player.lvl*.25)
	--check_lock()
	--p.tim=29999
end

function check_lock()
	locking = not check_move(pip"0,1,0,true")
	if locking then
		player.tim = max(player.tim, 15)
	end
	return true
end


do -- fire

	function spread_fire(x,y,v,live)
		local n=0
		
		local function burn_nei(x,y,sd)
			if fbget(x,y,sd) then
				local a = y*9+x
				if not BURNIN[a] and bget(x,y)<16 then
					sfx(13)
				end
				
				local tbl = BURNIN[a] or {new=not live}
				tbl[sd] = (tbl[sd] or 0)+(v or 0)
				BURNIN[a] = tbl
				n+=1
			end
		end
		
		for i,d in pairs(DIRS) do
			burn_nei(x-d[1],y-d[2],i)		
		end
		
		return n
	end

	function burn(x,y,v)
		rem_tile(x,y)
		
		-- burn neighbour candles
		local n = spread_fire(x,y,v,true)
		
		if TITLE then return end
		
		-- score
		v=min(v,10)*player.lvl
		--v*=v
		if n==0 then -- burn out! but in a good way!
			--local v=score*score
			score_txt(v, x, y, 4)
			score_txt(-1, x, y) -- will snap above the previous score_txt automatically
			add_score(v*4)
			sfx(14)
		else
			--local v=score*score
			score_txt(v, x, y)
			add_score(v)
			sfx(22+min(sqrt(v),8))
		end
		
		player.prog+=1
	end

	function catch_fire(x,y,tl)
		local burn,a,burnb={caught=true},y*9+x
		
		for i=0,3 do
			if fget(tl,i) then
				local d=DIRS[i]
				local x,y=x+d[1],y+d[2]
				
				if bget(x,y)==0 then
					local v=-1
					
					for j=0,3 do
						--if (i+1)%2==j%2 and i\2==j\2 then
							local dd=DIRS[j]
							local xx=x-dd[1]
							local yy=y-dd[2]
							
							if xx>=0 and xx<9 and yy<=19 and yy>=0 then
								local a=yy*9+xx
								local found=BURNIN[a]
								local need = j
								if found and not found.caught and found[need] then
									v=max(v,found[need])
								end
							end
						--end
					end
					
					if v>=0 then
						burn[i]=v
						burnb=true
					end
				end
			end
		end
		
		if burnb then
			exburn = BURNIN[a]
			if exburn and (exburn[0]or exburn[1]or exburn[2]or exburn[3]) then
				for i=0,3 do
					if burn[i] then
						exburn[i] = max(exburn[i] or 0, burn[i])
					end
				end
			else
				BURNIN[a]=burn
			end
			sfx(16)
		end
		
	end

	local cont
	function update_fires()
		local oburn
		if cont then
			oburn = cont
		else
			oburn = copy_table(BURNIN)
			--BURNIN = {}
		end
		--local oburn = cont or BURNIN
		
		--local oburn = BURNIN
		--BURNIN = {}
		
		for i,d in pairs(oburn) do
			oburn[i] = nil
			iii,ddd=i,d
			if d.new or d.caught then
				BURNIN[i],d.new,d.caught=d
			else
				local x,y,v=i%9,i\9,0
				
				for sd=0,3 do
					local pw=d[sd]
					if pw then
						v=max(v,pw+1)
					end
				end
				
				BURNIN[i] = nil
				burn(x,y,v)
				
				cont = oburn
				return true
			end
		end
		
		cont = nil
	end

	function draw_flame(x,y,v,lay)
		local rseed=(rnd()<<16)|rnd()
		
		srand(y*9+x+(lay>>1))
		if lay<0 then
			local v=rnd()
			srand(rseed)
			return v
		end
		
		local col,r,ti = sget(min(v,7),5+lay),3.5-lay,t*2
		
		local ka=rnd()
		circfill(x,y,r-1+cos(ti+ka),col)
		for i=1,32 do
			local vi=i*0x.08
			
			local l=((vi+rnd(0.042))*8+ti)%8
			
			local a,b,c,d=rnd(),rnd(),rnd(),rnd()
			l/=2
			
			if l<1 then
				local dy,rr,dx = -l*(8+a*2),(1-l)*r-c*2,(r-1)*(0.5+0.5*l)*cos(l+d)
				circfill(x+dx,y+dy,rr,col)
			end
		end
		
		srand(rseed)
	end

	function flame_at(x,y,s,wick)
		GFX_FLAMES[y*128+x] = {s or 0,wick}
	end

	fire_track=0
	function draw_fire()
		if GAMEOVER then return end
		
		local ftrack=1
		
		local tbl,tbl2={},{}
		
		local function add_line(y, xa, xb, p)
			if y<0 or y>=128 then return end
			y=flr(y)
			--xa=flr(mid(xa,0,127)*.5)
			--xb=flr(mid(xb,0,127)*.5)
			xa=flr(max(xa,0)*.5)
			xb=flr(min(xb,127)*.5)
			
			local tb = p==0 and tbl or tbl2
			
			if not tb[y] then
				tb[y]={[xa]=xb}
				return
			end
			
			local lin=tb[y]
			::light_ov::
			for a,b in pairs(lin) do
				if xa>=a and xb<=b then
					return -- already contained in an existing line
				elseif xa<=b and xb>=a then
					xa,xb,ov,lin[a]=min(xa,a),max(xb,b),true
					goto light_ov
				end
			end
			lin[xa]=xb
		end
	
		local ti=t
		for i,s in pairs(GFX_FLAMES) do
			ftrack=0
			local x=i%128+CAMX
			local y=i\128+CAMY
			local v = draw_flame(x,y,s[1],-1)
			
			local r=8+s[1]*2+2.5*cos(ti+v)
			r=flr(min(r,32))
			local crcl=CIRCLES[r]
			for yy=0,r do
				local v=crcl[yy]
				add_line(y-yy-1, x-v, x+v-1, 0)
				add_line(y+yy, x-v, x+v-1, 0)
			end
			
			r=r-3
			local crcl=CIRCLES[r]
			for yy=0,r do
				local v=crcl[yy]
				add_line(y-yy-1, x-v, x+v-2, 1)
				add_line(y+yy, x-v, x+v-2, 1)
			end
		end
		
		local function light_up(tbl,map)
			for y,lin in pairs(tbl) do
				for xa,xb in pairs(lin) do
					local a,l=0x6000+y*64+xa,xb-xa
					
					for i=0,l do
						a+=1
						poke(a,map[@a])
					end
				end
			end
		end
		light_up(tbl, LIGHT0)
		light_up(tbl2,LIGHT1)
		
		pal(1,0)
		for j=0,1 do
			for i,s in pairs(GFX_FLAMES) do
				y=i\128
				x=i%128
				draw_flame(x,y,s[1],j)
				if s[2] then
					s[2]()
				end
				if rnd(3)<j then
					smoke(x,y)
				end
			end
		end
		pal(1,1)
		
		if ftrack~=fire_track then
			for i=0,15 do
				local a=0x3100+i*4+2
				poke(a,(@a&0xbf)|(ftrack*0x40))
			end
			fire_track=ftrack
		end
	end

	function check_snuf()
		for i,d in pairs(BURNIN) do
			local x,y=i%9,i\9
			
			for j,dd in pairs(DIRS) do
				local x,y=x+dd[1],y+dd[2]
				if d[j] and (bget(x,y)~=0 or y>=20) then
					d[j]=score_txt(0, x, y)
				end
			end
			
			if not (d[0] or d[1] or d[2] or d[3]) then
				BURNIN[i]=nil
				sfx(15)
			end
			
		end
	end

	function check_catch()
		if not gravdrop then gravdrop={} end
		local bw=9
		for i,tl in pairs(gravdrop) do
			local x,y=i%bw,i\bw
			catch_fire(x,y,tl)
		end
		gravdrop={}
	end

end

do -- bomb
	function check_bombs()
		local burns = copy_table(BURNIN)
		for i,d in pairs(burns) do
			if not (d.new or d.caught) then
				local x,y=i%9,i\9
				local tl = bget(x,y)
				if tl~=0 and tl<0x10 then -- bomb!
					boom(x,y)
				end
			end
		end
	end

	function boom(x,y)
		local n=0
		for i=0,1 do
			for yy=-2,2 do
				for xx=-2,2 do
					if abs(xx)+abs(yy)<4 then
						local x=x+xx
						local y=y+yy
						if x>=0 and x<9 and y>=0 and y<20 then
							local tl=bget(x,y)
							
							if tl>0x10 then
								n+=1
							end
							
							rem_tile(x,y)
							spread_fire(x,y,i*n)
						end
					end
				end
			end
		end
		
		sfx(17)
		boom_fx(8+x*8+4, y*6+2)
		
		local scr = n*n*player.lvl
		add_score(scr)
		score_txt(scr, x, y,2, 2)
		
		wait=.35*.5
	end
end

function update_gravity()
	local done = {[0]=true}
	
	do -- verify g integrity
		local done={[0]=true}
		
		local function count(x,y,g)
			local n,lst=0,{}
			local checked={}
			
			local function recurs(x,y)
				if checked[y*9+x] then return end
				checked[y*9+x] = true
				
				if gget(x,y)~=g then
					return
				end
			
				if y>=20 then
					return
				end
				
				n+=1
				lst[y*9+x]=true
				
				--circfill(8+x*8+4,y*6,3,7+n)
				--flip()
				--flip()

				
				recurs(x-1,y)
				recurs(x+1,y)
				recurs(x,y-1)
				recurs(x,y+1)
			end
			
			recurs(x,y)
			return n,lst
		end
		
		for y=19,0,-1 do
			for x=0,8 do
				local g=gget(x,y)
				if not done[g] then
					local n,lst=count(x,y,g)
					
					if n<GPN[g] then
						local ng=get_gn()
						GPN[ng]=n
						GPN[g]=GPN[g]-n
						
						for a,_ in pairs(lst) do
							local x,y=a%9,a\9
							gset(x,y,ng)
						end
						
						g=ng
					end
					
					done[g]=true
				end
			end
		end
	end
	
	
	
	local function check(x,y,g)
		local checked = {}
		
		local function recurs(x,y)
			if checked[y*9+x] then return end
			checked[y*9+x] = true
			
			if gget(x,y)~=g then
		--	circfill(8+x*8+4,y*6,3,8)
		--	flip()
		--	flip()
				return
			end
		
			if y>=19 then
		--	circfill(8+x*8+4,y*6,3,12)
		--	flip()
		--	flip()
				return true -- safe
			end
			
			local bl=gget(x,y+1)
			if bl~=0 and bl~=g then
		--	circfill(8+x*8+4,y*6,3,11)
		--	flip()
		--	flip()
			
				return true
			end
			
		--	circfill(8+x*8+4,y*6,3,9)
		--	flip()
		--	flip()

			return recurs(x-1,y) or recurs(x+1,y) or recurs(x,y-1) or recurs(x,y+1)
		end
		
		return recurs(x,y)
	end
	
	local function drop(x,y,g)
		local checked,drp,lst = {},{},{}
		
		local function recurs(x,y)
			if checked[y*9+x] then return end
			checked[y*9+x] = true
			
			if gget(x,y)~=g then
				return
			end
			
			lst[y*9+x] = bget(x,y)
			
			if gget(x,y+1)==0 then
				drp[y*9+x]=true
			end
			
			recurs(x-1,y)
			recurs(x+1,y)
			recurs(x,y-1)
			recurs(x,y+1)
		end
		recurs(x,y)
		
		local far=99
		
		for i,_ in pairs(drp) do
			local x,y=i%9,(i\9)+1
			local f=1
			
			while y<19 do
				local bl=gget(x,y+1)
				
				if bl~=0 and bl~=g then
					break
				end
				
				f+=1
				y+=1
			end
			
			far=min(far,f)
		end
		
		local final = far==1
		far=1
		
		local burns = {}
		for i,_ in pairs(lst) do
			local x,y=i%9,(i\9)
			burns[i] = BURNIN[i]
			BURNIN[i]=nil
			bset(x,y,0)
			gset(x,y,0)
		end
		
		for i,tl in pairs(lst) do
			local x,y=i%9,(i\9)+far
			bset(x,y,tl)
			gset(x,y,g)
			local ni=y*9+x
			BURNIN[ni]=burns[i]
			
			if final then
				--catch_fire(x,y,tl)
				gravdrop[ni]=tl
			
				if drp[i] then -- dust clouds
					dust_clouds(8+x*8, y*6+5, 8, 0, 2+irnd(2))
				end
			end
		end
		
		if final then
			add_shake(1.5)
			check_snuf()
			check_catch()
		--	push_camera(-0.25,2)
		end
	end

	for x=0,8 do
		local tl = gget(x,19)
		if tl~=0 then
			done[tl] = true
		end
	end
	
	for y=18,0,-1 do
		for x=0,8 do
			local tl = gget(x,y)
			if not done[tl] then
				if gget(x,y+1)==0 then
				--	circfill(8+x*8+4,y*6,3,8)
				--	flip()
				--	flip()
					if not check(x,y,tl) then
						drop(x,y,tl)
						return true
					end
				else
				--	circfill(8+x*8+4,y*6,3,11)
				--	flip()
				--	flip()
					done[tl] = true
				end
			end
		end
	end
	
	
end

function get_piece_bounds(p,a)
	local d=PIECES[p]
	a=a%4
	
	local xa,xb,ya,yb=d.xa,d.xb,d.ya,d.yb
	
	local mx,my
	if a==0 then
		return xa,ya,xb,yb
	elseif a==1 then
		return 3-yb,xa,3-ya,xb
		--return ya-xa, (3-xb)-ya
	elseif a==2 then
		return 3-xb,3-yb,3-xa,3-ya
		--return (3-xb)-xa,(3-yb)-ya
	elseif a==3 then
		return ya,3-xb,yb,3-xa
		--return (3-yb)-xa, xa-ya
	end
end

function get_piece_pt(p,a,xx,yy)
	
	local d=PIECES[p]
	a=a%4
	
	local xa,xb,ya,yb=d.xa,d.xb,d.ya,d.yb
	
	local mx,my
	if a==0 then
		mx=xx
		my=yy
	elseif a==1 then
		mx=yy
		my=3-xx
		--mx=(ya-xa)+yy
	elseif a==2 then
		mx=3-xx
		my=3-yy
		--mx=xb-(xx-xa)
		--my=yb-(yy-ya)
	elseif a==3 then
		mx=3-yy
		my=xx
		--mx=yb-(yy-ya)
		--my=(xa-ya)+xx
	end
	
	if mx<0 or mx>3 or my<0 or my>3 then return 0 end
	
	local tl = mget(p*4+mx,my)
	
	if tl==0 then return 0 end
	return tl+a
end


function draw_board(x,y)
	y=y-2

	for yy=0,19 do
		for xx=0,9-1 do
			local tl=bget(xx,yy)
			if tl~=0 then
				local x,y=x+xx*8,y+yy*6
				if tl<0x10 and BURNIN[yy*9+xx] then
					if t%1<0.5 then
						for i=0,15 do pal(i,LIT[i]) end
					end
					x+=0.5*cos(t*5)
					spr(tl,x,y)
					draw_stub(x,y,xx,yy+12,tl, true)
					for i=0,15 do pal(i,i) end
				else
					spr(tl,x,y)
					draw_stub(x,y,xx,yy+12,tl, true)
				end
			end
		end
	end
end

function draw_fpiece(n,x,y,a)
	if n==0 then
		if NOPAL then return end -- ignore outline draw
		flame_at(x+4,y+3-2)
		return
	end

	local mx,my = n*4,0
	
	y=y-2
	
	local xa,ya,xb,yb = get_piece_bounds(n,a)
	local dx,dy=flr(-(xa+xb)*.5),flr(-(ya+yb)*.5)
	
	for yy=0,3 do
		for xx=0,3 do
			--local til=mget(mx+xx,my+yy)
			local til=get_piece_pt(n,a,xx,yy)
			if til~=0 then
				local xxx=x+(xx+dx)*8
				local yyy=y+(yy+dy)*6
				spr(til, xxx, yyy)
				draw_stub(xxx, yyy, mx+xx, my+yy, til, false)
			end
		end
	end
	
	
	
end

function draw_stub(x,y,mx,my,til,burnin)
	local msk = fget(til)
	local n = (til+(til\16))%8
	local fp = n>4
	n = n%0x3
	
	local p=TILES[til]
--if not p then return end
	local ca=p.ca
	if not NOPAL then
		pal(6, ca)
		pal(13, p.cb)
		pal(7, p.cc)
	end
	local stb = p.stubs
	
	burnin = burnin and BURNIN[(my-12)*9+mx]
	
	local g=my<12 and 0 or gget(mx,my-12)
	local pxx = mx%4
	local pyy = my
	local pn = mx\4
	local pa = til%4
	
	if msk&0x1~=0 then
		if (my>=12 and mget(mx-1,my) or get_piece_pt(pn,pa,pxx-1,pyy))==0 then
			spr(0x30, x-5, y+stb[0])
			local function wick()
				spr(0x38+n, x-7, y+stb[0]+1, 1, 1, false, fp)
			end
			wick()
			
			if burnin and burnin[0] then
				flame_at(x-3, y+stb[0]+4, burnin[0], wick)
			end
		elseif g>0 and gget(mx-1,my-12)~=g then
			spr(0x3e, x-5, y+stb[0])
		end
	end
	
	if msk&0x2 ~= 0 then
		if (my>=12 and mget(mx+1,my) or get_piece_pt(pn,pa,pxx+1,pyy))==0 then
			spr(0x31, x+5, y+stb[1])
			local function wick()
				spr(0x38+n, x+7, y+stb[1]+1, 1, 1, true, fp)
			end
			wick()
			
			if burnin and burnin[1] then
				flame_at(x+11, y+stb[1]+4, burnin[1], wick)
			end
		elseif g>0 and gget(mx+1,my-12)~=g then
			spr(0x3f, x+5, y+stb[1])
		end
	end
	
	if msk&0x4 ~= 0 and (my>=12 and mget(mx,my-1) or get_piece_pt(pn,pa,pxx,pyy-1))==0 then
		spr(0x32, x+stb[2], y-4)
		local function wick()
			spr(0x34+n, x+stb[2], y-6, 1, 1, fp)
		end
		wick()
		
		if burnin and burnin[2] then
			flame_at(x+stb[2]+4, y-3, burnin[2], wick)
		end
	end
	
	if burnin and msk&0x8 ~= 0 and (my>=12 and mget(mx,my+1) or get_piece_pt(pn,pa,pxx,pyy+1))==0 then
		spr(0x33, x+stb[3], y+5)
		local function wick()
			spr(0x3c+(n%2), x+stb[3], y+7, 1, 1, fp)
		end
		wick()
		
		if burnin and burnin[3] then
			flame_at(x+stb[3]+4, y+10, burnin[3], wick)
		end
	end
	
	if not NOPAL then
		pal(7,7)
		pal(6,6)
		pal(13,13)
	end
	
end



function add_score(n)
	player.score = player.score+n
	if player.score>=10000 then
		player.score-=10000
		player.qscore+=1
	end
end

local ui_score=0
function draw_ui()
--	local bx = 8
--	local bw = 9*8
--	local by = 120
	
	-- SHADOW
	fillp(0xaaaa)
	circfill(pip"104, 40, 12, 1")
	circfill(pip"103, 40, 12, 1")
	fillp()
	circfill(pip"104, 40, 8, 1")
	circfill(pip"103, 40, 8, 1")
	
	-- NEXT FIRE
	
	local function sprr(sp,x)
		palt(1,true)
		pal(7,1)
		spr(sp, x+1, 49)
		pal(7,12)
		spr(sp, x, 48)
		palt(1,false)
		pal(1,1)
		pal(7,7)
	end
	
	local nxt=player.nxtfire
	if nxt<=3 then
		sprr(45, 112)
		sprr(0x20+nxt, 106)
	end
	
	local nxt=player.nxtbomb
	if nxt<=3 then
		sprr(46, 88)
		sprr(0x20+nxt, 95)
	end
	
	
	-- DEMON
	--player.score=9999
	
	local p=player.qscore*5+player.score/2000
	--if player.qscore>0 then
	--	p=10
	--else
	--	p=sqrt(player.score)/10
	--end
	
	local n=p*0.65-1+0.5*cos(t*.35)
	
	for i=7,15 do
		local v=mid(n+(i-7)*0.125,5,0)
		pal(i, sget(v,1))
	end
	
	--spr(0xe0, 88, 76, 4, 2)
	spr(pip"0xc4,88,76,2,2")
	spr(pip"0xc4,104,76,2,2,true")
	
	pal(NORM)
	
	local v=min(p*0.4,4)-1
	if v>=0 then
		local vv=v*2\3
		local nv=max(vv,1)
	
		local sp=0xc6+flr(v)*16
		local co=cos(t*.5)
		local si=sin(t*.5)
		
		spr(0xc0+vv*16, 88, 78.5+si-nv*4, 4, nv)
		
		local x=96.5+co -4
		local y=77+1.5*si -4
		
		pal(8,0)
		spr(sp, x-1, y)
		spr(sp, x+1, y)
		spr(sp, x, y-1)
		spr(sp, x, y+1)
		pal(8,8)
		spr(sp, x, y)
		
		local x=96.5+16-co -4
		--local y=72+2.5*si -4
		
		pal(8,0)
		spr(sp, x-1, y,pip"1,1,true")
		spr(sp, x+1, y,pip"1,1,true")
		spr(sp, x, y-1,pip"1,1,true")
		spr(sp, x, y+1,pip"1,1,true")
		pal(8,8)
		spr(sp, x, y,pip"1,1,true")
	end
	
	-- SCORE & LVL
	local v=(player.score>>16)+min(player.qscore,9)
	if ui_score>v then
		ui_score=0
	elseif ui_score<v then
		local df=v-ui_score
		ui_score += max(df*0.25, 0x.0001)
		ui_score = min(ui_score,v)
	end
	
	local disp = ui_score
	pal(1,0)
	if TITLE or (GAMEOVER and t%1<0.5) then
		spr(pip"0x10, 85, 100, 4, 1")
		disp = dget(DIFF)
	elseif GAMEOVER and ui_score>dget(DIFF) then
		HISCORE=true
		dset(DIFF,ui_score)
	else
		spr(pip"0x12, 88, 100, 4, 1")
	end
	
	local vq,v=flr(disp),(disp&0x0.ffff)<<16
	
	local x,y=114,106--min(player.score, 9999)
	for i=0,3 do
		spr(0x20+(v%10), x, y)
		v=v\10
		x-=6
	end
	spr(0x20+min(vq, 9), x, y)
	
	-- LEVEL
	local ti=t-(LVLUP or -5)
	if ti<0.5 and ti%0.1<0.05 then
		pal(7,12)
	end
	
	spr(pip"0x02, 89, 112, 2, 1")
	local n,x,y=min(player.lvl,99),112,112
	for i=0,1 do
		spr(0x20+(n%10), x, y)
		n=n\10
		x-=6
	end
	
	pal(7,7)
	pal(1,1)
	
	
	-- MAP BOARD
	palt(0,false)
	palt(14,true)
	local mx,my=100,12
	for yy=-4,19 do
		for xx=-4,21 do
			local tl=mget(mx+xx,my+yy)
			if tl~=0 then
				spr(tl,xx*8,yy*8)
			end
		end
	end
	--palt(0,true)
	--palt(14,false)
	--palt()
	
	
	-- TITLE // GAMEOVER // NEXT PIECE
	if TITLE then
		palt()
		local ti=-t*0.25
		local dx,y=22+4.5*cos(ti),40+flr(3*sin(ti))
		

		bspr(y,1,104-dx,pip"96,64,32,16")
		bspr(y,1,104+dx,pip"96,80,32,16")
		flame_at(104+flr(dx)-8,y-5,3)
		
		
		color(13)
		for i=1,3 do
			?split"mOVE:,dROP:,rOTA:"[i],129,50+i*6
			?split"⬅️➡️,⬆️⬇️,🅾️❎"[i],152,50+i*6
		end
		
		
		?pip"<        >, 128, 92,7"
		?split"nORMAL, hARD,  wAX"[DIFF],pip"136,92,7"
		?split",,wHISPERER"[DIFF],pip"130,98,7"
		
		if t%1>=.5 then
			?pip"🅾️/z,96,80,7"
		end
	elseif GAMEOVER then
		local ti=t-GAMEOVER-1
		--local v=player.qscore>0 and 1 or player.score/10000
		local v=min(player.qscore*.5+player.score/20000,1)
		
		if ti>=0 and ti<.8 then
			add_shake(v*3-ti)
		end
		
		if ti>0.5+v*.7 then
			local v=min(v*4,4)\1+1
			print(split"yOU CAN DO,kEEP GOING,wE ARE,aLMOST,mY SLUMBER"[v], pip"129, 58, 7")
			print(split" BETTER,   ...,  CLOSE...,  THERE...,IS ENDED!"[v], pip"131, 66, 7")
		end
		
		if v>=1 and ti>2 then
			for y=0,24 do
				poke4(0x206f+y*128,0)
			end
			ti-=2
			
			local p=min(ti-1.3,1)*4
			for i=1,p do
				for y=0,127 do
					--for x=24,40 do
					for x=0,63,4 do
						local a=0x6000+y*64+x
						poke4(a,DARK[%(a+2)] | DARK[%a]>><16)
					end
				end
			end
			
			ti=max(ti-1,0)*.5
			
			local scl=max(ti*(ti+1)*5-5,1)
			local dy=56*scl*max(cos(ti),0)
			local pya,pyb=76-dy,81+dy*.2
			
			pal(DRK)
			--bspr(64+(scl-1)*16,max(scl*.6,1),pip"104, 64, 112,32,16")
			bspr(64+8-dy/7+(scl-1)*16,max(scl*.6,1),pip"104, 64, 112,32,16")
			pal(NORM)
			
			pal(15,7)
			bspr(pya-8*scl, scl, pip"104, 96, 96, 32, 24")
			
			bspr(pyb+4*scl, scl, pip"104, 64, 96, 32, 16")
			
			--if ti>=0.47 and ti<0.5 then
			if ti>=0.22 and ti<0.25 then
				add_shake(16)
				sfx(3)
			end
			
			if ti>1.15 then
				sfx(2)
				for i=0,15 do
					--memcpy(0x5800+rnd(0x2800),rnd(0x3000),rnd(0x800))
					memcpy(0x6000+rnd(0x2000),rnd(0x2000),rnd(0x800))
					flip()
				end
				run()
			end
		else
			local c=mid(0,v*5,ti*4)
			pal(8,sget(8+c,5))
			pal(15,sget(8+c,6))
		
			spr(pip"0xcc,88,0,4,1")
		
			if ti>0.6 and btnp(4) then run() end
		end
		
	else
		-- NEXT PIECE
		palt()
		
		local pce,a = player.nxt,player.nxta or 0
		local d=PIECES[pce]
		
		local xa,ya,xb,yb = get_piece_bounds(pce,a)
		
		local x,y = 104-((xb-xa+1)%2)*4, 41-((yb-ya+1)%2)*3
		--local x,y = 104-(d.xa+d.xb)*4-4, 40-(d.ya+d.yb)*3-1
		for i=0,15 do pal(i,0) end NOPAL=true
		draw_fpiece(pce, x-1, y, a)
		draw_fpiece(pce, x+1, y, a)
		draw_fpiece(pce, x, y-1, a)
		draw_fpiece(pce, x, y+1, a)
		for i=0,15 do pal(i,i) end NOPAL=nil
		draw_fpiece(pce, x, y, a)
	--frame(90, 6, 122, 38)
	end
	
	palt()
	pal(NORM)
end


do -- particles

	local particles = {}

	function update_particles()
		local pts=copy_table(particles)
		for i,s in pairs(pts) do
			s:upd()
		end
	end
	
	function draw_particles(dpa, dpb)
		dpa=dpa or -99
		dpb=dpb or 99
		
		local pts=copy_table(particles)
		local i=1
		while pts[i] and pts[i].dep<dpa do i+=1 end
		while pts[i] and pts[i].dep<=dpb do
			pts[i]:drw()
			i+=1
		end
	end
	
	
	
	function clear_particles()
		particles = {}
	end
	
	function add_part(s)
		s.dep = s.dep or 0
		local i=1
		while particles[i] and particles[i].dep < s.dep do
			i+=1
		end
		return add(particles, s, i)
	end
	
	function del_part(s)
		del(particles, s)
	end


	-- dust clouds
	function dust_clouds(x,y,dx,dy,n)
		for i=1,n do
			local xx,yy = (i-1)/n*dx + rnd(dx/n),rnd(dy)
			
			add_part(ptbl(
				split"x,y,vx,vy,r,stt,k,dep,upd,drw", {
					x+xx,
					y+yy,
					(xx-dx*.5)+got(1),
					(yy-dy*.5)+got(1),
					1+rnd(2),
					t,
					2+rnd(2),
					5,
					function(s)
						s.x += s.vx*0.2
						s.y += s.vy*0.2
						
						s.vx,s.vy = lerp(s.vx, 0, 0.1),lerp(s.vy, -0.33, 0.1)
						
						del_part((t-s.stt)*s.k >= 3 and s)
					end,
					function(s)
						local l,ptrns = (t-s.stt)*s.k, split"0x0000,0xa5a5,0xafaf,0xbfef,0xffff"
						fillp(ptrns[flr(l)+1]|0x.8)
						circfill(s.x, s.y, s.r, 6)
						fillp()
					end,
				}
			))
		end
	end

	-- score num
	function score_txt(num, x, y, mult)
		local len=1
		if num>0 then
			local v=num
			while v>0 do
				len+=1
				v\=10
			end
		else
			len=8
		end
	
		if mult then len+=2 end
		
		local hw=len*2.5
		x=mid(x*8, hw, 128-hw)+12
		
		::check_overlap::
		for p in all(particles) do
			if p.num and abs(p.x-x)<hw+p.hw and p.y==y then
				y-=1
				goto check_overlap
			end
		end
		
	--	local ov,xx,w = true, x-len*2.5-6, len*5
	--	local xxb = xx+w
	--	
	--	while ov do
	--		ov=false
	--		for _,p in all(part) do
	--			if p.upd==upd_score_txt then
	--				local xb=p.x-p.len*2.5-6
	--				local wb=len*5
	--				local xbb=xb+wb
	--				if ((y>p.y and y<p.y+6) or (y+6>p.y and y+6<p.y+6)) and ((xxb>xb and xxb<xbb) or (xx>xb and xx<xbb)) then
	--					ov = true
	--					y = p.y-6
	--				end
	--			end
	--		end
	--	end
		
	
		add_part(ptbl(
			split"x,y,hw,stt,num,mult,len,dep,upd,drw",{
			x,
			y,
			hw,
			t,
			num,
			mult,
			len,
			10,
			function(s)
				del_part((t-s.stt)>1+s.len*0.0666 and s)
			end,
			function(s)
				local ti,x,y=(t-s.stt)*1.5,s.x+s.hw-5,s.y*6-12
				
				pal(1,0)
				
				local v,mult=s.num,s.mult and 2 or 0
				
				for i=s.len,1,-1 do
					local vt=0.6+(s.len-i)*0.1-ti
					if vt<=0.6 and vt>-1 then
						local dy,sp=sin(max(vt,0))*3.5,v>0 and (0x20+(v%10)) or 0x2c
						
						if s.num==0 then
							sp=0x15+i
						elseif s.num==-1 then
							sp=0x03+i
						elseif mult>0 then
							if mult==2 then
								sp=0x20+s.mult
							else
								sp=0x1e
							end
						end
						
						spr(sp, x, y+dy)
					end
					
					if mult and mult>0 then
						v*=10
						mult=mult-1
					end
					
					x-=5
					v\=10
				end
				
				pal(1,1)
			end,
		}))
	end

	-- smoke
	function smoke(x,y,a,spd,r)
		local spd,a=spd or (rnd(30)),a or rnd(1)
		add_part(ptbl(split"x,y,vx,vy,r,dep,upd,drw",{
			x,
			y,
			spd*cos(a),
			spd*sin(a),
			r or rnd(3),
			0,
			function(s)
				s.x+=s.vx*dt
				s.y+=s.vy*dt
				s.vx,s.vy = lerp(s.vx,0,6*dt),lerp(s.vy,-30,6*dt)
				
				if s.y<-16 then
					del_part(s.y<-16 and s)
				end
			end,
			function(s)
				fillp(s.r>=2 and 0xaaaa.8)
				circfill(s.x,s.y,s.r,1)
				fillp()
			end,
		}))
	end

	-- boom
	local function upd_boom(s)
		local ti=t-s.stt
		if ti>=.15 then
			del_part(s)
			SLOW=nil
		end
	end
	
	local function drw_boom(s)
		local ti=(t-s.stt)*6
		local r,rb=21,18
		
		local pow=1+flr(5*cos(ti*0.25))--flr(4-ti*3)
		local light=LIGHT2
		local lightb=LIGHT1
		for yy=-r,r do
		for xx=-r,r,2 do
			local x,y=s.x+xx,s.y+yy
			if y>=0 and y<128 and x>=0 and x<128 then
				local a=0x6000+y*64+flr(x*.5)
				local nx=xx+.5
				if nx*nx+yy*yy<rb*rb then
					
					for i=1,pow do
						poke(a,light[peek(a)])
					end
				elseif nx*nx+yy*yy<r*r then
					for i=1,pow do
						poke(a,lightb[peek(a)])
					end
				end
			end
		end
		end
		
		--circfill(s.x,s.y,r,7)
		
		
		
		local tbl
		if ti<0.35 then
			tbl=LLIT[3]
		elseif ti<0.45 then
			tbl=LLIT[2]
		elseif ti<0.5 then
			tbl=LIT
		elseif ti<0.55 or ti>=0.95 then
			tbl=NORM
		elseif ti<0.6 or ti>=0.8 then
			tbl=DRK
		else
			tbl=DDRK[2]
		end
		for i=1,15 do
			pal(i,PLT[tbl[i]],1)
		end
	end
	
	function boom_fx(x,y)
		add_shake(12)
		SLOW=true
	
		local k=48
		for i=1,k do
			smoke(x,y,i/k+rnd(1/k),30+rnd(180),2+rnd(3))
		end
	
		add_part{
			x=x,
			y=y,
			stt=t,
			upd=upd_boom,
			drw=drw_boom,
			dep = 9
		}
		--add_part
		
		_draw()
		
		foreach(split",,,,",flip)
	end
	

end


do -- camera

	--local camx,camy,camvx,camvy,shkx,shky,transx
	
	function init_camera()
		camx,camy,camvx,camvy,shkx,shky,transx,transy=pip"0,0,0,0,0,0,-40,32"
	end
	
	function update_camera()
		if GAMEOVER or TITLE then
			transx=lerp_to(transx,-40,0.1,1)
		else
			transx=lerp_to(transx,0,0.1,1)
		end
		transy=lerp_to(transy,0,0.1,1)
		--transy=max(transy-1,0)
	
		if abs(shkx)+abs(shky)<0.7 then
			shkx,shky=0,0
		else
			shkx=-(0.4+rnd(0.2))*shkx
			shky=-(0.4+rnd(0.2))*shky
		end
		
		camx,camy = camx+camvx,camy+camvy
		
		if abs(camx)+abs(camy)>0.5 then
			local a = atan2(camx,camy)
			local d = sqrt(camx*camx+camy*camy)
			local vd = sqrt(camvx*camvx+camvy*camvy)
			
			camvx,camvy = camvx-cos(a)*(0.25+max(d-2,0)*0.1),camvy-sin(a)*(0.25+max(d-2,0)*0.1)
			
			camvx,camvy = lerp_to(camvx, pip"0, 0.4, 0.1"),lerp_to(camvy, pip"0, 0.4, 0.1")
			
			camx,camy = lerp_to(camx, pip"0, 0.2, 0.1"),lerp_to(camy, pip"0, 0.2, 0.1")
		else
			camx,camy = 0,0
		end
	end
	
	function get_camera()
		return round(camx+shkx+transx),round(camy+shky+transy)
	end
	
	function push_camera(a,pow)
		camvx+=pow*cos(a)
		camvy+=pow*sin(a)
		camx+=pow*cos(a)
		camy+=pow*sin(a)
	end
	
	function add_shake(p)
		local a = rnd(1)
		shkx,shky = shkx+p*cos(a),shky+p*sin(a)
	end
	
end


do -- utility

	function bspr(dy,scl,dx,sx,sy,w,h)
		sspr(sx,sy,w,h,dx-w*scl*.5,dy-h*scl*.5,w*scl,h*scl)
	end

	function pip(str) -- token optimization yay :')
		return unpack(split(str))
	end
	
	function ptbl(keys,vals)
		for i,k in pairs(keys) do
			vals[k]=vals[i]
		end
		return vals
	end

	function fmget(mx,my,n)
		if n then
			return fget(mget(mx,my),n)
		else
			return fget(mget(mx,my))
		end
	end

	function fbget(bx,by,n)
		return fmget(bx,by+12,n)
	end

	function bget(bx,by)
		return mget(bx,by+12)
	end
	function bset(bx,by,v)
		return mset(bx,by+12,v)
	end

	function rem_tile(x,y)
		local g=gget(x,y)
		if g~=0 then
			GPN[g] = GPN[g]-1
			if GPN[g] <= 0 then
				GPN[g] = nil
			end
			gset(x,y,0)
		end
		
		bset(x,y,0)
		BURNIN[y*9+x]=nil
	end

	function get_gn()
		local i=1
		while GPN[i] do i+=1 end
		return i
	end

	function gget(x,y)
		return mget(x+16,y+12)
	end

	function gset(x,y,v)
		mset(x+16,y+12,v)
	end

	function round(n)
		return flr(n+0.5)
	end

	function irnd(n) return flr(rnd(n)) end

	function got(n) -- returns random number between -n and n
		return rnd(2*n)-n
	end

	function lerp(a,b,i)
		return (1-i)*a + i*b
	end

	function lerp_to(a,b,i,m)
		local r = (1-i)*a + i*b
		if abs(b-r)<m then
			return b
		else
			return r
		end
	end

	function copy_table(tbl)
		local n={}
		for k,v in pairs(tbl) do
			n[k]=v
		end
		return n
	end


	--function log(msg)
	--	add(logs,msg)
	--end
	--
	--function draw_logs()
	--	if logs[1] then
	--		for i,l in ipairs(logs) do
	--			local x=1
	--			local y=i*6
	--			color(0)
	--			print(l, x-1, y)
	--			print(l, x+1, y)
	--			print(l, x, y-1)
	--			print(l, x, y+1)
	--			print(l, x, y, 7)
	--		end
	--	end
	--end

end

do -- data init

	function init_colors()
		LIT,DRK,CVAL,NORM,DDRK,LLIT={},{},{},{},{},{}
		for i=0,15 do
			CVAL[sget(i,7)],DRK[i],LIT[i],NORM[i] = i,sget(i,2),sget(i,4),i
		end
		
		--DDDRK, LLLIT = {},{},{},{}
		DDRK[0], LLIT[0] = NORM, NORM
		--DDRK[1], LLIT[1] = DRK, LIT
		for i=1,8 do
			DDRK[i],LLIT[i] = {},{}
			for c=0,15 do
				DDRK[i][c] = DRK[DDRK[i-1][c]]
				LLIT[i][c] = LIT[LLIT[i-1][c]]
			end
		end
		
		--for i=0,16 do
		--	DDDRK[i],LLLIT[i] = {},{}
		--	for c=0,15 do
		--		DDDRK[i][c] = DDRK[flr(i*0.5)][c] + DDRK[flr(i*0.5+0.5)][c]*16
		--		LLLIT[i][c] = LLIT[flr(i*0.5)][c] + LLIT[flr(i*0.5+0.5)][c]*16
		--	end
		--end
	end

	function init_pieces()
		PIECES,TILES = {},{}
		
		local i=0
		while i<32 do
			local xa,xb,ya,yb,tiles,tl,sx,sy,ca,cb=4,0,4,0,{}
			
			for yy=0,3 do
				for xx=0,3 do
					local til = mget(i*4+xx, yy)
					if til~=0 then
						xa,ya,xb,yb,tl,tiles[til] = min(xa,xx),min(ya,yy),max(xb,xx),max(yb,yy),til,true
					end
				end
			end
			
			if not tl then
				goto nxt_piece
			end
			
			sx,sy=(tl%16)*8,(tl\16)*8
			
			for yy=0,7 do
				for xx=0,7 do
					local c = sget(sx+xx,sy+yy)
					if c~=0 and c~=ca then
						if not ca then
							ca=c
						else
							cb=c
							break
						end
					end
				end
				if cb then break end
			end
			
			if CVAL[ca]<CVAL[cb] then ca,cb=cb,ca end
			
			if i==2 or i==4 or i==5 then
				xa,ya=0,0
				xb,yb=2,2
			end
			
			PIECES[i]=ptbl(split"xa,ya,xb,yb,ca,cb",{
				xa, ya,
				xb, yb,
				ca, cb
			})
			
			for tl,_ in pairs(tiles) do
				--local ff={[1]=4,[2]=8,[4]=2,[8]=1}
				local ff=split"4,8,0,2,0,0,0,1"
				for i=1,3 do
					local pf=fget(tl+i-1)
					local nf=0
					for af,bf in pairs(ff) do
						if pf&af>0 then
							nf|=bf
						end
					end
					fset(tl+i,nf)
				end
				
				for i=0,3 do
					local stubs,f,sx,sy,dd={},fget(tl+i),((tl%16)+i)*8,(tl\16)*8
					
					if f&1 then
						stubs[0]=0
					end
					if f&2 then
						stubs[1]=0
					end
					if f&4 then
						if sget(sx+1,sy+2)==0 then
							dd=1
						elseif sget(sx+6,sy+2)==0 then
							dd=-1
						else
							dd=0
						end
						stubs[2]=dd
					end
					if f&8 then
						if sget(sx+1,sy+7)==0 then
							dd=1
						elseif sget(sx+6,sy+7)==0 then
							dd=-1
						else
							dd=0
						end
						stubs[3]=dd
					end
				
					TILES[tl+i] = ptbl(split"ca,cb,cc,stubs",{
						ca,
						cb,
						LIT[ca],
						stubs
					})
				end
			
				
			end
		
			::nxt_piece::
			i+=1
		end
		
		--cls()
		--spr(0,0,0,16,16)
		--ok()
	end

	function init_circles()
		CIRCLES,LIGHT0,LIGHT1,LIGHT2,DARK={},{},{},{},{}
		for i=1,32 do
			cls()
			circfill(i,i,i,1)
			local crcl={}
			for y=0,i do
				local done
				for x=0,i do
					if pget(x,y)==1 then
						crcl[i-y]=i-x
						break
					end
				end
			end
			CIRCLES[i]=crcl
		end
		
		for i=0,255 do
			LIGHT0[i],LIGHT1[i],LIGHT2[i]=(i&0xf0)+LIT[i%16],LIT[i\16]*16+(i&0x0f),LIT[i\16]*16+LIT[i%16]
			--DARK[i]=DRK[i\16]*16+DRK[i%16]
		end
		
		for i=0x8000, 0x7fff do
			local n=0
			for b=0,12,4 do
				n|=DRK[i>>b&0xf]<<b
			end
			DARK[i]=n
		end
	end

end



