-- Leading comment
local bytes = "\000\001\2559" -- Trailing comment
local long = [=[first
  untouched indentation
last]=]
local formatted = `literal \{ brace {1 + 2} {string.format("%s", "value")}`
--[=[Long comment
must preserve its bytes]=]
return bytes, long, formatted
