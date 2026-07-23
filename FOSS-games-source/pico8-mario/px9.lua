-- px9 data compression
-- by zep
--[[

    features:
    ★ 297 token decompress
    ★ handles any bit size data
    ★ no manual tuning required
    ★ decent compression ratios
   

    ██▒ how to use ▒██
   
    1. compress your data
   
        px9_comp(source_x, source_y,
            width, height,
            destination_memory_addr,
            read_function)
               
        e.g. to compress the whole
        spritesheet to the map:
       
        px9_comp(0,0,128,128,
            0x2000, sget)

    …………………………………
    2. decompress
   
        px9_decomp(dest_x, dest_y,
            source_memory_addr,
            read_function,
            write_function)
           
        e.g. to decompress from map
        memory space back to the
        screen:
       
        px8_decomp(0,0,0x2000,
            pget,pset)
           
        …………………………………

        (see example below)
   
        note: only the decompress
        code (tab 1) is needed in
        your release cart after
        storing compressed data.
       
]]

function _init()

    -- test: compress from
    -- spritesheet to map, and
    -- then decomp back to screen
   
    cls()
    color(5)
    print("compressing..")
    flip()
   
    w=128 h=128
    raw_size=w*h/2 -- bytes
   
    -- compress spritesheet to map
    -- area (0x2000) and save cart
   
    clen = px9_comp(0,0,w,h,0x2000,
        sget)
    --cstore()
   
    color(6)

print("")
print("compressed spritesheet to map")
color(12)
ratio=tostr(clen/raw_size*100)
print("bytes: "..clen.." / "..
raw_size.." ("..sub(ratio,1,4).."%)")
print("")   
color(14)
print("")
print("press ❎ to decompress")

    memcpy(0x7000,0x2000,0x1000)

    while not btn(❎) do end
   
    -- decompress data from map
    -- (0x2000) to screen
   
    cls()
    px9_decomp(0,0,0x2000,pget,pset)
   
    while not btn(❎) do end

end


-->8
-- px9 decompress

-- x0,y0 where to draw to
-- src   compressed data address
-- vget  read function (x,y)
-- vset  write function (x,y,v)

function
    px9_decomp(x0,y0,src,vget,vset)

    local function vlist_val(l, val)
        -- find position
        for i=1,#l do
            if l[i]==val then
                for j=i,2,-1 do
                    l[j]=l[j-1]
                end
                l[1] = val
                return i
            end
        end
    end

    -- bit cache is between 16 and 
    -- 31 bits long with the next
    -- bit always aligned to the
    -- lsb of the fractional part
    local cache,cache_bits=0,0
    function getval(bits)
        if cache_bits<16 then
            -- cache next 16 bits
            cache+=lshr(peek2(src),16-cache_bits)
            cache_bits+=16
            src+=2
        end
        -- clip out the bits we want
        -- and shift to integer bits
        local val=lshr(shl(cache,32-bits),16-bits)
        -- now shift those bits out
        -- of the cache
        cache=lshr(cache,bits)
        cache_bits-=bits
        return val
    end

    -- 1-based number
    function gn1()
        local bits,tot=1,1

        while 1 do
            local mx,vv=2^bits-1,
                getval(bits)
            tot+=vv
            bits+=1
            if (vv<mx) return tot
        end
    end

    -- header

    local w,h,b,
    el,pr,x,y,splen,mode =
        gn1(),gn1(),gn1(),
        {},{},0,0,0

    for i=1,gn1() do
        add(el,getval(b))
    end
    for y=y0,y0+h-1 do
        for x=x0,x0+w-1 do
       
            splen-=1
           
            if splen<1 then
                splen,mode=gn1(),not mode
            end
           
            local a= y>y0 and vget(x,y-1) or 0
           
            -- create vlist if needed
            local l=pr[a]
            if not l then
                l={}
                for e in all(el) do
                    add(l,e)
                end
                pr[a]=l
            end
           
            -- grab index from stream
            -- iff predicted, always 1

            local idx=mode and 1 or gn1()+1
            local v=l[idx]

            -- update predictions
            vlist_val(l, v)
            vlist_val(el, v)
           
            -- set
            vset(x,y,v)
           
            -- advance
            x+=1
            y+=flr(x/w)
            x%=w
           
        end
    end
   
end

-->8
-- px9 compress

-- x0,y0 where to read from
-- w,h   image width,height
-- dest  address to store
-- vget  read function (x,y)

function 
    px9_comp(x0,y0,w,h,dest,vget)

local dest0=dest
local bit=1 
local byte=0

local function vlist_val(l, val)
    -- find positon
    for i=1,#l do
        if(l[i] == val) then
       
            -- jump to top
            for j=i,2,-1 do
                l[j]=l[j-1]
            end
            l[1] = val
            return i
        end
    end
end


function putbit(bval)
    if (bval) byte+=bit 
    poke(dest, byte) bit*=2
    if (bit==256) then
        bit=1 byte=0
        dest += 1           
    end
end

function putval(val, bits)
    if (bits == 0) return
    for i=0,bits-1 do
        putbit(band(val,shl(1,i))>0)
    end
end

function putnum(val)
    local bits = 1
    while true do
        local mx=shl(1,bits)-1
        local vv=min(val,mx)
        putval(vv,bits)
        val -= vv
        bits += 1
        if (vv<mx) return
    end
end



-- first_used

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
while (highest>(2^bits)-1) do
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
       
        local a=0
        if (y>y0) a+=vget(x,y-1)
       
        -- create vlist if needed
        local l=pr[a]
        if not l then
            l={}
            for i=1,#el do
                l[i]=el[i]
            end
            pr[a]=l
        end
       
        -- add to vlist
        add(dat,vlist_val(l,v))
       
        -- and to running list
        vlist_val(el, v)
       
    end
end

-- write
-- store bit-0 as runtime len
-- start of each run

local mode=1 -- predicted
local pos=1

while (pos <= #dat) do

    -- count length
    local pos0=pos
   
    if (mode == 0) then
        -- not predicted
        while (dat[pos]!=1 and 
            pos <= #dat) do pos+=1 end
    else
        -- predicted
        while (dat[pos]==1 and 
            pos <= #dat) do pos+=1 end
    end

    local splen = pos-pos0
    putnum(splen-1)

    if (mode==0) do
        -- not predicted:
        -- values will all be >= 2
        while (pos0 < pos) do
            putnum(dat[pos0]-2)
            pos0+=1
        end
    end

    mode=1-mode -- flip
end

-- round to byte boundary
return flr(dest-dest0+7/8)

end