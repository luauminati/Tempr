-- header


local a = 1 -- trailing

--[[ block ]] local b = --[[ inline ]] 2
if a then

  b()

-- why c
elseif c then
  d()
  -- end of d
end
do local e = 1 -- moved to the end
end
;(f or g)(1)
local h = i;
(j or k)(2)
return a
-- footer
