pico-8 cartridge // http://www.pico-8.com
version 43
__lua__
--picomap v0.43 (customized)
--by jadelombax

function _init()
 --user settings
 obcounts={64,10,53} --# of bg,fg,& entity objects (max.of 232 total)
 obtype=1 --default obj.category
 grid=1 -- 1:0n,-1:off
 screen_ht=14 --heighet of 1 screen in tiles
 bord_obj_ptrn_size=1 --size of repeating pattern in bordered objects
 import_cart='mme_smb.p8' --name of cart to import sprites, flags, & map memory from
 export_cart='smbp8.p8' --name of cart data will export to
 spritesheet_h=128 --height in pixels to encode in string
 transparency_col=12 --spritesheet transparency color
 --
 data_addr=8192
 --
 update_strings()
 ref_tbl=""
 new_lvs=""
 vartype,maptype,at_interact,alt_mode=0,0,0,0
 obj_bookmarks=split"0,0,0,0,0,0" --last objects used in each category
 make_cam_bookmarks()
 camx,camy,cx,cy,celx,cely=0,8,0,8,0,0
 lvlnum=1
 add(obcounts,0)
 add(obcounts,1)
 add(obcounts,1)
 poke(0x5f5d,1) --btnp repeat speed
 poke(24365,1) --enable mouse
 --ui palette
 poke(24415,16)
 poke(24432,255) --top tile row
 poke(24447,255) --bottom tile row
 if transparency_col!=0 then
  palt(0,_)
  palt(transparency_col,1)
 end
 cartdata("picomap_alpha")
 array={}
 def_obj,def_obj_old,prev=-1,-1,-1
 mbtn_old,boxw,boxh=0,0,0
 mnu,obsel,obinfo=-1,-1,-1
 sx1,sy1,var=0,0,0
 keybuffer=""
 lvs_buffer,lvlnum_buffer,ods_buffer=levels[lvlnum],lvlnum,ods --undo buffers
 nlh=split"0,0,0,0,0" --new level header
 mset(108,0,1) --mask object
 change_props=_
 nlm=-1
 tic,delpopup,nd=0,true
 x1,y1=0,0
 if(newday()) nd=1
 timer,popy=0,128
 level_setup()
 make_autotile_list()
 cache_obj_data()
 bgtile=0
 editing=_
end

function _update()
 cx,cy=camx\8,camy\8
 cls(bgc)
 objrange()
 buttoncontrols()
 mousecontrols()
 editstrings()
 
 recol()
 
 drawgrid(1)
 build_lvl_map()
 objpreview()
 autotile()
 draw_lvl_map()
 drawgrid(2)
 edit_object()
 delete_object()
 select_obj()
 center_obj()
 draw_def_obj()
 drawselbox()
 resetpal()
 pal(split"128,133,3,4,5,6,7,8,9,10,11,12,134,14,15",2)

 drawui()
 infodisplay()
 iconcontrols()
 thumbnail(116,0,obnum)
 new_lvl_menu()
 menu()
 popups()
 drawmouse()
 def_obj_old=def_obj
end

function recol()
 local colstr=tostr(split"142?8<,209<<0?6,148<,162536;7?7,142?3=8<;7,14388<;9,14388<;9,160597;7?7,00,4882,1302325>82;8?;"[lvl_type])
 for i=1,#colstr,2 do
  pal(ord(colstr,i),ord(colstr,i+1))
 end
 --pal(10,cycle("9,10,4,10,9",10))
end

function resetpal()
 pal()
 palt(0)
 palt(12,1)
 local pals=lvl_type==2
 and "131,140,139,4,5,6,7,8,9,137,11,12,134,1"
 or "3,140,139,4,5,6,7,8,9,137,138,12,134"
 pal(split(pals),1)
end

function draw_lvl_map()
 if(def_obj<0)map(111,0,0,8)
end

function make_cam_bookmarks()
 cam_bookmarks={{0,8}}
 for i=2,#levels do
  add(cam_bookmarks,{0,8})
 end
end

function level_setup()
 lvs=levels[lvlnum]
 lvl_type=val(lvs,2) --level type
 bgc=val(lvs,3) --background color
 lvl_width=(val(lvs,4,2)+1)*16 --level width in tiles
 lvl_height=(val(lvs,6,2)+1)*screen_ht --level height in tiles
 bg_tile=val(lvs,8,2)
 draw_mask_sprite(bgc==6 and 7 or 6)
end

function update_strings()
 --v0.41 & earlier
 if sub(ods,1,7)!="6c00070" then
  ods="6c00070"..sub(ods,1,232*7)
 end
 for l=1,#levels do
  lvs=levels[l]
  if ord(lvs,1)<103 then
   lvs="g"..sub(lvs,1,6).."00"..sub(lvs,7)
		 local a,b,c={},{},"" --arrays for x values & their order
		 local n=#lvs\8-1 --# of objs in level string
		 for i=1,n do
		  j=i*8
		  --change mask objs to obj 0
		  if val(lvs,j+6,2)==237 then
		   lvs=sub(lvs,1,j+5).."00"..sub(lvs,j+8)
		  end
		  a[i]=val(lvs,j+2,3)\16
		  b[i]=i
		 end
		 --sort x values by increasing screen number
		 for i=1,n do j=n
		  while j>1 do
		   local k=j-1
		   if a[k]>a[j] then
		    a[j],a[k]=a[k],a[j]
		    b[j],b[k]=b[k],b[j]
		   end j-=1
		  end
		 end
		 --create string of sorted objects
		 for i=1,n do
		  local sl=b[i]*8+2 --sorted location
		  c..=sub(lvs,sl,sl+7)
		 end
		 levels[l]=sub(lvs,1,9)..c
		end
	end
end

function cache_obj_data()
 holdframe()
 obj_data={}
 lvs=levels[lvlnum]
 --level header
 lvl_width=(val(lvs,4,2)+1)*16
 lvl_height=(val(lvs,6,2)+1)*screen_ht
 --level string
 local lsl=10
 while lsl<#lvs do
  process_object('cache',lsl)
  lsl+=8
 end
end

function obj_visible(n)
 local tbl=obj_data[n]
 if cx>=tbl.ax1 then
  if cx<=tbl.ax2 then
   if cy>=tbl.ay1 then
    if cy<=tbl.ay2 then
     obs+=1
     return true
    end
   end
  end
 end
end

function make_autotile_list()
 at_list={}
 atl_length=1
 for i=1,#ods,7 do
  if val(ods,i+5)==4 then
   local k=val(ods,i,2)
   local sx,sy=k%128,k\128*16+val(ods,i+2)
   local dw,dh=val(ods,i+3)+1,val(ods,i+4)+1
   local tile=mget(sx,sy)
   if tile>1 then
    at_list[tile]=sx+sy*128+(dw+dh*16)/1024
    atl_length=tile
   end
  end
 end
end

function process_object(check,lsp,tbl)
 if check then
  local xpos,ypos,on,_xv,_yv=_
  --level string
  if lsp then
   xpos,ypos,on,_xv,_yv=val(lvs,lsp,3),val(lvs,lsp+3),val(lvs,lsp+4,2),val(lvs,lsp+6),val(lvs,lsp+7)
  --object preview
  else
   xpos,ypos,on,_xv,_yv=unpack(tbl)
  end
  
  local osp,xv,yv,sb,eb,psx,psy=on*7+1,0,0,1,0,16,16
  --obj type
  local typ=val(ods,osp+5)
  --mapping & variance type
  local mtyp,vtyp=typ\4,typ%4
  --autotile interaction
  local ati=(val(ods,osp+6)&1)/2
  --alt mode
  local alt=val(ods,osp+6)&2
  --x&y starting map cel
  local scx,scy=val(ods,osp,2)%128,val(ods,osp,2)\128*16+val(ods,osp+2)
  --default width & height
  local dw,dh=val(ods,osp+3)+1,val(ods,osp+4)+1
  --type properties
  if(vtyp==1) xv=_xv
  if(vtyp==2) yv=_yv
  if(vtyp==3) xv,yv=_xv,_yv
  --repeated pattern
  if(mtyp>=1) sb,psx,psy=0,dw,dh
  --pattern w/border
  if mtyp==2 then
   eb=1
   if alt>0 then
    psx,psy,dw,dh=dw,dh,1,1
    else
    psx,psy=bord_obj_ptrn_size,bord_obj_ptrn_size
   end
  end
  --multi-screen pattern
  if(mtyp==3) xv,yv=max(xv*16-dw),max(yv*screen_ht-dh)
  --for autotile objects
  if(typ==4)  xv,yv,psx,psy,dw,dh=_xv,_yv,1,1,1,1
  --array x&y position
  local ax=xpos%lvl_width
  local ay=ypos+1+xpos\lvl_width*screen_ht
  --screenspace x&y pos.
  local ssx,ssy=ax-cx,ay-cy
  --total obj w&h
  local tw,th=dw+xv-1,dh+yv-1
  --if obj preview
  local preview=tbl and 1 or false
  
  if check=='cache' then
   add(obj_data,{ax1=ax-16,ax2=ax+tw+1,ay1=ay-14,ay2=ay+th+1})
  else
   map_object(ssx,ssy,dw,dh,tw,th,scx,scy,psx,psy,sb,eb,ati,preview)
  end
 end
end

function map_object(ssx,ssy,dw,dh,tw,th,scx,scy,psx,psy,sb,eb,ati,preview)
 for w=max(ssx,-1)-ssx,min(16,ssx+tw)-ssx do
  for h=max(ssy,-1)-ssy,min(16,ssy+th)-ssy do
   local xpp,ypp,mp=(w-dw)%psx,(h-dh)%psy
   local dx=w>=dw and sb*dw+xpp+eb*(w\tw*(psx-xpp)+dw) or w
   local dy=h>=dh and sb*dh+ypp+eb*(h\th*(psy-ypp)+dh) or h
   local tile=mget(scx+dx,scy+dy)
   if at_list[tile] and not atbit[tile] then
    atbit[tile]=.125>>atb
    atb+=1
   end
   local bit,bits=atbit[tile],tile!=1 and array[ssy+h+2][ssx+w+2]%.5 or 0
   if(bit) bits=bits|bit
   if(tile>0) array[ssy+h+2][ssx+w+2]=tile+ati+bits
  end
 end
 --get data on object currently
 --moused over
 if not preview and gx==ssx and gy==ssy then
  mod_tbl={lsp,ssx*8,ssy*8,(ssx+tw+1)*8,(ssy+th+2)*8}
 end
end

function build_lvl_map()
 obs=0
 atbit,atb={},0
 if(not editing) mod_tbl=false
 local minx= cx==0
 local maxx= cx==lvl_width-16
 local miny= cy==1
 local maxy= cy==lvl_height-13
 local v=0
 for row=1,18 do
  array[row]={}
  for col=1,18 do
   if minx and col==1
   or maxx and col==18
   or miny and row==1
   or maxy and row==16 then
    v=.24609375 else v=bg_tile
   end
   array[row][col]=v
  end
 end
 lsp=10
 lsn=1
 while lsp<#lvs do
  process_object(obj_visible(lsn),lsp)
  lsp+=8
  lsn+=1
 end
end

