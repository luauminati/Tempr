--!strict
type Pair = { number } -- about pairs

-- Reads the first one
local function first<T>(pair: Pair, ...: T): (T)? -- the result
  local value: number = pair[1] :: number -- cast

  type Inner = string

  local x: {
    y: number, -- gone with the type
  } = f() :: any
  return f() :: T, (f() :: T)
end

local v: --[[note]] T = 1
return first, v
