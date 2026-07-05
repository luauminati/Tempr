type Callback = (number, string) -> (boolean, string)
type Either = ((number) -> number) | ((string) -> string)
local negative, length, inverse = -(1 + 2), #("text"), not (true)
local text = "a" .. (negative + 1) .. ("b")
negative += (1 + 2) * (3 - 4)
local double = - -negative
local commented = - --[[ sign ]] negative
local function forward(...: number): ...number
  for _, value in ... do
    print(value)
  end
  return ...
end
local chosen = if (negative > 0) then (1) else (2)
if (chosen) then
  (print)(chosen)
elseif (text) then
  print(text)
end
local keyed = { [1] = 1, [2] = 2 }
return forward, double, commented, length, inverse, keyed