function autotile()
 --increment value,tile location
 local inc,tl=split"16,1,32,2,0,4,64,8,128",split"12,7,11,6,13,8,10,5,17,2,16,1,18,3,15,0,12,4,9,12,19,12,12,12,14,12,12,12,12,12,12,12"
 for y=1,14 do
  for x=1,16 do
   local tile=array[y+1][x+1]\1
   local v1,v2=at_list[tile],atbit[tile]
   if v1 then
    local n=256
    for i=0,8 do
     local id=array[y+i\3][x+i%3]
     if id\1!=tile and id&.5>0 or id&v2==0 then
      n+=inc[i+1]
     end
    end
    local ntl=tl[(n%16<1 and n\16 or n%16)+1]
    local btx,bty=v1&127,v1\128
    tile=mget(btx+ntl%5,bty+ntl\5)
   end
   mset(x+110,y-1,tile)
  end
 end
end

function val(str,pos,dgts)
 dgts=dgts or 1
 return("0x"..sub(str,pos,pos+dgts-1))+0
end

function obval(n,dgts)
 dgts=dgts or 1
 return val(ods,ospos+n,dgts)
end

function hex(v,len)
 len=len or 1
 local pos=6
 for i=0,8,4 do
  if (v>=16<<i) pos-=1
 end
 local s=sub(tostr(v,1),pos,6)
 if #s<len then
  s=sub('000'..s,-len)
 end
 return s
end

function insert_hex(str,val,pos,len)
 return sub(str,0,pos-1)..hex(val,len)..sub(str,pos+len)
end

function newday()
 local nd=_
 if stat(90)>=dget(0) and stat(91)>=dget(1) and stat(92)>dget(2) then
  nd=1
 end
 for i=0,2 do
  dset(i,stat(90+i))
 end
  return nd
end

function popups()
 if(time()==2 and nd) timer,msg=80,'space:toggle ob.definition mode'
 if(mod_tbl and delpopup and nd and prev<0) timer,msg,delpopup=80,'x:delete object'
 -----
 local py=128
 if(timer>0) py=121 timer-=1
 popy=mid(popy-1,py,popy+1)
 rectfill(0,popy,127,128,2)
 ?msg,2,popy+1,6
end
-->8
--editor functions

function buttoncontrols()
 local p=btnp()
 local lr,ud=p\2%2-p%2,p\8%2-p\4%2
 if def_obj<0 then
  camx+=lr*8
  camy+=ud*8
 else
  celx+=lr
  cely+=ud
 end
 
 if(key' ') def_obj*=-1
 if(obnum<1) def_obj,obsel=-1,-1
 if(key'z') undo()

 if(def_obj<0) then
  if(key'g') grid*=-1
  if(key's') nlm*=-1 mnu=-1
  if(key'd') delete_lvl()
  if(key'h') camx,camy=0,0
  if(key'o') obinfo*=-1
  if(key'i') import_assets()
  if(key'e') levels2mem() export_data()
 else
  if(key'm') maptype+=1 maptype%=5 change_props=1
  if(key'v') vartype+=1 vartype%=4 change_props=1
  if(key'l') at_interact+=1 at_interact%=2 change_props=1
 end
end

function key(k)
 if(stat(30)) keyval=stat(31)
 if(keyval==k) keyval=_ return 1
end

function mousecontrols()
 mx,my,mbtn=stat(32),stat(33),stat(34)
 gx,gy=mx\8,my\8-1 --scrn.grid pos.
 mtx,mty=gx+cx,gy+cy-1 --map tile loc.
 pntr=1
 click,coords,sc,ec,grab=0,{}
 --start click
 if mbtn>mbtn_old then
  sc=1 x1,y1=gx,gy
  if mbtn==2 then
   if def_obj<0 then
    scxp,scyp=camx,camy
   else
    sccx,sccy=celx,cely
   end prev=-1
  end
 end
 --end click
 if mbtn<mbtn_old then
  ec=1 click=mbtn_old
  coords={x1,y1,gx,gy}
 end
 --drag view
 if mbtn==2 then
  if def_obj<0 then
   camx,camy=scxp+(x1-gx)*8,scyp+(y1-gy)*8
  else
   celx,cely=sccx+(x1-gx),sccy+(y1-gy)
  end grab,pntr=1,4
 end
 camx=mid(0,camx,(lvl_width-16)*8)
 camy=mid(8,camy,(lvl_height-13)*8)
 celx=mid(0,celx,92)
 cely=mid(0,cely,18)
 mbtn_old=mbtn
end

--obj.property names & icons
maptype_name=split"direct mapping,repeated ptrn,ptrn w/border,multi-scrn ptrn,autotile"
maptype_icon=split"dととととと,dm`m`m`m`m`m`m`m`m`m`m`m`m,dm`m`mmpm`m`m`mm…と,d♪p♪p♪`m…mp♪,dとm█mとm█mm█m"
vartype_name=split"fixed size,variable width,variable height,variable w&h"
vartype_icon=split"d}`}m█mきm█m}`},dき`m`m`}`}`m`m`き,dpmp`♪`き`♪`pmp,d}█m…pmp…m█}"
at_interact_name=split"at interact off,at interact on"
at_interact_icon=split"c`✽`e`e…`✽pe`,c`♪`m`m…`♪pm`"
alt_mode_name=split"set border size,set ptrn size"
alt_mode_icon=split"dとm…m`e`empe`m`e`e,dしe…e`m`mepm`e`m`m"

function objrange()
 rangetbl={0,obcounts[1],obcounts[1]+obcounts[2],obcounts[1]+obcounts[2]+obcounts[3],232}
 if not editing then
  obj_bookmarks[obtype]-=stat(36)
 end
 if obtype<5 then
  obj_bookmarks[obtype]=mid(rangetbl[obtype]+1,obj_bookmarks[obtype],rangetbl[obtype+1])
  obnum=obj_bookmarks[obtype]
 else obnum=0
 end
end

