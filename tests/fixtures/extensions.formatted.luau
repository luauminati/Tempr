--!strict
local exact = 42i
local hexadecimal = 0x1234i
const literal = "unchanged"
@native
local function fast(value: number): number
  return value * 2
end
type function passthrough(value)
  return value
end
export type Pack<T ...> = (T ...) -> T ...
return exact, hexadecimal, literal, fast