function editstrings()
 ospos=obnum*7+1
 --change object properties
 if change_props then
  ods_buffer=ods
  --block off fixed variance
  if(maptype>0) vartype=max(1,vartype)
 --adjust settings for autotile
 ----
  if maptype==4 then
   typevalue=4
  else typevalue=maptype*4+vartype
  end
  ods=sub(ods,1,ospos+4)..hex(typevalue)..hex(at_interact+alt_mode*2)..sub(ods,ospos+7)
  output_strings()
 end
 if obval(5)==4 then
  maptype=4
 ----
 else
  maptype=obval(5)\4
  vartype=obval(5)%4
 end
 at_interact=obval(6)&1
 alt_mode=(obval(6)&2)/2
 
 if change_props then
  make_autotile_list()
  change_props=_
 end
 
 if mnu<0 and nlm<0 then
  if click==1 and gy>=0 and gy<=13 then
   boxw,boxh=coords[3]-coords[1],coords[4]-coords[2]
   if boxw>=0 and boxh>=0 then
	   
	   --write obj string (define object)
	   --obj def format:xxywhss
	   if def_obj>0 then
	    ods_buffer=ods
	    local obw,obh=0,0
	    obw,obh=boxw,boxh
	    obj=hex(coords[1]+celx+(coords[2]+cely)\16*128,2)..hex((coords[2]+cely)%16)..hex(obw)..hex(obh)..sub(ods,ospos+5,ospos+6)
	    
	    ods=sub(ods,0,ospos-1)..obj..sub(ods,ospos+7)
	    output_strings()
	    
	   --write lvl string (place object)
	   --lvl obj format:xxxynnvv
	   elseif def_obj<0 and obsel<0 and prev>0 then
	    if sub(ods,ospos,ospos+6)!="0000000" then
	     lvs_buffer,levdel=levels[lvlnum]
	     local on=obnum
	     xvar,yvar=mid(0,boxw,15),mid(0,boxh,15)
	     levels[lvlnum]..=hex(coords[1]+cx+(coords[2]+cy-1)\screen_ht*lvl_width,3)..hex((coords[2]+cy-1)%screen_ht)..hex(on,2)..hex(xvar)..hex(yvar)
	     lvs=levels[lvlnum]
	     --
	     sort_objects()
	     --
	     cache_obj_data()
	     output_strings()
	     --process_object('cache',#lvs-7)
     end
    end
   end
  end
 end
 if(click==1 and not mod_tbl and gy>=0 and gy<=14) prev=1
 --output_strings()
end

function sort_objects()
 local len=#lvs
 if len>16 then
	 local pos1=len-7
	 local pos2=pos1
	 local oxp=val(lvs,pos1,3)\16
	 for i=len-15,9,-8 do
	  local oxp2=val(lvs,i,3)\16
	  if(oxp2>oxp) pos2=i
	 end
	 if pos2<pos1 then
	  levels[lvlnum]=sub(lvs,1,pos2-1)..sub(lvs,len-7,len)..sub(lvs,pos2,len-8)
	 end
	end
end

function radio_btn(n,val,x,y)
 for i=0,n-1 do
  ?'\^y2|',x+i*2,y,val==i and 6 or 0
 end
end

function draw_mask_sprite(xcol)
 poke(24405)
 rectfill(8,0,15,7,transparency_col)
 ?'>\-e<',10,2,xcol
 poke(24405,1)
end

function iconcontrols()
 xp0,xp1,xp2,xp3,mcx,vcx,acx,ciw=4,85,93,33,107,115,122,5
 if(def_obj>0) xp0,xp3,ciw=-16,-32,16
 if(icon('menu',xp0,2,7,5,"fイらイらイ")==2) mnu*=-1 nlm=-1
 if(icon('toggle grid (g)',xp0+9,2,7,5,"fm`m`m`mらm`m`m`mらm`m`m`m")==2) grid*=-1
 if(icon('undo (z)',xp0+19,1,7,6,"fpm…`}…や``}█mpm█mきm`")==2) undo()

 if(icon('background objects',xp1,1,7,6,"f`✽█e█epep✽`e`e█ee`e█eわ",1)==2 and def_obj<0) obtype=1
 if(icon('foreground objects',xp1+10,1,7,6,"fわeきeeきeeきeeきeわ",2)==2 and def_obj<0) obtype=2
 if(icon('entity objects',xp1+20,1,7,6,"fp✽p`e█e`e`e`e`ee`e`e`eeきe`し`",3)==2 and def_obj<0) obtype=3
 if(icon('mask object',xp3,2,5,5,"de█e`e`e`pep`e`e`e█e",5)==2 and def_obj<0) obtype=5
 if(icon('select object',116,1,8,6)==2 and def_obj<0) obsel*=-1
 
 if def_obj>0 then
  xp2,mcx,vcx,acx=67,81,100,117
  rect(79,120,98,128,0)
  line(115,120,115,127)
  radio_btn(5,maptype,87,122)
  radio_btn(4,vt-1,106,122)
  radio_btn(2,at_interact,123,122)
  
  icon('map data coords',2,121,24,7)
 else
  icon('screen pos. in level',2,121,22,7)
  icon('tile pos. in screen',26,121,24,7)
  
  if obinfo>0 then
   icon('objs in screen range',49,1,7,6)
   icon('total objs in level',61,1,11,6)
  end
 end

 --object property icons
 icon('object number',xp2,122,11,5)
 vt=maptype==4 and 4 or vartype+1
 if(icon(maptype_name[maptype+1],mcx,122,ciw,6,maptype_icon[maptype+1])==2 and def_obj>0) maptype=(maptype+1)%5 change_props=1
 if(icon(vartype_name[vt],vcx,122,ciw,6,vartype_icon[vt])==2 and def_obj>0 and maptype<4) vartype=(vartype+1)%4 change_props=1
 if(icon(at_interact_name[at_interact+1],acx,122,ciw,6,at_interact_icon[at_interact+1])==2 and def_obj>0) at_interact=(at_interact+1)%2 change_props=1
end

function icon(name,x,y,w,h,gfx,ot)
 if(ot and obtype==ot) pal(5,split"11,9,8,0,6"[ot])
 if(gfx) rle(gfx,x,y)
 pal(5,5)
 local state=0
 if(mx>=x and mx<x+w and my>=y and my<=y+h) then
  ?name,1,122,13
  if y<120 then
   pntr=2
   if(mbtn==1)pntr,state=3,1
  end
  if(click==1) state=2
 end
 return state
end

function undo()
 if def_obj<0 then
  if levdel then
   add(levels,lvs_buffer,lvlnum_buffer)
   lvlnum=lvlnum_buffer
   level_setup()
   add(cam_bookmarks,cbm_buffer,lvlnum)
   camx,camy=unpack(cbm_buffer)
   levdel=_
  else
   levels[lvlnum]=lvs_buffer
  end
  cache_obj_data()
 else
  ods=ods_buffer
  make_autotile_list()
 end
 output_strings()
end

function rle(s,x0,y)
 local x,w=x0,ord(s,1)-96
 for i=2,#s do
  local v=ord(s,i)-96
  local l=v\16
  if(v%16>0) line(x,y,x+l,y,v)
  x+=l+1 if(x>x0+w) x=x0 y+=1
 end
end

function thumbnail(x,y,n)
 ospos=n*7+1
 local dim=min(obval(3),obval(4))+1
 startcelx,startcely=obval(0,2)%128,obval(0,2)\128*16+obval(2)
 if dim==0 then
  map(x,y,startcelx,startcely,1,1)
 else
  for i=0,7 do
   tline(x,y+i,x+7,y+i,startcelx,startcely+i*dim/8,dim/8,0)
  end
 end
end

function objpreview()
 local mdx,mdy,xv,yv=0,0,0,0 --mouse displacement
 if prev>0 and def_obj<0 and mnu<0 and nlm<0 and grab==_ then
  if mbtn&1>0 then
   mdx,mdy=gx-x1,gy-y1
   xv,yv=mid(0,mdx,15),mid(0,mdy,15)
  end
  process_object(1,_,{mtx-mdx,mty-mdy,obnum,xv,yv})
 end
end

function delete_object()
 if mod_tbl and btnp(❎) then 
  --string pos.of obj.
  local sp=mod_tbl[1]
  --data table pos.of obj.
  local tp=(sp+1)\8
  lvs_buffer,levdel=levels[lvlnum]
  levels[lvlnum]=sub(levels[lvlnum],0,sp-1)..sub(levels[lvlnum],sp+8)
  output_strings()
  lvs=levels[lvlnum]
  deli(obj_data,tp)
 end
end

function edit_object()
 if mod_tbl and prev<0 then
  local sp,xa,ya,xb,yb=unpack(mod_tbl)
  --draw delete tab
  ?'\+ho⁶x1█\+bi█ᶜ7⁶x3\+cfx',xa,ya,0
  --draw object outline
  fillp(-13260.5)
  rect(xa-1,ya+7,xb,yb,bgc==7 and 6 or 7)
  fillp()
 end
end

function drawmouse()
 local pntrgfx=split("g█a…paga█pawappa♥a`pa❎apawq`█qga`,h█aきpaga…pagq`a`pagagaga`qせaagaせa`aほapq♥a`█a♥a`…▒p,hナナ█a`a`a`pagagaga`qせaagaせa`aほapq♥a`█a♥a`…▒p,h█a`a█pagagq`pagagagapagagaga`qせaagaせa`aほapq♥a`█a♥a`…▒p")
 rle(pntrgfx[pntr],mx-3,my-1)
end

function drawselbox()
 if gy>=0 and gy<=13 then
  if prev>0 and obsel<0 and mnu<0 and nlm<0 or def_obj>0 then
   local dow,doh=val(ods,obnum*7+4),val(ods,obnum*7+5)
   local dsx,dsy=1,1
  if(def_obj<0) dsx+=dow dsy+=doh
   if mbtn<=1 then
    local xa,ya=gx,gy
    if(mbtn>0) xa,ya=x1,y1
    rect(xa*8-1,ya*8+7,(gx+dsx)*8,(gy+dsy)*8+8,7)
   end
  end
 end
end

function drawgrid(mode)
 local gridcols="567567=67567567=67=776==2674779==377=67567=676=="
 local gcp=bgc*3+1
 if grid>0 then
  if mode==1 then
   for i=0,136,8 do
    local hp,vp=i-camx%16,i-camy%16
    line(hp,0,hp,127,ord(gridcols,gcp))
    line(0,vp,127,vp)
   end
  elseif mode==2 then
   for i=0,7 do
    local kx,ky=(i%2*128-camx)%256,(i\2*screen_ht*8+16-camy)%(screen_ht*16)
    if i<=3 then
     rect(kx-128,ky-screen_ht*8,kx,ky,ord(gridcols,gcp+1))
    else
     circfill(kx,ky,2,ord(gridcols,gcp+2))
    end
   end
  end
 end
end

function draw_def_obj()
 if def_obj>0 then
  rectfill(0,9,127,119,0)
  map(celx,cely,0,8,16,14)
  rect(0,8,127,8)
  --current obj defintion outline
  local outlinex=startcelx-celx
  local outliney=startcely-cely+1
  local olx,oly=outlinex*8-1,outliney*8-1
  --flashing outline color
  local olc=6+t()*2%2
  --extra 5*4 outline for at objs
  if obval(5)==4 and startcelx+startcely>0 then
   rect(olx,oly,olx+40,oly+32,olc)
  end
  --main outline
  rect(olx,oly,(outlinex+obval(3)+1)*8,(outliney+obval(4)+1)*8,olc)
 end
end

function center_obj()
 if def_obj>def_obj_old then
  celx=mid(0,startcelx-7+obval(3)\2,92)
  cely=mid(0,startcely-6+obval(4)\2,18)
 end
end

function drawui()
 rectfill(0,0,127,7,2)
 rectfill(0,121,127,127)
 rectfill(115,0,124,7,0)
end

function window(x1,y1,x2,y2)
 rect(x1,y1+1,x2,y2,0)
 rectfill(x1+1,y1,x2-1,y2-1,5)
 return (mx<x1 or mx>x2 or my>y2) and click>0
end

function select_obj()
 rect(-1,8,128,120,0)
 if obsel>0 and def_obj<0 and obnum>0 then
  if(window(50,8,126,ceil(obcounts[obtype]/8)*9+11-obcounts[obtype]\96)) obsel=-1
  for n=0,obcounts[obtype]-1 do
   local sx,sy,obn=53+n%8*9,10+n\8*9,rangetbl[obtype]+n+1
   rectfill(sx,sy,sx+7,sy+7,0)
   thumbnail(sx,sy,obn)
   if(obn==obnum) rect(sx-1,sy-1,sx+8,sy+8,7)
   if(icon("",sx,sy,8,8)==2) obj_bookmarks[obtype]=rangetbl[obtype]+n+1
  end
 end
end

function menu()
 if(key'q') change_lvl(-1)
 if(key'w') change_lvl(1)
 if mnu>0 then
  if(window(0,8,24,73) or def_obj>0) mnu=-1
  ?sub('0'..lvlnum,-2)..'/'..sub('0'..#levels,-2),3,33,6
  pal(1,0)
  if(icon('new map string (s)',10,12,7,5,"f`➡️pa█apa█apa…a`a█▒▒pa`")==2) nlm=1 mnu=-1 
  if(icon('delete map string (d)',10,22,7,5,"f`➡️pa█apaぬa█a`aa…a`▒`a`a")==2 and #levels>1) delete_lvl()
  if(icon('previous map (q)',4,41,6,5,"epapa`q`qね`q`qpapa")==2) change_lvl(-1) 
  if(icon('next map (w)',15,41,6,5,"eapapq`q`ねq`q`apap")==2) change_lvl(1)
  if(icon('import assets (i)',8,52,9,6,"ha█くqpa█a▒`a█aqpa█aa█く…➡️`")==2) import_assets() 
  if(icon('export maps (e)',8,63,9,6,"hく`apa█a`q`a█a`▒a█a`q`く`ap➡️き")==2) then
   levels2mem()
   export_data()
  end
 pal(1,1)
 end
end

function change_lvl(inc)
 cam_bookmarks[lvlnum]={camx,camy}
 lvlnum=mid(1,lvlnum+inc,#levels)
 level_setup()
 camx,camy=unpack(cam_bookmarks[lvlnum])
 cache_obj_data()
end

function delete_lvl()
 lvs_buffer=levels[lvlnum]
 lvlnum_buffer=lvlnum
 cbm_buffer=cam_bookmarks[lvlnum]
 deli(levels,lvlnum)
 deli(cam_bookmarks,lvlnum)
 levdel=1
 lvlnum=min(lvlnum,#levels)
 level_setup()
 camx,camy=unpack(cam_bookmarks[lvlnum])
 cache_obj_data()
end

function new_lvl_menu()
 if nlm>0 then
  if(window(0,8,39,64) or def_obj>0) nlm=-1
  --bgcolor
  rectfill(3,11,36,22,0)
  for i=0,15 do
   local h,v=i%8*4+4,i\8*5+12
   rectfill(h,v,h+3,v+4,i)
   if(icon("",h,v,4,5)==2) nlh[2]=i
  end
   h,v=nlh[2]%8*4+4,nlh[2]\8*5+12
   rect(h-1,v-1,h+4,v+5,7)
   rect(h,v,h+3,v+4,0)
  icon("background color",3,11,36,12)
  pal(1,0)

  adjust("level type",1,15,3,26,"f…ap…apa`a`a`aa`a`a`aa`a`a`a…ap…ap")
  adjust("map width (screens)",3,255,3,36,"faきaapapaapq`aりapq`aapapaaきa")
  adjust("map height (screens)",4,255,3,46,"fり█a█p▒p`く`█a██a█り")
  
  if(icon('reset',9,57,7,6,"da█a`a`a`pap`a`a`a█a")==2) nlh=split('0,0,0,0,0')
  if(icon('create new map',25,57,7,6,"fぬaきa`a█ap`a`a█pa…")==2) then
   add(levels,"g"..hex(nlh[1])..hex(nlh[2])..hex(nlh[3],2)..hex(nlh[4],2)..hex(nlh[5],2))
   lvlnum=#levels
   level_setup()
   camx,camy=0,8
   add(cam_bookmarks,{camx,camy})
   output_strings()
  end
  pal(1,1)
 end
end

function adjust(name,pnum,_max,x,y,gfx)
 ?'\^x5◀▶',x+26,y+1,0
 if(sc==1) tic=0
 local inc=10
 if(tic>30) inc=5
 if(tic>150) inc=1
 icon(name,x,y,36,7,gfx)
 if(icon("",x+25,y,5,7)==1 and tic%inc==0) nlh[pnum]=max(0,nlh[pnum]-1)
 if(icon("",x+30,y,5,7)==1 and tic%inc==0) nlh[pnum]=min(nlh[pnum]+1,_max)
 if(pnum==3) nlh[3]=min(nlh[3]+1,256\(nlh[4]+1))-1
 if(pnum==4) nlh[4]=min(nlh[4]+1,256\(nlh[3]+1))-1
 local value=nlh[pnum]
 if(pnum!=2 and pnum!=5) value+=1
 ?sub('00'..value,-3),x+12,y+1,6
 tic+=1
end

block_descriptions={
"? coin block"
,"? coin block (var.width)"
,"? power-up block"
,"plain 10-coin block"
,"plain power-up block"
,"plain star block"
,"plain 1-up block"
,"plain vine block"
,"invisible coin block"
,"invisible 1-up block"
}

function infodisplay()
 if my>7 and my<120 and mnu<0 and nlm<0 then
  if def_obj<0 then
   ?sub('0'..mtx\16+1,-2)..','..sub('0'..mty\screen_ht+1,-2),1,122,13
   ?sub('0'..mtx%16,-2)..','..sub('0'..mty%screen_ht,-2),27,122,13
   ?'(     )',23,122,5
  else
   ?sub('00'..celx+gx,-3)..','..sub('00'..cely+gy,-3),1,122,13
  end
  --level x-pos.(for pipes)
  --?mtx,48,1,13
 end
 if obnum>0 then
  ?sub('00'..obnum,-3),xp2,122,5
 end
 if obinfo>0 and def_obj<0 then
  ?sub('00'..obs,-2)..'/'..sub('00'..#lvs\8,-3),49,2,13
 end
 if obnum>=65 and obnum<=74 then
  ?"²0"..block_descriptions[obnum-64],1,114,6
 end
end

-->8
--import/export functions

function import_assets()
 reload(0,0,12544,import_cart)
 draw_mask_sprite(6)
 cstore(0,0,12544)
end

function output_strings()
 local lvls=""
 for i=1,#levels do
  if (i>1) lvls..="\n,"
  lvls..="\""..levels[i].."\""
 end
 printh('--object definition string\nods=\"'..ods..'\"'..'\n\n'.."--level strings\nlevels="..'{\n'..lvls..'\n}',"@clip")
end

function bytestring(t)
 local s=""
 for i=1,#t do
  local val,nxtval=t[i],t[i+1]
  if i<#t and nxtval>47 and nxtval<58 and val==0 then
   s..="\\000"
   elseif val==0 then s..="\\0"
   elseif val==10 then s..="\\n"
   elseif val==13 then s..="\\r"
   elseif val==34 then s..="\\\""
   elseif val==92 then s..="\\\\"
   else s..=chr(val)
  end
 end
 return s
end

function build_def_str()
 defs={screen_ht,bord_obj_ptrn_size,obcounts[1]+obcounts[2]}
 for i=1,#ods-6,7 do
  if sub(ods,i,i+6)=="0000000" then
   for i=1,4 do
    add(defs,95)
   end
  else
   local cx,cy=val(ods,i,2),val(ods,i+2)
   local scx,scy=cx%128,cy+cx\128*16
   local var,settings=val(ods,i+3,2),val(ods,i+5,2)
   --if autotile
   if settings\16==4 then
    var=0
   end
   add(defs,scx)
   add(defs,scy)
   add(defs,var)
   add(defs,settings)
  end
 end
 def_str=bytestring(defs)
end

function build_flag_str()
 --flg_str=_
 --if data_addr+lbytes+mbytes+sbytes<=12288 then
-- else
--  flg_tbl={}
--	 for i=0,255 do
--   add(flg_tbl,@(i+12288))
--  end
--  flg_str="⁶!3000"..bytestring(flg_tbl)
-- end
end

function build_at_str()
 atl=""
 for i=1,atl_length do
  if at_list[i] then
   local v=at_list[i]
   local v1,v2=v\1,v%1*1024
   entry="0x"..hex(v1,3)
   if v2>0 then
    entry..="."..hex(v2%16)..hex(v2\16)
   end
  else
   entry=""
  end
  atl..=entry..","
 end
end

function levels2mem(ln)
 tl=0
 loc_tbl="1"
 lbytes=0
 at_used=_
 --clear high memory
 memset(32768,0,12288)
 --clear viewer cart memory
 cstore(0,32768,12288,export_cart)
 for ln=1,#levels do
  local c=levels[ln]
  
  -->>smb-optimized encoding
  
  --2-byte header
  local new_lvs=sub(c,2,5)
  for i=10,#c-7,8 do
   --get object data (xxxynnvv)
   local xpos=val(c,i,3)
   local ypos=c[i+3]
   local on=val(c,i+4,2)
   local xv=c[i+6]
   local yv=c[i+7]
   --get obj defintion data
   local typ=val(ods,on*7+6)
   local vtype=typ%4
   --object screen numbers
   local last_sn=i>10 and val(c,i-8,3)\16 or 0
   local sn=xpos\16
   --screen number delta
   local dx=sn-last_sn
   --add object number
   local cache=false
   for i=1,8 do
    --most-common object cache
    local onb=split"21,45,83,9,24,25,28,15"[i]
    if on==onb then
     cache=i+7
    end
   end
   if cache then
    new_lvs..=hex(cache)
   else
    new_lvs..=hex(on,2)
   end
   --add x position
   new_lvs..=hex(xpos%16)
   --add smb screen delta
   if dx>0 then
    new_lvs..=hex(min(dx,3)+12)
   end
   
   --->>
   
   --add y position
   new_lvs..=ypos
   --add variance data
   if(vtype==1) new_lvs..=xv
   if(vtype==2) new_lvs..=yv
   if(vtype==3 or typ==4) new_lvs..=xv..yv
  end
  --make string whole # of bytes
  if(#new_lvs%2>0) new_lvs..="0"
  --transfer data to upper mem
  local bytes=#new_lvs\2
  for i=0,bytes-1 do
   poke(32768+lbytes+i,val(new_lvs,i*2+1,2))
  end
  lbytes+=bytes
  --update table location data
  tl+=bytes*2
  if #loc_tbl>0 then
   loc_tbl..=','
  end
  loc_tbl..=tl+1
 end
end

function export_data()
--transfer assets to memory
 --map data
 mbytes=px9_comp(0,0,109,14,32768+lbytes,mget)
 --spritesheet
 draw_mask_sprite(transparency_col)
 sbytes=px9_comp(0,0,128,spritesheet_h,32768+lbytes+mbytes,sget)
 --restore mask sprite
 draw_mask_sprite(bgc==6 and 7 or 6)
--transfer byte data
 cstore(data_addr,32768,lbytes+mbytes+sbytes,export_cart)
 cstore(16896,12288,256,export_cart)

 build_def_str()
 build_flag_str()
 build_at_str()

 local strings='def_str="'..def_str..'"'..'\n'..'loc_tbl=split"'..loc_tbl..'"'..'\nmap_adr,spr_adr,lvl_bytes='..(lbytes+32768)..','..(lbytes+mbytes+32768)..','..lbytes
 if at_used then
  strings..='\nat_list=split"'..atl..'"'
 end
 if flg_str then
  strings..='\nflg_str="'..flg_str..'"'
 end
 --output data strings
 printh(strings,'@clip')
 --display exported data size
 timer,msg=80,'exported '..((lbytes+mbytes+sbytes)/1024)..' kb to ext.cart'
end
function px9_comp(x0,y0,w,h,dest,vget)
	local dest0=dest
	local function vlist_val(l, val)
		local v,i=l[1],1
		while v!=val do
			i+=1
			v,l[i]=l[i],v
		end
		l[1]=val
		return i
	end
	local bit=1
	local byte=0
	local function putbit(bval)
		if (bval>0) byte+=bit
		poke(dest, byte) bit<<=1
		if (bit==256) then
			bit=1 byte=0
			dest += 1
		end
	end
	local function putval(val, bits)
		for i=0,bits-1 do
			putbit(val>>i&1)
		end
	end
	local function putnum(val)
		local bits = 0
		repeat
			bits += 1
			local mx=(1<<bits)-1
			local vv=min(val,mx)
			putval(vv,bits)
			val -= vv
		until vv<mx
	end
	local el={}
	local found={}
	local highest=0
	for y=y0,y0+h-1 do
		for x=x0,x0+w-1 do
			c=vget(x,y)
			if not found[c] then
				found[c]=true
				add(el,c)
				highest=max(highest,c)
			end
		end
	end
	-- header
	local bits=1
	while highest >= 1<<bits do
		bits+=1
	end
	putnum(w-1)
	putnum(h-1)
	putnum(bits-1)
	putnum(#el-1)
	for i=1,#el do
		putval(el[i],bits)
	end
	-- data
	local pr={} -- predictions
	local dat={}
	for y=y0,y0+h-1 do
		for x=x0,x0+w-1 do
			local v=vget(x,y)
			local a=y>y0 and vget(x,y-1) or 0
			-- create vlist if needed
			local l=pr[a] or {unpack(el)}
			pr[a]=l
			-- add to vlist
			add(dat,vlist_val(l,v))
			-- and to running list
			vlist_val(el, v)
		end
	end
	-- write
	-- store bit-0 as runtime len
	-- start of each run
	local nopredict
	local pos=1
	while pos <= #dat do
		-- count length
		local pos0=pos
		if nopredict then
			while dat[pos]!=1 and pos<=#dat do
				pos+=1
			end
		else
			while dat[pos]==1 and pos<=#dat do
				pos+=1
			end
		end
		local splen = pos-pos0
		putnum(splen-1)
		if nopredict then
			-- values will all be >= 2
			while pos0 < pos do
				putnum(dat[pos0]-2)
				pos0+=1
			end
		end
		nopredict=not nopredict
	end
	if(bit>0) dest+=1 -- flush
	return dest-dest0
end
-->8
--object definition string
ods="6c00070010019001200900e54120040620009052000e0320003001001a001d01a900501a900701a900d017311a0094330000617100740060074105015944000d865000b8955012825501aa0050157310017410601b600b01c100701c100d01c102d01c102501d242001b034001a20550192055008913000991300088150009815001cd00701eb01d01401600150160019530d013700601cb22003400150120045012014501fb1200074116021a21a024a41a029a61a0212320024232001e594001ad00701ad00d0337110033911003570060358007035900703302690367006036800701f001001f00150200010021001002200100230010024001002500100260010027001002800000280100028020002b001002b011002b0210000300a0159440017212a0282010029201502b001002e001002e001002e001000000000013012002302000330200000000028100002811000281200000000002f001003000020300102032002002f00100000000000000002a2010030b200030b200030b200030b200030b200030a009030c2000000000035a0000369013033b0130369013033b013033b013000000002b2110000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"

--level strings
levels={
"g1c0e0000000c08f00148094001ca0c0001574300016341000177410001074100016b4b0002690c0102e80c0202ab4b0003980c02034b4c0004592d1004d8092004064a0004e7430005692d200504097005b4092005e3410005e7440005134b0005334b000648091006d343000657460006a7410006d74100061b4c0006ba4e00076809000794092007074100072b4c0007cb4c0008640e20080409300818091008134210080b4c0008c80d0009440e2009992d1009b80d0009880f030a3a0c000a8809300aa741000b540e700b3953000b0b4c000c61510a0ca75200"
,"g200b000000010a0a00610bf0000c08c000a7430000b7423001d6440001db4b00010a4c00011b0f00013a0f0101590f0201780f0301980f0301f90f0201b90f0202760a72029415300287150002d7150002822d0002d22d0002a72d1002e5460002ca4f00021a0f0103440a1403a20a5603ba4e0003eb4b0003620a180364007303a7153004220a3104340a0204370a210447150004840a1404c20a3104c809300456450004964400040b4b0004934b0004c74c0005460a51054415500590470005092d20062b4d000678530106d7530207a90a1207892d1007c92d10071b4b000739530008540e2008a92d6008a12df008774c0008c16e0008c76e0008980f0309992d6009a12d60091809400967450009b16d0009b96d00094a56000a090a920aa20a690a6716000a8117050a8240800be20a390bb12d200b2853010b6853010ba85301"
,"g3c0e0000000c081000071100012b18320188187501a4184301b3152001e2560001805d00020b1822023718460283186a0251151002c24c0003251510032c183103bc184103c4183703c3153003b8430003786c00041c18410468182504c5185804a457000554151005d3151005044b0005576b0005c86b0005005d0006131510062a18330686187706e45600071c182107481835071b15200784151007a8183507255700081c083008e4300608c6300408a83002085a56000820400b08156b0009b613000981510a09d111000a561480"
,"g400a000000011ab0000c1bb000091b8000061d0000011cf000d8201001011c7001a9202001e4430001741a0001e97540017577000209202002381a2002521b20025577c0031575c003c575b004381c4004521c200435753004c8750005021a0005821a00054875f0058375c1050377b105c877c006111c6006872db006b3490006e3490006a7490006d7490007872d2007b11c40071349000707490008091fc008c71e0008e21c1008956b0008777a0009aa3900"
,"g1c0e000000061200000c08f000f809200001110001440e3001d409200107430001c7490001c3470001864b0001fa4f000228210002e7530202ab4c0003534240036742300357430003764e0003bb4c0004480900046409200453460004f7423004a75302044b4d00042a4e0005c900340514094005c409300533480005574220057b4d0006a900240677530206774b0007e90c0107e409200739530007a7530207394b00078b4b0007d3450008b9002408265303089a4e000989001409a90f02097a59000a4409400a1744000aa741000ac345000a2b4c000a9a59000aba59000b9809100ba349000be230080b0853010bca54000b9a4e000c81510a0cc75200"
,"gac0b0000000c26f000c92a0200eb1510000129f00128252001b41520016a63000196670002172a04024b152002a62a0102a8251002e8630003282a0303796300034667000407280004e1251204e9251204223c2b04523d2b047727000439152004c9640004f6640004d567000524252005322a0105992a020537630005e2630005aa67000523640105c8640005f5640006742a0306782510066a152006aa6300064965010673640006d56400071515200737251007882a03074965000713640107f6640008323c4b0818270008823d4b08c82800085a1500086b1520089a15000831250208432570083364010874640008c66400093a2a0109592a0209f23d5b09d23c3b09c4250709d4251009fc152009f91520093a64010967650009fa64000ac425400ac825400ad22a010a4425090a2425100ada67000a3264010a8665000bc1253a0b4425300b4825300b992b000bc52f000b3a67000b1765000b5365010ba46400"
,"g3c0f000000a40e10000c0810007c2d800007110000e83ef1008c187100d90f0201f83ee0013066000244153002f83ee002774e0003741500038515000394150003a5150003b4150003865800048415000493151004b4150004483e9004f7560005483e9005f756000614152006c415200663430006373e40070c187107a82c2007f83ee0077a560008541550088558000830660009571530092a3e7009f83e70097758000ab82c100af82c100ad515500b382c100b783e810c0c18c10cfc08400c180d000c142d000c70400b0d040e700e4613000ee614f00e11510a0e611100"
,"g400a000000011b10000c1bc000091b1000061d00010920f0012819100166192001b81910017143000176780102091c1002581a2002211a3002221b3002bc7781031875d00374757003d875b0037c77310458193004987510043c77500521190305091c3005492d7005c91c6005613f0c05913f1c055c6d0005546d0005826e00058a6e0005d11c50052575d005c97551066b15200667152006c91b2006d9201006d57300067a77d107311cc00719201007872d1007c72d100715730008091fc108c71e0008e21c1008040a500836730008956b0008877a0008011a4009aa3900"
,"g500e000000061200000c08f00001110001a80920016643000107410001364100019a590001c9590002dc2d200208530102675302025b4b0003d8090003985301035b4d0004940e2004d8207004d72c7004395300058821000568201005b4091005234a0005a3460005580f0305274d0005eb4c0006f4099006f809a006775302065a4e00075343000713410007ea540007266a00075a6a0008840e40080c2d3008ec2d1008170920081409100833480008c64b0008b74b00096409700968097009942d1009c743000973410009c3410009774100095a4e0009824e0009ab4d000af624000a6809500a7744000ab64e000aca59000a9959000a5a59000b840e700b2c2d200bd44e000c81510a0cc752000c024e00"
,"g500e0000000c08f000071100011a4e00018b4d00021a500002ba4f000378152003c44300031b0f0003c90f0204d3460004d7440004ba0f0104fa0f01042a4e00047b4d0004ea4e00050c2d1005c7590006fa560007bc2d1007e5090007ea0f01077b4d00080c2d10086a4e0008ca5000096a4f000a8515300a9853010a2a50000afa4e000b3b4d000bcb4d000c040e710d5752000d11510a"
,"g300a0000000c081000071100012918340156185701dc182101954b0001c36b0001f76b00024b186202b818350255150002a5152002ea189302f61853034815200372183b0381151003114300034456000378560003c56f00041c18f104161825045618250496182504d31828042515000465150004a5150004e21500049a5600051415000584150005a41500054a18330521707005c86b0005e46b00061818250684183906ba184306c618230693151006d5150006c91500066a6b00074c1821077918b407c7560007e75600072357000891704008356b0009a61300090c08200971510a09c111000a4614f0"
,"g400a000000011b10000c1bb000061d0000091b2001011aa001092d1001592d1001a92d1001f92d100105730001a57300013a7540018a752001da750002191c1002311ca002e9201002a7422002b7430003511c20035b1c2003f11c2003fb1c2003647500036a758104f11c2004fb1c20040475a0040a75e1051515200589201005a91b3005a11c5005877300050475e1050a7540060920200669202006c9202006f11b10061673000676730006d6730007472d1007f11c0008091fc108420a1208c71e0008e21c1008956b0008877a0009aa3900"
,"g1c0e000000061200000c08f0000111000197430001934100015853010191550002092d100298150002a7151002c8150004e92d300403410004234100040741000427410005a7423005c34a000695153006790f02077515300747530207115500087515300847530209592d10092742700958091009474300094342300ae92d200a3953000b492d100be92d100bd90f020b1155000d040e700dc744000d00400a0e11510a0e575200"
,"g200d000000010a0a00610be0000c08e000b92d1000f92d1101292d2001420af201690a4101e80af301bb15200168095001c7450002e80a1302420ab202b2440002b74d0003912d9003992d510323421003274210036742200377430003f6490003b76e0004c80950041409100403480004054900041649000427490004d744000488530104e4530504da4e0005990c01057809000517460005485301053b5f00058b5f000678220006842d0006992d1006d92d1006f9300106b75302064a4f0007192d5007012d6007b92d5007b12d4007740920077809300783450007326d0007396d0007c46e0007cb6e00083a0c0008a8530108e75302089a4e0009092d1009840e1009b92d4009a85f0009b12d4009c36d0009ca6d000a020af20a050a010a2715900ad40e200a2809900a1745000a8a4f000b792d100b990a520bb716000bd117050bf20af90b4453050b3b5f000cf20a090db12d200de20a190d685301"
,"g6c0a0000000c081000f92d0000071100010c32000134320801783304014315200187154001c6560001d656000203310902743208024b330102c83104026a152002b0430002795600024457000337310503061500039215000311707003a96c0003e76c0004363106041c32000462310a0488310404a4320804351520046115200497150004e25600044a5600054831040511708005c17050063a3102069931030606150006831500067170600718320407553107079c3300071715400829320308dc083008886c0009661300098111000931510a094100220a0614d0"
,"g4012000000011ad0000c1bd000091b1000061d0000011c500079201000b92010012519f301852e70023519f302662d5002885301033519f30355744103c874010435197304d21c2004d91c2004393b0205892060056919100597191005d6190005e7190205a9190405b9192005f5190106051a3006091a3006242d1006842d0006961c0006c42d10073574010789744108623b0208663b020904190409111c1009312d4009891c3009e91c100a091fc00ac71e000ae21c100a4b73000a2974000a877a000baa39000cb519f30d0c1b700d011a700dd219220dd919220e2519f30e852e700e823b090f8519700f89197010091a1010051a10116919101197191011d619001189206011e71c0011a9193011aa190311f5190111823b0912051a1012091a10"
,"g5c0e0000000c08f000071100010a4e00013b4d0001eb4d0002c85301029a4f0003192d100338530103d75900041b4d0004cb4d0005c92d3005a4092005b3460005980f0305a810200579590006fa5b00067b4d0007292d1007490f02079b4d0007fa4e00087b4d0009892d20095809100947470009380f0309c8100009c5530009fa5b00090a4f000a3953000aaa5b000b640e300bd430040b2a59000b6659000c71510a0cb75200"
,"g5c0e0000000c08f000c40e20000711000153152001a92d2001d8095001d7152001d409400108101001165b00019a540002c40e20022345000287590002e76a000308210003e40e200378530103f94b0004292d1004e742400456300404470f0404174b000597092005631510059b151005c92d3005640910054749000553480005066a0006ba5b0006a759000768097007f92d100764096007d346000739530007866a0007b26a0008e9450008d9440008190f02088b610009380920090a2d600994094009d2560009bb4c000aa92d200af92d100ada0c000ac409300ac315100a8745000a6959000a3859000b740e700b992d000bc600070ba359000cc752000c81510a"
,"g100e000000061200000c08f00001110001492d1001f92d500107421001da103001ab10400180550002792d1002540900029809100243450002b74400023810100209102003992d1003e8152004540e2004a92d2004c6151004980f0305340e5005672d00053b002005da2d2005a5092005c9092005a64a00069715200668530107a40e3007f92d6007f7091007134900071749000711550008892d0008f40e40082b0940082643000836410009592d5009560910098a092009780900098744000a492d200a940e700ae500180a90400a0ba1510a0c075200"
,"g100e0000000c08f000a80920000711000174092001874900018344000137530201c7530201aa4e000207100002045300023953000259530002e7530202b85900033809000347450003e810000386530303e55300036b5f0004aa0c000434094004d409300439530004334b00051348000527490005085301054953000575530405e8530105cb5f0006680c0206e8093006f810000699530006f4530107b92d5007340900077409800739530007835f0008d92e1008a7091008d4090008c34600083953000879530009540e1009892d0009c821000914091009080920099853010a0409200a0809200a7810000a7453010ae753020a3b5f000a9b4b000b3953000b5853010b7753020bd853010c740e700c9753020ce159000dc752000d81510a"
,"g800b0000000c081000071100012c182101581825018c182101c1151001f8183501c86c00025c182102bc182102b31560026a540002946b0002f66b00031a18330371430003556b0003b76c0004181845049415100471704004f1703005521826055918440551152005a7182605dc1821061c1831067c18210647153006b8184506005d00071c184107bc1821074a540007f1703007746b0007005d000804151008441827084c18310878183508d66f000916151009a2151009c4182909156f0009966f0009576f000aa613000ac111000a0c08200a71510a0a00400b0b461490"
,"g5c0e000000061200000c08f00001110001b4092001b34500013a5b0001c95c0001a9590002774230024a5b0002e95b0102c8590003e8094003895c000369590004992d100417440004080f0004c8530104065b00044a5b0004195900052409600528096005d34a0005d8530105466a0005626a0006d85301068a5b000739530007aa5b00072a4e00086409400868094008d90f020809530008966a00087a6a0009892d0009940e4009570910097045000995091009295c00097a54000a240e700a935f000b31510a0b775200"
,"g4014000000011af0000c1bf000091b2000061d0000011b10010920a001c11c3001266f0001676f000155730002263400026519b3037519a0036919c004651b1004681a10056519130585350005d9192205393b020649202006892020063519100665192006a5199006e6195206767500076519200779192007b5196007c91960084519200859192008951a1008961c00089a340008d91b4009063b020a072d200a672d100b072d100b472d100b872d100c091fc10cc71e000ce21c100c877a000c5673000daa39000ea519d30fd919220f8535000f011a600f0c1b601026340010823b09106519b311951a1011d91922119a34001196190212091b101335191013a5199013e61952134920201389202013823b0913651920"
,"g1c1a00000006120000011100000c08f0012b5f0001eb4d00017b4d0002d92e100237530202aa4f0003292d0003592d0003892d0003ca4e000407150004c75302045b4d000597150005064a000528530105e75302051b5f000627150006d315100687530206cb4d00073a0c00077a4e0007ca500008c85301082a500009a4097009e7490009e3440009980f03094b4d000a992e100ae92e100a380f030a1859000ac759000b8709700ba646000b392d000b1859000c592e300cfa4f000dd92d500df715100d2a0f010ed92d000ee853010e8b4d000f670c030f0c08c00f092d100f492d100f2753020feb5f00101b4d00108b4d0011340e4011b71510110b4c0011bb5f001237150012292d2012792d201287150012fa0f0113a92d4013c71510133a0f01131a4e0014092d301417151014ca4e0015885301153a500016740e7016d5000816b7000616792d0016992d001639530017c752001781510a"
,"g1c0e000000071100000c08f000f92d0001140e700157000601d7423001a15500018259000126590002492d0002d92d0002b40b2002c3470002ca540003292e1003892d0003f92d000398590003154006034040030381400004e92d1004d80910042859000458590004b4090005492d00055a5b0005d95c0005c7590005f859000638091006e8091006474500069a5b0006fb5f000768090007874400073b5b00073c080007775b0007780f0007d95b01079b5f0007bb5f0008a92d000839530008e9530008ba590009092e1009492d5009c753020ae92d000a3953000afa5b000ac859000aa759000af559000b092d200b640e300bf95c000ba64b000b884b000bdb5f000c740e700ca800050cc500180cb359000d81510a0dc75200"
,"g1c0e000000071100000c08f001861450012a5b0001e75900025614b002295b0103c4097003c809700357530203ea6a0004592d1004b92d1004f614300423450004780d0004166a000586143005f90f02056a5b0005d959000616147006d8300207c92d1007340970073809700743450007e7530207566a00078a6a0008092d11084614f0089a4e00096614d0092a6a0009fa6a000a890c010ac614e00a8853010bd614000be744000b1a6a000b9a6a000c492db00c3a0f010c6a0f000c880f000ca60f000cc410000dc613000de111000d61510a0e661470"
,"g401d000000011af0000c1bf000091c500069204000061d000139530203e91b2003395302038b4d000429208004c51930045c6b0005a60c0605e91c1005a23b03051653050739530207a853030849530208e85303082b5f00080b5f0008d9590008b859000909202009881910096749000984530109b9590009d859000a823b090c691b300c3953020cc653050dc920300d4553060d8266000e4653050f691c900f011af00f0c1bf00f823b060f0240061039530210a953021159204011a21c5011a91c5011797300111a6a0012091fc012c71e0012e21c1012777a0013aa3a0015091b1015170c0515a60c0616823b0918091b1019823b09"
,"g1c000000000c08100007110000aa160000c80c00"
,"g2000000000490a6200410960005415400046156000481560"
,"g2000000000310ab300d50a1400471570004b15700038098000c74400"
,"g2000000000343600006315300072151000534500"
,"g20000000003109b000380a720049005100371570003b159000d74500"
,"g2000000000410a6500b5091000420052005415400055154000e54400"
,"g9c04000000f515f0000c385000492d000109710002031520024415f00353152004092df0047b1520"
,"g90050000000c386000492d0000f515f00109710002073700022515f0033637010354156003c6370104353710047538000495380004b5380004d5380004f538000474159005392dc0055a1520"
,"g7c030000000c084000492d0000c8310200c7152001043106012a310001643106016a320001a6310401e3320701f93301010315200163152001a5152001e215400238151002840e7003e13009030310a0032853010368530103a85301"
,"gac030000000c26400001294000b92a0200e32a0100a5254001382a030199251201f925120191251201f1251201523c1b01723d1b01b23c1b01d23d1b015615900109630001b56e0001586d0002da2a01027b151002523c0b02623d0b02923c0b02a23d0b0253255002542a0302a42a030219630002b963000213650002d4650003c1253a0318253003552530031715300354153003c52f0003a92b00033a650103b76500"
,"gbc04000000011a50000c1b5000021919003a0c0200611cb000b21c6000691cb000b81c600021290001ca63000146740102791c2002721c20020974d002857451035563000339630003877491043219c904352f0004067400"
,"g00020000"
,"g0c0200000082012000bb024000fa03000009030101310120017b022001b2014102410130029b0230"
,"g0c0200000032013000960120000a07000121013001ca0120023601200265012002ea0120"
,"g0c0200000002013000b904000122012001b1012001e201300159060002d1012002690500"
,"g0000000000010a0a00da160000f11708000c0810"
}

--map types

--1-land
--2-cavern
--3-cliffs
--4-castle
--5-gray pipe land
--6-mushrooms
--7-mushroom warp zone
--8-ice cliffs
--9-coin heaven
--a-underwater
--b-underwater fortress

--firebars:
--default pos. is up, each extra
--tile of width rotates it 1/16
--turn cw.
--if height==0, rotates ccw,
--if height==1, rotates cw.

--reused level maps:
--5-3 = 1-3 (19=3)
--6-4 = 1-4	(24=4)
--7-2 = 2-2 (26=6)
--7-3 = 2-3 (27=7)
--5-4 = 2-4 (20=8)


__gfx__
ccccccccccccccccddddddd4ddddddd59ffffff0d99919902222222211cccc11cc7ccc7ccccccccccc5555cccc5555ccccf4f5ccccccccccf0fff0ffc7c7c7c7
ccccccccccccccccdaa44aa4d5444455f9ffff00911101101110111077111177c78dc78dccccccccc5bbbb5cc5bbbb5c4ff4f5ffcccccccc10f110f1c7c7c7c7
cccccccccc6ccc6cda4aa4a4d4444445ff11110091110110000000000077770068886888cccccccc5bbbbbb55bbbbbb544f4f544cccccccc10f110f145454545
ccccccccccc6c6ccda5a45a4d4444445ff11110091110991101110110000000086688668cccccccc5bbbbbb55bbbbbb5ccf4f5cccccccccc0000000045454545
cccccccccccc6cccdaaa5aa4d4444445ff11110091110d10000000000000000088888888ccc55ccc5bbbbbb55bbbbbb5ccf4f5ccbcccbcccfff0fff045454545
ccccccccccc6c6ccdaaaaaa4d4444445ff11110010109110111011100006600088888888cc5b35cc5bbbbbb55bbbbbb54ff445ffb5c5b5c5f110f11045454545
cccccccccc6ccc6cdaaa5aa4d5444455f000001099109110000000000060050088888888cc5335ccc5bbbb5c5bbbbbb544f4f544bc5cbc5cf110f110c8c8c8c8
cccccccccccccccc444444445555555500000001100100011011101155d0005588888888ccc55ccccc0000cc5bbbbbb5ccf4f5ccbcccbccc00000000c8c8c8c8
ccccccccccc55ccccccccccc5555555555555555ffcccfffff000fffcd00005c88888888cccb3ccccc5f95cc5bbbbbb5ecececce00c000c0ccccccc6cac44cac
cccccccccc57755ccccccccc5b3bbb3b333333b51fcccf111f101f11c600000c88888888cccb3ccccc5f95cc5bbbbbb5eecc4eecff44ff44cccccc6caaa44aaa
ccccccccc5777775cccccccc5b3bbb3b333333b51fcccf111f000f11c644440c88888888cccb3ccccc5f95cc5bbbbbb5c4ce4cc4ff44ff44ccccc6ccaaa44aaa
cccccccc57676775cccccccc5b3bbb3b333333b51fffff111fffff11644ff44088888888cccb3cccccc55ccc5bbbbbb5cc4ecccc00c000c0cccc6cccaaa44aaa
cccccc5567777777c5cccccc5b3bbb3b333333b5000000000000000064f44f4088888888cccb3ccccc5f95cc5bbbbbb5eccecececcccccccccc6ccccaaa44aaa
ccccc57777777777575ccccc5b3bbb3b333333b5111011101110111064ffff4088888888cccb3ccccc5f95cc5bbbbbb5ecce4e4ccccccccccc6ccccccac44cac
cccc5777777777777775cccc5b3bbb3b333333b50000000000000000644ff44088888888cccb3ccccc5f95ccc5bbbb5cc4ececc4ccccccccc6ccccccccc44ccc
cccc5777777777777775cccc500000000000000510111011101110116044440088888888cccb3cccccc55ccccc0000cccc4eeccccccccccc6cccccccccc44ccc
ccccc57687778776775cccccc5b3bb3b33333b5c000000000000000060000000cc55555555555555555555cc5ffffff51bbbbbb155555555ccccccccc5b3bb3b
cccccc57788878877775ccccc5b3bb3b33333b5c111000000000111060000000c5bbbbbbbbbbbbbbbbbbbb5c5ffffff5b1bb11105bbbbbb05555555555b3bb3b
ccccccc55777d777555cccccc5b3bb3b33333b5c0000000000000000600000005bbbbbbbbbbbbbbbbbbbbbb55f4ff4f50b11b1b153333330bbbbbbbbbb53bb3b
ccccccccc555c555ccccccccc5b3bb3b33333b5c1011000000001011600000005bbbbbbbbbbbbbbbbbbbbbb554f44f450b110b115bbbbbb0333333333353bb3b
ccccccccccccccccccccccccc5b3bb3b33333b5c0000000000000000600000005bbbbbbbbbbbbbbbbbbbbbb55ffffff51bb100105bbbbbb0bbbbbbbbbbb5bb3b
ccccccccccccccccccccccccc5b3bb3b33333b5c1110000000001110600000005bbbbbbbbbbbbbbbbbbbbbb55ffffff5b11b00b05bbbbbb0bbbbbbbbbbb5bb3b
ccccccccccccccccccccccccc5b3bb3b33333b5c0000000000000000600000005bb0bbb0bbb0bbb0bbb0bbb55ffffff5b1101b1053333330333333333335bb3b
ccccccccccccccccccccccccc5b3bb3b33333b5c101100000000101160000000c00c000c00010001000c000c5ffffff5100010005bbbbbb0bbbbbbbbbbb5bb3b
ccccccc533333033333333335ccccccccccccccc0000000000000000d77777dccc55555555555555555555cc5ffffff51111111153333330333333333335bb3b
cccccc53333330333333333335cccccccccccccc11000010111011106777776dc533bbbb3333bbbb3333bb5c5ffffff51151115153333330333333333335bb3b
ccccc5333330303333333333335ccccccccccccc00000000000000007757577d5333bbbbb33bbbbb3333bbb55ffffff51151115153333330333333333335bb3b
cccc533333303333333333333335cccccccccccc10000001101110117757577d533bb33bbbbb333bb33bbb355ffffff51511151153333330333333333335bb3b
ccc53333333333333333333333335ccccccccccc00000000000000007777777d5bbb3333bbb33333bbbbb3355ffffff51111111153333330333333333353bb3b
cc5333333333333333333333333335cccccccccc00000000111011106755576d5bbb3333bbb33333bbbbb3355ffffff51151115153333330bbbbbbbbbb53bb3b
c533333333333333333333333333335ccc5555cc0000000000000000d77677dc5bbbb33bbbb33333bbbbbb355ffffff5115111515bbbbbb05555555555b3bb3b
53333333333333333333333333333335553333550000000010111011cdddddccc0000000000000000000000c5ffffff51511151155555555ccccccccc5b3bb3b
cc2223cccc2223cccccccccccc2223cccccccc33ccc2223cccccccccccccccccc211113cc211113cc21112cccccccccccccccccccccccccccccccccccccccccc
c2222222c2222222cc2223ccc2222222cc222334c122222ccc2223ccccccccccc21112ccc21112ccc2111133cccccccccccccccccc1221cccc0000cccc0000cc
c113134cc113134cc2222222c113134cc222222211313142c2222222cccccccccc21222cc221241cc2211133ccccccccccccccccc121121cc0000f0cc004f00c
1313343313133433c113134c13133433c11313413433343cc113134ccccccccccc222221c222222cc222222cccccccccc7fcccccc211112c44000000c000000c
13331111133311111313343313331111131334333323113313133433ccccccccc2122211c222222cc2222221c7fcccccc172cccc212112120f40000000000000
c143344cc143344c13331111c143344c133311113124311113331111cc2223cc1221c211cc222211cc222211c172cccc2172cccc761221670040000000000000
cc2112cccc2212c3c143344ccc2212ccc1433441c213224cc143344cc222222211ccccccccc22111ccc222112172cccc27f2ccccc271172cc940004444000044
c121121cc1112123cc2221ccc21121ccc512121cc1331211cc211333c113134cc11cccccccccc11ccccccccc27f2cccc2222cccc22c77c22ffc444fffc4444cf
112112111111212cc2111233c21112cc1111212cc2331111c211113c13133433c211113cc211113cc211113c2222cccc2c2c121ccccccccccc0000cccccccccc
114224111112424cc2111133c21133cc1342414cc2221112c21112cc13331111c21112ccc211121cc211121c2c2c121cc2f12171cc1221ccc0000f0ccc0000cc
332222333332222ccc21112cc221332c33322225cc22222ccc21222cc124444ccc21222cc121242cc121242cc2f12171c2721112c121121c44000000c004f00c
4322223443222221cc22221cc222222c43222251c111122ccc22221c11211211cc22222cc122222cc122222cc2721112c2712121c211112c0f400000c000000c
c222222cc21222111122212ccc2211cc55122211c14411cc1122212c11222211cc2211ccc22222ccc22222ccc2712121cc71121d212112120040000000000000
c22cc22c1221c2111122c22ccc2211cc1121121112222ccc1122c22c13322331cc2211cc11222cccc1122ccccc71121dcc27777276122167c940004400000000
c11cc11c11cccccc1cccc11ccc11211c1122cccc1112cccc1cccc11c33222233cc11211c1121ccccc11cccccc227777ccc22cc22cc7117cccff444f944000044
111cc111c11cccccccccc111cc1111cc1cccccccc111ccccccccc111111cc111cc1111cc1cc1ccccc1cccccc222ccc22ccc2c22cccc77cccccfcccfccc4444cc
cc22222ccc22222ccccccccccc22222ccc222223cc22222ccc22222cccccccccc211113cc21112ccc21112cccc2222cccccccccccc9899cccc9989ccc222cccc
c11314ccc11314cccc22222cc11314ccc11314c3c11314ccc11314ccccccccccc21112ccc211113cc211113cc112211cccccccccc98788ecce88889c67611ccc
c143433cc143433cc11314ccc143433cc14343313143433cc143433ccccccccccc212225c1221133c122113323111132cc9999cc887888899887888845711176
cc4311cccc4311ccc143433ccc4311cccc43111cc24241cccc4321cccccccccccc222251c1222223c122222324122142c933933c988888888878888976711777
c112121cc112213ccc4311ccc12212ccc11212c1c43111cccc211113cc2223cc55122211c22222ccc22222cc22222222c377377c888888899888878822111776
c324243c3422421cc311133cc11342cc34224221c21222ccc22232ccc22222221121121111222cccc1122cccc2d33d2cc373737c9888878888887889c121111c
cc2222ccc122221cc12222cccc242cccc12222cccc212cccc22222c1c113134c1122cccc1121ccccc11ccccccc333111c3b3b3bcce88789cc98888ec2277112c
c11cc11cc1ccccccc1ccc11ccc1151ccc1ccccccc11ccccccc222221131334331ccccccc1cc1ccccc1ccccccc1141111c399399ccc9989cccc9899ccc67772cc
cc22222ccc22222ccc22222ccc22222ccc22222ccc2222cccc22222c13331111c121133cc21122ccc21122ccccccccccd9997999cccccccccccc7cccc222c67c
c11314ccc11314ccc11314ccc11314ccc11314cc34133143c11314ccc143344cc21111ccc111121cc111121cccccccccd6777776cccc7cccc7c799c76761177c
c133433cc133433cc133433cc133433cc133433c31133113c143433ccc2112ccc211222c4311242c4311242ccccccccc67737377c7c799c7c7fe9e794571177c
cc4321cccc4321cccc4321cccc4321cccc4311ccc211112ccc4321ccc121121cc111122c3312222c3312222ccccccccc67737377c7fe9e79ce98789e7671176c
cc21113ccc21113ccc2112cccc2112cccc1122cc11244211cc2112cc33422433c14411ccc22222ccc22222ccc222222c67777777ce98789eff8799882211111c
c22222ccc22222ccc22214ccc22214ccc34242cc11422411c22211133222222312222ccc11222cccc1122ccc2331133267733377ff87998888f888ffc1211112
12222ccc11222ccc122223cc112223cc11222cccc122221cc2222221c11cc11c1112cccc1121ccccc11ccccccc3333cc6677677688f888ffc99fff9922771122
1c1cccccc1cccccc1c1cccccc1ccccccc1cccccccccccccccc2222cc111cc111c111cccc1cc1ccccc1cccccc111cc111c666c66cc99fff99cc9ccc9cc6777c2c
c7cccc7cc979911cccccccccccccccccccc77cccccc77ccccc1111c1cc888ccccccccccccccccccccc8888ccccc99cccc677776cccc1ccccccccccccc11ccccc
16cccc61cc199b71cccccccccccccccccc7667cccc7667ccc1166626c89998cccccccccccc8888ccc899998ccc9911cc67111176cc111ccccccaa0cc1331cccc
117cc711ccc991b1ccccccccccccccccc767767cc767767c167111618997998cccc88cccc899998c89977998c919919c71122117cc111cccccaa5a0c11c1cccc
116cc611ccc1711bcccccccccccccccc7767767777677677116161218977798ccc8998ccc897798c8977779891119999c77ff77c1121211cccaa5a0cccc1cccc
117cc711ccc171b1c111ccccc111ccccc677776cc6d55d6c111d61218977798ccc8998ccc897798c8977779891119919ccc33cccc12121ccccaa5a0cccc1cccc
111cc111ccc11777c7611cccc7611ccccd6006dc77777777c16611218997998cccc88cccc899998c89977998d99ff99d33c33c33c11111ccccaa5a0cccc111cc
c111111cccc9991c91711ccc91719cccc70dd07c7c7cc7c7cc1111c1c88988cccccccccccc8888ccc899998ccc7777ccc353353cc11111cccca55a0cccc1331c
cc1111cccccc99cc99971ccc99979cccc670076cc67cc76cccccccccc8c8c8cccccccccccccccccccc8888cccc9779cccc3333cc11ccc11ccccaa0ccccc1c11c
ccc22cccc971711cc971711cc979911cc767767ccccccccccccccccccccc7cccccccccccccc7ccccccccccccccccccccccccccccccccccccccccccccc111cccc
32c22c23cc199b71cc1b9b71cc199b71c7c77c7ccccccccccccccccccc646cccccccccccccc7cccccccccccccccccccccccccccccccccccccccccccc1331cccc
23222232cc9991b1ccc999b1ccc991b1c7c77c7ccccc888888c88ccccc0406cccc00ccccccc7cccccccc006cccc88cccccc88ccccc888cccccc8c8cc11c1cccc
c232232cc991711bccc1999bccc1711bccc77cccc888889998898f8ccc0400cc76007777ccc7cccccccc444ccc8798cccc8978ccccc898cccc8988ccccc1cccc
ccc22cccccc171b1ccc171b1ccc171b1cccccccccccc8889899ff88ccccc7cccc444cccccc0040cc77770067cc898ccccc8898cccc8978cccc8798ccccc1cccc
cccccccccc9b1777ccc11777cc9b1777ccccccccccc88c88c88c8ccccccc7cccc600cccccc0040cccccc00ccccc888cccc8c8cccccc88cccccc88cccccc111cc
cccccccccc991999ccc9991ccc991999cccccccccccccccccccccccccccc7cccccccccccccc646ccccccccccccccccccccccccccccccccccccccccccccc1331c
ccccccccccc9cc99cccc99ccccc9cc99cccccccccccccccccccccccccccc7cccccccccccccc7ccccccccccccccccccccccccccccccccccccccccccccccc1c11c
ccccccd7ccccccccccccccd7cccccccccccccccccccccc77cccccccc88888888cccccccccc9cc9cc7cccccc78888888877777777c77cc77ccccccccccccccccc
ccc33374ccccccccccc33374ccccccccccccccccccccc777ccccccccccc77ccccccccccccc9cc9ccc9cccc9ccc9779ccc777333777767776cccccccccccccccc
cc47333ccccccccccc47333cccccccccccccccccccccc77cccccc7cccc9cc9cccccccccccc9cc9cccc9cc9cc79cccc97cc77373776767676cccccccccccccccc
da67333cccccccccda67333ccccccccccccccccccccc777ccccc777ccc9cc9ccccccccccccc77cccccc77ccccc9779ccccc77377cddccddccccccccccccccccc
99996337373ccccc99996337cc7777cccc9494cccccc777ccccc7777cc9cc9cc88888888888888888888888888888888cccc7777cccccccccccccccccccccccc
6d6d933733373ccc6c6c9337c787787c888888cccccc77ccccccd7d7c9cccc9cccc77ccc111011101110111011101110ccccc777cccccccccccccccccccccccc
c9993373373337ccccc933737778877788e0988cccccccccccccccccc7cccc7ccc9cc9cc000000000000000000000000cccccc77cccccccccccccccccccccccc
ccc33337733733cccc93333789788798c999998cccccccccccccccccc7cccc7cc9cccc9c101110111011101110111011ccccccc7cccccccccccccccccccccccc
ccccca399733337c9733337c87777778cc98988cccccccccccccccccccccccccccccccccccc55ccccccccccc000000009cccccccffffffffcccccccccccccccc
cccc9d759373733c9373733cc794497ccc89788ccccccccccccccccccccccccccccccccccc5bb55ccccccccc0000000047777777aaaaaaaacccccccccccccccc
cccc9d973373337c3373337c9c9999c9c877978cccccc777777777777777ccccccccccccc5bbbbb5cccccccc00000000477787779cc99cc9cc2cccccccccc2cc
ccccc9933373373c3373373c49844894c999978ccccc7d4dcccccccccd4d7ccccccccccc5b3b3bb5cccccccc000000004788888744444444ccc2c2cccc2c2ccc
cccccccc3337333c3337333cc889988cccd77dcccccc7414ccccccccc4147ccccccccc553bbbbbbbc5cccccc0000000047798977cccccccccccc22cccc22cccc
ccccccccc339f77cc933777cc777777cc777777ccccc7d4dcccccccccd4d7cccccccc5bbbbbbbbbb5b5ccccc0000000047787877ccccccccccc222cccc222ccc
ccccccccc979799c799999cce867768e77788777cccc7ccccccccccccccc7ccccccc5bbbbbbbbbbbbbb5cccc0000000047777777cccccccccccccccccccccccc
cccccccc79999ccccc79799c8887788888877888cccc7ccccccccccccccc7ccccccc5bbbbbbbbbbbbbb5cccc000000004ccccccccccccccccccccccccccccccc
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc6cccc11cccccccc7ccccccc11ccccccccccc
ccc94cccccc9ccccccc79cccccc99cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc6c6cc1011ccccccc7cccccc1151cccc222ccc
ccc94cccccc9ccccccc79ccccc9f99cccc7c7c7cc7fc7c7cc7cc7c7cc77c7c7cc77c7c7c7ccccccc77c7cf77cccc6ccc1101ccccccc7cccccc1511ccccc222cc
ccc94cccccc9ccccccc79ccccc9749cccc7fc7c7cc7fc7c7c77fc7c7c7cfc7c7cfffc7c7c7ccccccc7c7cfc7ccccccccc11cccccccc7ccccc111511ccccc222c
cccf4cccccc7ccccccc79ccccc9749cccc7fc7c7c7cfc7c7c77fc7c7cc7fc7c7c77fc7c7c7ccccccc7c7cf7fccccccccccccccccccc7ccccc115111cccc222cc
ccc94cccccc9ccccccc79ccccc9749cccc7c7c7cc77c7c7ccc7c7c7cc77c7c7ccffc7c7c7ccccccc77fc7f7cccccccccccccccccccc7ccccc111511ccc222ccc
ccc94cccccc9ccccccc79ccccc9f99ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc7ccccc115111ccccccccc
ccc94cccccc9ccccccc79cccccc99cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc7cccccc1151cccccccccc
cffffffffffffffffffffffffffffffffffffffffffffffff4444fff0fff0fff0fffffff444444404fff0fff0fff04444fff0fff444444440fff0fffffffffff
f44444444444444444444444444444444444444444444444f4444fff0fff0fff0fffffff044444404fff0fff0fff04444fff0fff444444440fff0fff44444444
f4f444444444444444444444444444444444444444444444f4444fff0fff0fff0fffffff044444400fff0fff0fff04444fff0fff444444440fff0fff44444444
f44444444444444444444444444444444444444444444444f4444fff0fff0fff0fffffff044444400fff0fff0fff04444fff0fff444444440fff0fff44444444
f444444fff444fff4fff4fffff44444fffff4fffff444444f4444fff0fff0fff0fff0fff0fff44400fff0fffffff04444fff0fff444444440fffffff44444444
f44444fffff44fff4fff4ffffff444ffffff4ffffff44444f4444fff0fff0fff0fff0fff0fff44400fff0fffffff04444fff0fff444444440fffffff44444444
f4444fffffff4fff0fff0fffffff4fffffff0fffffff4444f4444fff0fff0fff0fff0fff0fff04400fff04fffff004444fff0ff04444444404fffff044444444
f4444fffffff4fff0fff0fffffff4fffffff0fffffff4444f4444fff0fff0fff0fff0fff0fff04400fff040fff0004444fff0f0044444444040fff0044444444
f4444ffff0000fff0fff0fff0fff0fff00000fff0fff0444f4444400fffffffc0400040044000440040004400000444444000400440004000440000044400000
f44444ffff000fff0fff0fff0fff0fff0ff00fff0ff00444f4f44400444444400400040044000f40040004440004444444000404440004000444000444440004
f444440ffff44fff0fff0fff0ff00fff0ff44fff0f000444f444444444444f404444444444444440444444444444444444444444444444444444444444444444
f44444400fff4fff0fff0fff0ff00fff04004fff0ff04444c000000044444440000000000000000c000000000000000000000000000000000000000000000000
f4444fffffff4fffffff0fff04004fffffff4fff0fff4444cccccccc44444440cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
f4444fffffff0fffffff0fff04004fffffff4fff0fff4444cccccccc44444440cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
f44444fffff004fffff00fff044444ffffff0fff0fff0444cccccccc44444440cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
f444440fff00040fff000fff0444440fffff0fff0fff0444cccccccc44444440cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
f444444000004440000044000444444000000400040004444444444444444440444444440fff0fff0fff04444fff0fff0fff0fff04444440cccccccccccccccc
f444444400044444000444000444444400000400040004444444444444444440444444440fff0fff0fff04444fff0fff0fff0fff04444440cccccccccccccccc
f444444444444444444444444444444444444444444444444444444444444440444444440fff0fff0fff04444fff0fff0fff0fff04444440ca4ccccccccccccc
f444444444444444444444444444444444444444444444444444444444444440444444440fff0fff0fff04444fff0fff0fff0fff04444440aaa4c7c7cccccccc
f444444ff444ff44444fff444fffff444fff444fff4444444fffff4444444440444fff440fff0fff0fff04444fff0fff0fff040004444440aaa4cc7ccccccccc
f44444ffff4ffff444fffff44ffffff44fff44fffff444444ffffff44444444044fffff40fff0ff00fff04444fff0ff004ffff0004444440ca4cc7c7cccccccc
f4444fffffffffff4fffffff4fffffff4fff0fffffff44444fffffff444444404fffffff0fff0f000fff04444fff0f00040ffff444444440cccccccccccccccc
f4444fffffffffff4fffffff4fffffff4fff0fffffff44444fffffff444444404fffffff0fff0ff00fff04444fff0ff004400fff44444440cccccccccccccccc
__label__
lllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllll0000000000lll
lllllllllllllllllllllllllmllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllbbbllllll5555555lllll555lllll0000000000lll
llllmmmmmmmllmlmlmlmllllmmlllllll5lll5lllllllllllllllllllllllllllllllllllllllllllllllblllblllll5lllll5llll5lll5llll0000000000lll
lllllllllllllllllllllllmmmmmmlllll5l5llllllllllllllllllllllllllllllllllllllllllllllllbllbbbllll5lllll5lll5l5l5l5lll0000000000lll
llllmmmmmmmllmlmlmlmllllmmlllmlllll5lllllllllllllllllllllllllllllllllllllllllllllllllblblllblll5lllll5lll5l5l5l5lll0000000000lll
lllllllllllllllllllllllllmlllmllll5l5llllllllllllllllllllllllllllllllllllllllllllllllblblllblll5lllll5lll5lllll5lll0000000000lll
llllmmmmmmmllmlmlmlmllllllllmllll5lll5lllllllllllllllllllllllllllllllllllllllllllllllbbbbbbblll5555555llll55555llll0000000000lll
lllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllll0000000000lll
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
77766666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666677
77666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666667
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d66666677777777776666666d6666666d6666666d6666666d6666666
7dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd7dddddddd7ddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666667d666666676666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666667d666666676666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666667d666166676666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666667d661716676666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666667d661771676666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666667d661777176666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666667d661777716666666d6666666d6666666d6666666d6666666
7dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd7777177117ddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6661171d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
7ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
76666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666d6666666
00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
llllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllll
lmmmlmmllllllmmmlmmlllll5llmmllmmmlllllmmllmmmll5llllllllllllllllllllllllllllllllllllllllllll555l555l55llllmmmmmlllmmlmmlll555ll
lmlmllmllllllmlmllmllll5llllmllmlmllllllmllmlmlll5lllllllllllllllllllllllllllllllllllllllllll5l5l5l5ll5llllmmmmmlllmlllmlll5l5ll
lmlmllmllllllmlmllmllll5llllmllmlmllllllmllmlmlll5lllllllllllllllllllllllllllllllllllllllllll5l5l5l5ll5llllmmmmmllllllllllllllll
lmlmllmlllmllmlmllmllll5llllmllmlmllmlllmllmlmlll5lllllllllllllllllllllllllllllllllllllllllll5l5l5l5ll5llllmmmmmlllmlllmlll555ll
lmmmlmmmlmlllmmmlmmmllll5llmmmlmmmlmlllmmmlmmmll5llllllllllllllllllllllllllllllllllllllllllll555l555l555lllmmmmmlllmmlmmllll5lll
llllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllllll

__gff__
8000030101010301000000000000010100000001010000010000000001010000000000010100000101010100010101010000000000000001010101000001010100000000000000000000008080808080000000000000000000000080808080800000000000000000000000808080808000000000000000000000008080808080
8080808080808080000000808080008080808080800000000000008080808080808080010180808001808080008002088080800101000000000000000080000000000000808080808080800000008000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000008010
__map__
0010111200000b000000000000000b00000001002c002c00000005001f0000008bfe8b8dca8ffeca6b6b6b4b4b4ba5846f007f000d0d0d00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
002021220a001b000000000a00001b000a0a01002c002c000000051e0e0e0e02020606060606aeae4e4e4e5b5b5b5c9400007f041d1d1d04000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
aeb8b9ba1a001a0c0c0c0c1a0c001a001a1a01002c2c2c8000010f000e0e0e0e000000000e0e0e0ea76c82a0a100000000007f0400000004000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
09070786232436363636363636000000000001002c2c2c13140101000e0e0e0e0e00000e0e0e0000a87c92b0b10000000000000400000004000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
19171786000000040404000000000000000001002c2c2c23240101000e0e0e0e0e0e0e0e0e000000d0d1d2d3d4d5dfdfdfdfe70400000004000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
04270786000000040404040000000000340000002c2c2c2324080808080006060600060600060606e0e1e2e3e4e5ddddddddf70400000004000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000000000040404040400000030313300002c2c2c2324181828292a0606008e06068e000606f0f1f2f3f4f5f6f6f8f8f70400000004000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000040404040404040030313231331c002d2e2f241818003c0006008e060000068e0006d6d7d7f9d7fafbf9d7fcfda301cfcd00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
0000000000040404040004151516161616161515153d3e3f241818003c00068e0600000000068e06d6d7d8d7dadbdcd7deded9b301beff00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000040404040400043636363536353636363601151515000600000000060000000000000600e6e8e8e8eaebecedeeefe9a401bf9d00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
0000000404040404040004363636bb36bb3636363601253626008e00000000000038393a383939393a3839393939393ab5b6b7b401879d00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
0000040404040404040404363636363636363636361516161615020000002c0101002b0000002b00000000002b000000bdbdbd0300000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00040404040404040404043636353635363536363636363536360300002c2c012d003b0000003b00000000003b000000adadad9d00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
04040404040404040404043636bb36bb36bb3636363636bb363637002c2c2c013d003b0000003b00000000003b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
__music__
02 41424344

